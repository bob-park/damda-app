//! Opens links from notes in the Mac's default browser or mail app.

use crate::shared::error::{AppError, AppResult};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

/// Only web and mail links leave the app. A note can hold any text as a link, so `file:`,
/// `javascript:` and other apps' URL schemes are refused here as well as in the frontend.
pub fn is_external_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
        && !url.chars().any(char::is_control)
}

#[tauri::command]
pub fn open_external(app: AppHandle, url: String) -> AppResult<()> {
    if !is_external_url(&url) {
        return Err(AppError::InvalidInput(format!(
            "not a web or mail link: {url}"
        )));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| AppError::Io(std::io::Error::other(e.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_and_mail_links_are_external() {
        for ok in [
            "http://a.b",
            "https://a.b/c?d=1",
            "HTTPS://A.B",
            "mailto:a@b.co",
        ] {
            assert!(is_external_url(ok), "{ok}");
        }
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            " https://a.b",
            "data:text/html,x",
            "damda://page/x",
            "x-apple-reminder://1",
            "https://a.b/\n",
            "",
        ] {
            assert!(!is_external_url(bad), "{bad}");
        }
    }
}
