//! Shared coding agent selection and launch plans. Callers own settings,
//! process creation and the clipboard; no shell interprets these arguments.

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const SCHEMA: &str = "org.tuna.shell";
pub const DEFAULT_AGENT_KEY: &str = "default-agent";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Agent {
    id: &'static str,
    target: Target,
    prompt: Prompt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Terminal,
    Flatpak(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Prompt {
    Positional,
    Flag(&'static str),
    Clipboard,
}

const fn cli(id: &'static str, prompt: Prompt) -> Agent {
    Agent {
        id,
        target: Target::Terminal,
        prompt,
    }
}

const fn desktop(id: &'static str, app: &'static str, prompt: Prompt) -> Agent {
    Agent {
        id,
        target: Target::Flatpak(app),
        prompt,
    }
}

pub const AGENTS: &[Agent] = &[
    desktop("agents", "org.tunaos.Agents", Prompt::Flag("--prompt")),
    desktop(
        "claude-desktop",
        "com.anthropic.ClaudeDesktop",
        Prompt::Clipboard,
    ),
    desktop("codex-desktop", "com.openai.ChatGPT", Prompt::Clipboard),
    desktop("antigravity", "com.google.Antigravity", Prompt::Clipboard),
    cli("omp", Prompt::Positional),
    cli("claude", Prompt::Positional),
    cli("codex", Prompt::Positional),
    cli("gemini", Prompt::Flag("--prompt-interactive")),
    cli("opencode", Prompt::Flag("--prompt")),
    cli("copilot", Prompt::Flag("--interactive")),
    cli("agy", Prompt::Flag("--prompt-interactive")),
    // `crush run` auto-approves tools. Keep its interactive UI and let
    // the user paste a brief rather than silently switching to that mode.
    cli("crush", Prompt::Clipboard),
    cli("grok", Prompt::Positional),
    cli("pi", Prompt::Positional),
];

/// Only exact registry IDs opt in. A setting is never an executable name.
pub fn selected(id: &str) -> Option<Agent> {
    AGENTS.iter().copied().find(|agent| agent.id == id)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Launch<'a> {
    /// Executable followed by individual argument tokens.
    pub argv: Vec<OsString>,
    /// A brief the caller must copy for manual paste, not pass in argv.
    pub clipboard: Option<&'a str>,
}

impl Agent {
    pub const fn id(self) -> &'static str {
        self.id
    }

    /// Plan a launch on `path`. Query the GNOME terminal preference (its
    /// `exec` and `exec-arg`) only for a CLI without `xdg-terminal-exec`.
    pub fn launch<'a>(
        self,
        path: Option<&OsStr>,
        preferred_terminal: impl FnOnce() -> Option<(String, String)>,
        prompt: Option<&'a str>,
    ) -> io::Result<Launch<'a>> {
        let mut argv = match self.target {
            Target::Terminal => {
                let agent = executable(self.id, path).ok_or_else(|| not_found(self.id))?;
                let mut terminal = terminal(path, preferred_terminal)?;
                terminal.push(agent.into_os_string());
                terminal
            }
            Target::Flatpak(app) => vec![
                executable("flatpak", path)
                    .ok_or_else(|| not_found("flatpak"))?
                    .into_os_string(),
                "run".into(),
                app.into(),
            ],
        };
        let mut clipboard = None;
        if let Some(prompt) = prompt.filter(|text| !text.is_empty()) {
            match self.prompt {
                Prompt::Flag(flag) => argv.push(format!("{flag}={prompt}").into()),
                // Pi treats @file as an attachment even after `--`.
                Prompt::Positional if self.id == "pi" && prompt.starts_with('@') => {
                    clipboard = Some(prompt);
                }
                Prompt::Positional => {
                    argv.extend([OsString::from("--"), OsString::from(prompt)]);
                }
                Prompt::Clipboard => clipboard = Some(prompt),
            }
        }
        Ok(Launch { argv, clipboard })
    }
}

fn terminal(
    path: Option<&OsStr>,
    preferred: impl FnOnce() -> Option<(String, String)>,
) -> io::Result<Vec<OsString>> {
    if let Some(program) = executable("xdg-terminal-exec", path) {
        return Ok(vec![program.into_os_string()]);
    }
    if let Some((name, flag)) = preferred() {
        if let Some(program) = executable(&name, path) {
            let mut argv = vec![program.into_os_string()];
            // GNOME Terminal's legacy `-e` splits a command string.
            // `--` takes the following arguments as an argv instead.
            if Path::new(&name).file_name() == Some(OsStr::new("gnome-terminal")) {
                argv.push("--".into());
            } else if !flag.is_empty() {
                argv.push(flag.into());
            }
            return Ok(argv);
        }
    }
    for (name, flag) in [
        ("ptyxis", "--"),
        ("kgx", "--"),
        ("gnome-terminal", "--"),
        ("ghostty", "-e"),
        ("foot", "--"),
    ] {
        if let Some(program) = executable(name, path) {
            return Ok(vec![program.into_os_string(), flag.into()]);
        }
    }
    Err(io::Error::new(io::ErrorKind::NotFound, "no terminal found"))
}

fn executable(name: &str, path: Option<&OsStr>) -> Option<PathBuf> {
    let usable = |candidate: &Path| {
        candidate
            .metadata()
            .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
    };
    let name = Path::new(name);
    if name.is_absolute() {
        return usable(name).then(|| name.to_owned());
    }
    let candidate = if name.components().count() == 1 {
        std::env::split_paths(path?)
            .map(|dir| dir.join(name))
            .find(|candidate| usable(candidate))?
    } else if usable(name) {
        name.to_owned()
    } else {
        return None;
    };
    if candidate.is_absolute() {
        Some(candidate)
    } else {
        std::path::absolute(candidate).ok()
    }
}

fn not_found(program: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("{program} not found"))
}

#[cfg(test)]
mod tests;
