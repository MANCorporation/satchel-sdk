//! `satchel.toml`: who the app is and what it asks for.
use crate::{Problem, Result};
use serde::{Deserialize, Serialize};

/// The newest SDK level this code knows.
const API: u32 = 1;

/// Names only the system itself may use, so an app cannot pass as part of it.
pub const RESERVED: &[&str] = &["com.man.", "com.mancorporation.", "org.gnome.", "org.freedesktop."];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// SDK level the app was made for.
    #[serde(default = "api")]
    pub api: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub developer: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub website: String,
    /// Words the app is also found by in the launcher.
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub permissions: Permissions,
}

fn api() -> u32 {
    API
}

/// What the app may ask the user for. Listing something here does not grant it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internet: Option<Internet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notifications: Option<Notifications>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Internet {
    /// Shown in the question.
    pub reason: String,
    /// Only these addresses ("example.com", "*.example.com"); empty: any.
    #[serde(default)]
    pub hosts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Notifications {
    pub reason: String,
}

/// Text people see in system windows: one line, nothing invisible or reordering.
fn text(what: &str, s: &str, max: usize, required: bool) -> Result<()> {
    if required && s.trim().is_empty() {
        return Err(Problem::new(format!("`{what}` is empty."), format!("Write it in satchel.toml, like {what} = \"…\".")));
    }
    if s.chars().count() > max {
        return Err(Problem::new(format!("`{what}` is too long."), format!("Use at most {max} characters.")));
    }
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e0fff}')
    };
    if s.chars().any(odd) || s.trim() != s {
        return Err(Problem::new(
            format!("`{what}` has invisible characters, or spaces at its start or end."),
            "Type the text again by hand.",
        ));
    }
    Ok(())
}

pub fn check_id(id: &str) -> Result<()> {
    let part = |p: &str| {
        p.starts_with(|c: char| c.is_ascii_lowercase()) && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    };
    if id.len() > 100 || id.split('.').count() < 3 || !id.split('.').all(part) {
        return Err(Problem::new(
            format!("The id {id:?} is not valid."),
            "Use small letters and digits in at least three parts with dots, like com.yourname.myapp.",
        ));
    }
    if let Some(r) = RESERVED.iter().find(|r| id.starts_with(**r)) {
        return Err(Problem::new(format!("Ids starting with {r} belong to the system."), "Start the id with your own name, like com.yourname.myapp."));
    }
    Ok(())
}

fn check_host(host: &str) -> Result<()> {
    let name = host.strip_prefix("*.").unwrap_or(host);
    let label = |l: &str| !l.is_empty() && l.len() < 64 && l.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if name.len() > 253 || !name.contains('.') || !name.split('.').all(label) {
        return Err(Problem::new(
            format!("{host:?} in permissions.internet.hosts is not an address."),
            "Write only the name, like \"api.example.com\" or \"*.example.com\", without https:// or a path.",
        ));
    }
    Ok(())
}

impl Manifest {
    pub fn from_toml(source: &str) -> Result<Self> {
        let m: Self = toml::from_str(source).map_err(|e| {
            let line = e.span().map(|s| source[..s.start.min(source.len())].matches('\n').count() + 1);
            let place = line.map(|l| format!("satchel.toml, line {l}: ")).unwrap_or_default();
            Problem::new(format!("{place}{}", e.message().trim()), "Compare the line with the example in the guide (satchel.toml).")
        })?;
        m.check()?;
        Ok(m)
    }

    pub fn check(&self) -> Result<()> {
        if self.api == 0 || self.api > API {
            return Err(Problem::new(format!("This app needs Satchel level {}; this computer has {API}.", self.api), "Update MAN, or lower `api`."));
        }
        check_id(&self.id)?;
        text("name", &self.name, 40, true)?;
        text("developer", &self.developer, 60, true)?;
        text("summary", &self.summary, 120, false)?;
        text("website", &self.website, 200, false)?;
        if !self.website.is_empty() && !self.website.starts_with("https://") {
            return Err(Problem::new("`website` has to start with https://.", "Write the whole address, like https://example.com."));
        }
        let v = &self.version;
        if v.len() > 30 || v.split('.').count() > 4 || !v.split('.').all(|p| !p.is_empty() && p.len() < 10 && p.bytes().all(|b| b.is_ascii_digit())) {
            return Err(Problem::new(format!("The version {v:?} is not valid."), "Use numbers with dots, like 1.0 or 1.2.3."));
        }
        if self.keywords.len() > 20 {
            return Err(Problem::new("There are more than 20 keywords.", "Keep the most useful ones."));
        }
        for k in &self.keywords {
            text("keywords", k, 30, true)?;
        }
        if let Some(i) = &self.permissions.internet {
            text("permissions.internet.reason", &i.reason, 120, true)?;
            i.hosts.iter().try_for_each(|h| check_host(h))?;
        }
        if let Some(n) = &self.permissions.notifications {
            text("permissions.notifications.reason", &n.reason, 120, true)?;
        }
        Ok(())
    }
}

impl Internet {
    /// Is this address one the app named?
    pub fn covers(&self, host: &str) -> bool {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        self.hosts.is_empty()
            || self.hosts.iter().any(|h| match h.strip_prefix("*.") {
                Some(base) => host.strip_suffix(base).is_some_and(|rest| rest.len() > 1 && rest.ends_with('.')),
                None => host == *h,
            })
    }
}
