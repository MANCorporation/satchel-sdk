//! Plugins for Atelier: Satchels with `plugin = "atelier"` in satchel.toml.
//!
//! A plugin adds commands to Atelier's Plugins menu. It runs in the same sandbox as every
//! Satchel and gets the open file only when the user picks one of its commands.
use serde_json::{json, Value};
use std::io::{BufRead, Write};

#[derive(Debug, Clone)]
pub struct Command {
    id: String,
    title: String,
    keys: String,
}

impl Command {
    pub fn new(id: &str, title: &str) -> Self {
        Self { id: id.into(), title: title.into(), keys: String::new() }
    }
    /// Keys for it, like "<Control><Alt>u".
    pub fn keys(mut self, keys: &str) -> Self {
        self.keys = keys.into();
        self
    }
}

/// One use of a command.
#[derive(Debug, Clone, Default)]
pub struct Used {
    pub command: String,
    /// The file's place in the project, like "src/main.rs".
    pub file: String,
    pub text: String,
    /// What is selected, in bytes from the start of `text`.
    pub selection: (usize, usize),
}

impl Used {
    pub fn selected(&self) -> &str {
        self.text.get(self.selection.0..self.selection.1).unwrap_or("")
    }
}

#[derive(Debug, Clone)]
pub enum Answer {
    /// Put this in place of the selection, or at the cursor.
    Replace(String),
    /// Put this in place of the whole file.
    ReplaceAll(String),
    Message(String),
    /// Point at something in the file, with a way to fix it.
    Issue { line: usize, message: String, fix: String },
}

impl Answer {
    fn json(&self) -> Value {
        match self {
            Self::Replace(t) => json!({ "replace": t }),
            Self::ReplaceAll(t) => json!({ "replace_all": t }),
            Self::Message(t) => json!({ "message": t }),
            Self::Issue { line, message, fix } => json!({ "issue": { "line": line, "message": message, "fix": fix } }),
        }
    }
}

/// Tells Atelier the commands and answers until Atelier closes.
pub fn run(commands: &[Command], mut answer: impl FnMut(&Used) -> Vec<Answer>) {
    let say = |v: Value| {
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "{v}").and_then(|_| o.flush());
    };
    say(json!({ "commands": commands.iter().map(|c| json!({ "id": c.id, "title": c.title, "keys": c.keys })).collect::<Vec<_>>() }));
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let text = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
        let at = |i: usize| v["selection"][i].as_u64().unwrap_or(0) as usize;
        let used = Used { command: text("command"), file: text("file"), text: text("text"), selection: (at(0), at(1)) };
        say(json!({ "answers": answer(&used).iter().map(Answer::json).collect::<Vec<_>>() }));
    }
}
