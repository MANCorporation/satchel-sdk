//! A plugin for Atelier: a new command in the Plugins menu.
//! It runs in a sandbox and sees only the file the command is used on.
use satchel::plugin::{self, Answer, Command};

fn main() {
    let commands = [Command::new("shout", "Make Selection Upper Case")];
    plugin::run(&commands, |used| {
        let text = used.selected().to_uppercase();
        vec![Answer::Replace(text), Answer::Message("Done".into())]
    });
}
