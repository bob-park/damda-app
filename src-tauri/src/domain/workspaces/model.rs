//! `Workspace` is the on-disk shape of `workspace.json` and what the frontend receives.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    /// uuid v4, lowercase hyphenated; also the folder name.
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Order in the switcher, ascending.
    pub position: f64,
    /// Unix millis.
    pub created_at: i64,
    /// Fields this version does not know, kept across rewrites.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}
