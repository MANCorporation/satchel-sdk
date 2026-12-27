//! Websites and web services. The first use asks the user (satchel.toml needs
//! `[permissions.internet]`). In an app with a window, use it in `ui::background`.
use crate::{Error, Result};
use serde_json::Value;

fn failed(url: &str, e: ureq::Error) -> Error {
    match crate::status(crate::Permission::Internet) {
        Ok(crate::Status::Denied) => Error::new("The user did not allow the internet.", "It can be allowed in Settings."),
        Ok(crate::Status::Undeclared) => Error::new("The app does not list the internet.", "Add [permissions.internet] with a `reason` to satchel.toml."),
        _ => Error::new(format!("{url}: {e}."), "Check the address and the connection."),
    }
}

/// The page as text.
pub fn text(url: &str) -> Result<String> {
    ureq::get(url).call().and_then(|mut r| r.body_mut().read_to_string()).map_err(|e| failed(url, e))
}

/// A web service's answer.
pub fn json(url: &str) -> Result<Value> {
    ureq::get(url).call().and_then(|mut r| r.body_mut().read_json()).map_err(|e| failed(url, e))
}

/// Sends JSON and returns the JSON answer.
pub fn post(url: &str, body: &Value) -> Result<Value> {
    ureq::post(url).send_json(body).and_then(|mut r| r.body_mut().read_json()).map_err(|e| failed(url, e))
}

/// For everything else (headers, other methods, big downloads).
pub use ureq;
