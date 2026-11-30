//! Page types. `Page` is the on-disk JSON shape; `PageMeta` is what the index and the tree use.
//! `None` fields are left out of the JSON, so the frontend sees `undefined`, never `null`.

use serde::{Deserialize, Serialize};

/// `Other` keeps a kind written by a newer version, so the page still shows and a rewrite
/// does not change what it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum PageKind {
    Page,
    Database,
    Other(String),
}

impl PageKind {
    pub fn as_str(&self) -> &str {
        match self {
            PageKind::Page => "page",
            PageKind::Database => "database",
            PageKind::Other(kind) => kind,
        }
    }
}

impl From<String> for PageKind {
    fn from(kind: String) -> Self {
        match kind.as_str() {
            "page" => PageKind::Page,
            "database" => PageKind::Database,
            _ => PageKind::Other(kind),
        }
    }
}

impl From<PageKind> for String {
    fn from(kind: PageKind) -> Self {
        kind.as_str().to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// uuid v4, lowercase hyphenated.
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub kind: PageKind,
    /// Order among siblings, ascending.
    pub position: f64,
    /// Unix millis.
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trashed_at: Option<i64>,
    /// BlockNote block array; `[]` when empty.
    pub content: serde_json::Value,
    /// Fields this version does not know. Kept so a rewrite never drops another version's data.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// `Page` without `content` and `extra`: what the index stores and the tree shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageMeta {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub kind: PageKind,
    pub position: f64,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trashed_at: Option<i64>,
}

impl Page {
    pub fn meta(&self) -> PageMeta {
        PageMeta {
            id: self.id.clone(),
            parent_id: self.parent_id.clone(),
            title: self.title.clone(),
            icon: self.icon.clone(),
            kind: self.kind.clone(),
            position: self.position,
            created_at: self.created_at,
            updated_at: self.updated_at,
            trashed_at: self.trashed_at,
        }
    }
}

/// True only for a lowercase hyphenated uuid. Ids become file names, so this guards path traversal.
pub fn is_valid_id(id: &str) -> bool {
    uuid::Uuid::parse_str(id).is_ok_and(|u| u.hyphenated().to_string() == id)
}
