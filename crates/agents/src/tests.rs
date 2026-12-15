use super::*;
use std::fs;

fn installed(names: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for name in names {
        let path = dir.path().join(name);
        fs::write(&path, b"").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

#[test]
fn only_known_agent_ids_opt_in() {
    for id in [
        "agents",
        "claude-desktop",
        "codex-desktop",
        "antigravity",
        "omp",
        "claude",
        "codex",
        "gemini",
        "opencode",
        "copilot",
        "agy",
        "crush",
        "grok",
        "pi",
    ] {
        assert_eq!(selected(id).unwrap().id(), id);
    }
    for id in ["", "default", "Codex", " codex", "codex --flag", "/bin/sh"] {
        assert_eq!(selected(id), None);
    }
}

#[test]
fn desktop_agents_keep_the_brief_out_of_argv_unless_supported() {
    let dir = installed(&["flatpak"]);
    let path = Some(dir.path().as_os_str());
    let prompt = "--flag\n'quoted' \"$(touch unwanted)\"";
    for (id, app) in [
        ("agents", "org.tunaos.Agents"),
        ("claude-desktop", "com.anthropic.ClaudeDesktop"),
        ("codex-desktop", "com.openai.ChatGPT"),
        ("antigravity", "com.google.Antigravity"),
    ] {
        let agent = selected(id).unwrap();
        let no_terminal = || panic!("a desktop app does not use a terminal");
        let bare = agent.launch(path, no_terminal, None).unwrap();
        assert_eq!(
            bare.argv,
            [
                dir.path().join("flatpak").into_os_string(),
                "run".into(),
                app.into()
            ]
        );
        assert_eq!(bare.clipboard, None);
        let with_prompt = agent.launch(path, no_terminal, Some(prompt)).unwrap();
        if id == "agents" {
            let mut expected = bare.argv;
            expected.push(format!("--prompt={prompt}").into());
            assert_eq!(with_prompt.argv, expected);
            assert_eq!(with_prompt.clipboard, None);
        } else {
            assert_eq!(with_prompt.argv, bare.argv);
            assert_eq!(with_prompt.clipboard, Some(prompt));
        }
    }
}

#[test]
fn cli_briefs_preserve_argument_boundaries() {
    let prompt = "--flag\n'quoted' \"$(touch unwanted)\"";
    let agents = [
        ("omp", "--"),
        ("claude", "--"),
        ("codex", "--"),
        ("gemini", "--prompt-interactive"),
        ("opencode", "--prompt"),
        ("copilot", "--interactive"),
        ("agy", "--prompt-interactive"),
        ("crush", ""),
        ("grok", "--"),
        ("pi", "--"),
    ];
    let mut names = vec!["xdg-terminal-exec"];
    names.extend(agents.iter().map(|(name, _)| *name));
    let dir = installed(&names);
    for (id, flag) in agents {
        let agent = selected(id).unwrap();
        let path = Some(dir.path().as_os_str());
        let mut expected = vec![
            dir.path().join("xdg-terminal-exec").into_os_string(),
            dir.path().join(id).into_os_string(),
        ];
        assert_eq!(
            agent.launch(path, || None, Some("")).unwrap(),
            Launch {
                argv: expected.clone(),
                clipboard: None
            }
        );
        let clipboard = match flag {
            "" => Some(prompt),
            "--" => {
                expected.extend([OsString::from("--"), prompt.into()]);
                None
            }
            flag => {
                expected.push(format!("{flag}={prompt}").into());
                None
            }
        };
        assert_eq!(
            agent.launch(path, || None, Some(prompt)).unwrap(),
            Launch {
                argv: expected,
                clipboard
            },
            "{id}"
        );
    }
    let pi = selected("pi").unwrap();
    let path = Some(dir.path().as_os_str());
    let launch = pi.launch(path, || None, Some("@private-file")).unwrap();
    assert_eq!(launch.argv, pi.launch(path, || None, None).unwrap().argv);
    assert_eq!(launch.clipboard, Some("@private-file"));
}

#[test]
fn terminal_resolution_prefers_xdg_then_gnome_then_ordered_fallbacks() {
    let dir = installed(&[
        "xdg-terminal-exec",
        "custom-terminal",
        "ptyxis",
        "kgx",
        "gnome-terminal",
        "ghostty",
        "foot",
    ]);
    let path = Some(dir.path().as_os_str());
    assert_eq!(
        terminal(path, || panic!("xdg-terminal-exec must win")).unwrap(),
        [dir.path().join("xdg-terminal-exec").into_os_string()]
    );
    fs::set_permissions(
        dir.path().join("xdg-terminal-exec"),
        fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    assert_eq!(
        terminal(path, || Some(("custom-terminal".into(), "-x".into()))).unwrap(),
        [
            dir.path().join("custom-terminal").into_os_string(),
            "-x".into()
        ]
    );
    assert_eq!(
        terminal(path, || Some(("gnome-terminal".into(), "-e".into()))).unwrap(),
        [
            dir.path().join("gnome-terminal").into_os_string(),
            "--".into()
        ]
    );
    for (name, flag) in [
        ("ptyxis", "--"),
        ("kgx", "--"),
        ("gnome-terminal", "--"),
        ("ghostty", "-e"),
        ("foot", "--"),
    ] {
        assert_eq!(
            terminal(path, || Some(("unavailable".into(), "-x".into()))).unwrap(),
            [dir.path().join(name).into_os_string(), flag.into()],
            "{name}"
        );
        fs::remove_file(dir.path().join(name)).unwrap();
    }
    assert_eq!(
        terminal(path, || None).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
}

#[test]
fn missing_cli_does_not_start_a_terminal_or_switch_agents() {
    let dir = installed(&["xdg-terminal-exec", "claude"]);
    let path = Some(dir.path().as_os_str());
    let error = selected("codex")
        .unwrap()
        .launch(path, || None, None)
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert_eq!(error.to_string(), "codex not found");
}
