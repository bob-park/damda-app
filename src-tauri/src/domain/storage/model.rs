//! Where the notes live, and what the frontend is told about it.

use serde::Serialize;

/// The user's choice, stored in `settings.storage`. Local until they move their notes to iCloud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Local,
    Icloud,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Local => "local",
            Mode::Icloud => "icloud",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "local" => Some(Mode::Local),
            "icloud" => Some(Mode::Icloud),
            _ => None,
        }
    }
}

/// Whether this Mac can use iCloud Drive right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CloudAvailability {
    Available,
    /// There is no iCloud Drive folder: signed out, or iCloud Drive is off.
    NoDrive,
    /// The folder is there but cannot be written (access denied).
    NoAccess,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStatus {
    pub mode: Mode,
    pub availability: CloudAvailability,
    /// The notes folder in use.
    pub path: String,
    /// Things that need the user's attention: conflicts and saves waiting for the folder.
    pub problems: u32,
}
