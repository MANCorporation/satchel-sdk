//! For MAN Corporation's own tools that make apps, like Atelier: running what is in the
//! folder Atelier. Needs `[permissions.developer]`, which other Satchels cannot have.
//!
//! What runs gets its own sandbox, beside the tool's, with its own questions to the user.
use crate::{call, Error, Result};
use serde_json::json;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;

/// The last line of a program's output starts with this; its exit code follows.
pub const END: &str = "\0end ";

fn stream(request: serde_json::Value) -> Result<UnixStream> {
    let f = call(request)?.1.ok_or_else(|| Error::new("MAN did not start it.", "Close the app and open it again."))?;
    Ok(OwnedFd::from(f).into())
}

/// Opens the app built in this project (a folder's name in Atelier). What it prints comes from
/// the stream; closing the stream closes the app.
pub fn run(project: &str) -> Result<UnixStream> {
    stream(json!({ "call": "develop_run", "project": project }))
}

/// Asks the user to add a finished `.satch`, a path in the folder Atelier, to their Satchels.
pub fn install(file: &str) -> Result<()> {
    call(json!({ "call": "develop_install", "file": file })).map(drop)
}

/// Shows a file or folder of the folder Atelier in Files.
pub fn reveal(file: &str) -> Result<()> {
    call(json!({ "call": "develop_reveal", "file": file })).map(drop)
}

/// The installed plugins for Atelier: id and name.
pub fn plugins() -> Result<Vec<(String, String)>> {
    let v = call(json!({ "call": "develop_plugins" }))?.0;
    Ok(v.as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_str()?.into(), p[1].as_str()?.into()))).collect())
}

/// Starts a plugin; the stream is its input and output.
pub fn plugin(id: &str) -> Result<UnixStream> {
    stream(json!({ "call": "develop_plugin", "id": id }))
}
