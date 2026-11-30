//! The Notion API over HTTP, for `domain::notion`. Blocking: the import runs on its own thread.
//! The token is held in memory for the length of one import and never written or logged.

use crate::domain::bookmarks::is_public_target;
use crate::domain::notion::Api;
use crate::domain::pages::attachments::MAX_BYTES;
use crate::shared::error::{AppError, AppResult};
use serde_json::Value;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const BASE: &str = "https://api.notion.com/v1/";
const VERSION: &str = "2026-03-11";
/// Notion allows about three requests a second on average.
const PACE: Duration = Duration::from_millis(340);
const RETRIES: u32 = 5;

pub struct Http {
    token: String,
    client: reqwest::Client,
    last: Mutex<Option<Instant>>,
}

fn remote(e: impl std::fmt::Display) -> AppError {
    AppError::Remote(e.to_string())
}

impl Http {
    pub fn new(token: String) -> AppResult<Self> {
        // Every hop of a redirect is held to the rule the first address met: a file URL must
        // not lead the app to a private address.
        let redirects = reqwest::redirect::Policy::custom(|attempt| {
            let url = attempt.url().as_str();
            if attempt.previous().len() >= 5
                || !url.starts_with("https://")
                || !is_public_target(url)
            {
                attempt.stop()
            } else {
                attempt.follow()
            }
        });
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .redirect(redirects)
            .build()
            .map_err(remote)?;
        Ok(Self {
            token: token.trim().to_owned(),
            client,
            last: Mutex::new(None),
        })
    }

    fn pace(&self) {
        let mut last = self.last.lock().unwrap();
        if let Some(wait) = last.and_then(|at| PACE.checked_sub(at.elapsed())) {
            std::thread::sleep(wait);
        }
        *last = Some(Instant::now());
    }

    /// One API call. Waits and retries when Notion says to slow down or is briefly unwell.
    fn call(&self, path: &str, body: Option<&Value>) -> AppResult<Value> {
        for attempt in 0.. {
            self.pace();
            let url = format!("{BASE}{path}");
            let request = match body {
                Some(body) => self
                    .client
                    .post(&url)
                    .header("Content-Type", "application/json")
                    .body(body.to_string()),
                None => self.client.get(&url),
            };
            let request = request
                .bearer_auth(&self.token)
                .header("Notion-Version", VERSION);
            let (status, retry_after, bytes) = tauri::async_runtime::block_on(async {
                let response = request.send().await.map_err(remote)?;
                let status = response.status();
                let retry_after = response
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
                Ok::<_, AppError>((status, retry_after, response.bytes().await.map_err(remote)?))
            })?;
            let busy = status.as_u16() == 429 || matches!(status.as_u16(), 502..=504 | 529);
            if busy && attempt < RETRIES {
                std::thread::sleep(Duration::from_secs(retry_after.unwrap_or(1).min(60)));
                continue;
            }
            let json: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            if !status.is_success() {
                let message = json["message"].as_str().unwrap_or("no details");
                return Err(AppError::Remote(format!("{} {message}", status.as_u16())));
            }
            return Ok(json);
        }
        unreachable!("the loop returns")
    }
}

impl Api for Http {
    fn get(&self, path: &str) -> AppResult<Value> {
        self.call(path, None)
    }

    fn post(&self, path: &str, body: &Value) -> AppResult<Value> {
        self.call(path, Some(body))
    }

    /// Files are fetched without the token: Notion's file URLs are signed, and other hosts
    /// must never see it. Only public https addresses, and nothing over the attachment limit.
    fn download(&self, url: &str) -> AppResult<Vec<u8>> {
        if !url.starts_with("https://") || !is_public_target(url) {
            return Err(AppError::Remote("not a public https address".into()));
        }
        tauri::async_runtime::block_on(async {
            let mut response = self.client.get(url).send().await.map_err(remote)?;
            if !response.status().is_success() {
                return Err(AppError::Remote(response.status().as_u16().to_string()));
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(remote)? {
                bytes.extend_from_slice(&chunk);
                if bytes.len() > MAX_BYTES {
                    return Err(AppError::Remote("the file is too large".into()));
                }
            }
            Ok(bytes)
        })
    }
}
