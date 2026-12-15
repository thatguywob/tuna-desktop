//! Live opt-in and launch for the shell's open-agent binding.

use std::ffi::OsString;

use gtk4::gio;
use gtk4::prelude::*;
use tuna_agents::{Agent, DEFAULT_AGENT_KEY};
use tuna_shell_control::{GRAB_IGNORE_AUTOREPEAT, MODE_NORMAL, MODE_OVERVIEW};

use crate::keybindings::{Action, Binding};

const OPEN_AGENT: &str = "open-agent";

pub fn selected(settings: Option<&gio::Settings>) -> Option<Agent> {
    tuna_agents::selected(settings?.string(DEFAULT_AGENT_KEY).as_str())
}

pub fn add_bindings(
    list: &mut Vec<Binding>,
    agent: Option<&gio::Settings>,
    shortcuts: Option<&gio::Settings>,
) {
    let Some(shortcuts) = shortcuts.filter(|s| {
        s.settings_schema()
            .is_some_and(|schema| schema.has_key(OPEN_AGENT))
    }) else {
        return;
    };
    if selected(agent).is_none() {
        return;
    }
    list.extend(
        shortcuts
            .strv(OPEN_AGENT)
            .iter()
            .filter(|key| !key.is_empty())
            .map(|key| Binding {
                action: Action::OpenAgent,
                accelerator: key.to_string(),
                modes: MODE_NORMAL | MODE_OVERVIEW,
                flags: GRAB_IGNORE_AUTOREPEAT,
            }),
    );
}

pub fn open(agent: Agent) -> Result<(), String> {
    let launch = agent
        .launch(std::env::var_os("PATH").as_deref(), gnome_terminal, None)
        .map_err(|error| error.to_string())?;
    let argv: Vec<_> = launch.argv.iter().map(OsString::as_os_str).collect();
    gio::Subprocess::newv(&argv, gio::SubprocessFlags::NONE)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn gnome_terminal() -> Option<(String, String)> {
    let settings = crate::settings("org.gnome.desktop.default-applications.terminal")?;
    Some((
        settings.string("exec").to_string(),
        settings.string("exec-arg").to_string(),
    ))
}
