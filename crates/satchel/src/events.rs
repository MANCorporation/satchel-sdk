//! What happens to the app from outside.
use crate::{allow, call, picked, Permission, Picked, Result};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The app was opened: the first time, or again while it is open. `action` is the
    /// id of the `[[actions]]` entry the user chose. Get the files with [`next_file`].
    Opened { action: Option<String>, files: usize },
    /// The user clicked the app's pill in the MAN Bar.
    Bar,
    /// One of the app's `[[shortcuts]]` was pressed, anywhere.
    Shortcut(String),
    /// These keys already belong to MAN or another app, which keeps them.
    ShortcutTaken(String),
    Focus(bool),
    Look { dark: bool, accent: String },
}

fn event(v: &Value) -> Option<Event> {
    Some(match v["event"].as_str()? {
        "opened" => Event::Opened { action: v["action"].as_str().map(Into::into), files: v["files"].as_u64().unwrap_or(0) as usize },
        "bar" => Event::Bar,
        "shortcut" => Event::Shortcut(v["id"].as_str()?.into()),
        "shortcut-taken" => Event::ShortcutTaken(v["id"].as_str()?.into()),
        "focus" => Event::Focus(v["on"] == true),
        "look" => Event::Look { dark: v["dark"] == true, accent: v["accent"].as_str().unwrap_or("blue").into() },
        _ => return None,
    })
}

/// Calls `f` for every event, in a thread of its own. With windows use `ui::events`.
pub fn events(f: impl Fn(Event) + Send + 'static) -> Result<()> {
    let lost = |e: std::io::Error| crate::Error { message: format!("MAN did not answer: {e}."), fix: "Start the app with `satchel run`.".into() };
    let path = std::env::var_os("SATCHEL_SOCKET").ok_or_else(|| lost(std::io::ErrorKind::NotFound.into()))?;
    let mut s = UnixStream::connect(path).map_err(lost)?;
    s.write_all(b"{\"call\":\"events\"}\n").map_err(lost)?;
    std::thread::spawn(move || {
        for line in BufReader::new(s).lines().map_while(std::io::Result::ok) {
            if let Some(e) = serde_json::from_str(&line).ok().as_ref().and_then(event) {
                f(e);
            }
        }
    });
    Ok(())
}

/// The files the user opened with the app, one after another.
pub fn next_file() -> Result<Option<Picked>> {
    call(json!({ "call": "next_file" })).map(picked)
}

/// Turns the `[[shortcuts]]` on while the app is open; asks the user the first time.
/// [`Event::ShortcutTaken`] tells which keys are somebody else's already.
pub fn shortcuts() -> Result<bool> {
    allow(Permission::Shortcuts)?;
    Ok(call(json!({ "call": "shortcuts" }))?.0 == true)
}
