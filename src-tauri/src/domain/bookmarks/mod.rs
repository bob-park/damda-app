//! Link previews for bookmark blocks: fetch a web page's title, description and icon.
//! Parsing is pure; fetching refuses anything that is not a public web page.

pub mod commands;

use crate::shared::error::AppResult;
use serde::Serialize;
use std::net::{IpAddr, ToSocketAddrs};
use std::time::Duration;

/// How much of a page is read looking for its metadata.
const MAX_BYTES: usize = 512 * 1024;
const MAX_CHARS: usize = 300;
const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_REDIRECTS: usize = 5;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkPreview {
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

impl LinkPreview {
    fn bare(url: &str) -> Self {
        LinkPreview {
            url: url.to_string(),
            title: None,
            description: None,
            icon: None,
        }
    }
}

/// `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&nbsp;` and numeric references; anything else stays.
fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let decoded = rest[1..]
            .find(';')
            .filter(|end| *end <= 10)
            .and_then(|end| {
                let name = &rest[1..=end];
                let ch = match name {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some(' '),
                    _ => name
                        .strip_prefix("#x")
                        .or_else(|| name.strip_prefix("#X"))
                        .map(|hex| u32::from_str_radix(hex, 16))
                        .or_else(|| name.strip_prefix('#').map(str::parse))
                        .and_then(Result::ok)
                        .and_then(char::from_u32),
                };
                ch.map(|c| (c, end + 2))
            });
        match decoded {
            Some((ch, used)) => {
                out.push(ch);
                rest = &rest[used..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Decoded, whitespace collapsed, cut to `MAX_CHARS`; `None` when nothing is left.
fn clean(text: &str) -> Option<String> {
    let text = decode_entities(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let text: String = text.chars().take(MAX_CHARS).collect();
    (!text.is_empty()).then_some(text)
}

/// The value of attribute `name` in the inside of one tag (`name="v"`, `name='v'` or `name=v`).
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find(name) {
        let at = from + found;
        from = at + name.len();
        let boundary = at == 0 || lower.as_bytes()[at - 1].is_ascii_whitespace();
        let value = tag[from..].trim_start();
        let Some(value) = value.strip_prefix('=').filter(|_| boundary) else {
            continue;
        };
        let value = value.trim_start();
        return Some(match value.chars().next() {
            Some(q @ ('"' | '\'')) => value[1..].split(q).next().unwrap_or(""),
            _ => value
                .split(|c: char| c.is_ascii_whitespace() || c == '>')
                .next()
                .unwrap_or(""),
        });
    }
    None
}

/// The inside of every `<name …>` tag, in document order.
fn tags<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    let lower = html.to_ascii_lowercase();
    let open = format!("<{name}");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = lower[from..].find(&open) {
        let start = from + found + open.len();
        let Some(len) = html[start..].find('>') else {
            break;
        };
        // `<metadata>` is not `<meta>`.
        if html[start..].starts_with(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>') {
            out.push(&html[start..start + len]);
        }
        from = start + len;
    }
    out
}

/// og:title / twitter:title / `<title>`, og:description / meta description, and the first
/// `rel~=icon` link made absolute. A page with no metadata yields only the URL.
pub fn parse_preview(url: &str, html: &str) -> LinkPreview {
    let metas = tags(html, "meta");
    let meta = |key: &str| {
        metas.iter().find_map(|tag| {
            let name = attr(tag, "property").or_else(|| attr(tag, "name"))?;
            name.eq_ignore_ascii_case(key)
                .then(|| attr(tag, "content"))
                .flatten()
                .and_then(clean)
        })
    };
    let lower = html.to_ascii_lowercase();
    let title_tag = lower.find("<title").and_then(|at| {
        let start = at + html[at..].find('>')? + 1;
        let end = start + lower[start..].find("</title")?;
        clean(&html[start..end])
    });
    let icon = tags(html, "link")
        .iter()
        .find(|tag| {
            attr(tag, "rel").is_some_and(|rel| {
                rel.split_ascii_whitespace()
                    .any(|r| r.eq_ignore_ascii_case("icon"))
            })
        })
        .and_then(|tag| attr(tag, "href"))
        .and_then(|href| {
            reqwest::Url::parse(url)
                .ok()?
                .join(&decode_entities(href))
                .ok()
        })
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .map(String::from);

    LinkPreview {
        url: url.to_string(),
        title: meta("og:title")
            .or_else(|| meta("twitter:title"))
            .or(title_tag),
        description: meta("og:description").or_else(|| meta("description")),
        icon,
    }
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            !(v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.octets()[0] == 0 // 0.0.0.0/8, "this network"
                || v4.is_broadcast()
                || v4.is_multicast()
                || v4.octets()[0] == 100 && (v4.octets()[1] & 0xc0) == 64) // carrier-grade NAT
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            let o = v6.octets();
            if v6.is_loopback() || v6.is_unspecified() {
                return false;
            }
            // Addresses that are really an IPv4 address in IPv6 clothing are judged by that
            // address: IPv4-mapped, IPv4-compatible (::a.b.c.d), NAT64 (64:ff9b::/96), 6to4 (2002::/16).
            let embedded = if let Some(v4) = v6.to_ipv4_mapped() {
                Some(v4)
            } else if s[..6] == [0, 0, 0, 0, 0, 0]
                || (s[0] == 0x64 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0])
            {
                Some(std::net::Ipv4Addr::new(o[12], o[13], o[14], o[15]))
            } else if s[0] == 0x2002 {
                Some(std::net::Ipv4Addr::new(o[2], o[3], o[4], o[5]))
            } else {
                None
            };
            if let Some(v4) = embedded {
                return is_public_ip(IpAddr::V4(v4));
            }
            !(v6.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // unique local
                || (s[0] & 0xffc0) == 0xfe80) // link local
        }
    }
}

/// True for an http(s) URL whose host resolves only to public addresses. A note can hold any
/// URL, so this keeps a bookmark from reading local files or probing the home network.
pub fn is_public_target(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let (Some(host), Some(port)) = (parsed.host_str(), parsed.port_or_known_default()) else {
        return false;
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    match (host, port).to_socket_addrs() {
        Ok(addrs) => {
            let addrs: Vec<_> = addrs.collect();
            !addrs.is_empty() && addrs.iter().all(|a| is_public_ip(a.ip()))
        }
        Err(_) => false,
    }
}

/// The `charset=` label in a Content-Type value or in the head of an HTML page.
fn charset_label(text: &str) -> Option<&str> {
    let after = &text[text.find("charset=")? + "charset=".len()..];
    let label = after
        .trim_start_matches(['"', '\''])
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .next()?;
    (!label.is_empty()).then_some(label)
}

/// Page bytes as text. The charset comes from the Content-Type header, else from a `<meta>` in
/// the first bytes of the page, else UTF-8: many Korean sites are still served in EUC-KR.
fn decode(content_type: Option<&str>, body: &[u8]) -> String {
    let head = String::from_utf8_lossy(&body[..body.len().min(2048)]).to_ascii_lowercase();
    let encoding = content_type
        .and_then(charset_label)
        .or_else(|| charset_label(&head))
        .and_then(|label| encoding_rs::Encoding::for_label(label.as_bytes()))
        .unwrap_or(encoding_rs::UTF_8);
    encoding.decode(body).0.into_owned()
}

/// The preview of a web page. Never fails for a reason on the network's side: a refused,
/// slow, huge or non-HTML target yields the URL alone, which the block shows as a plain link.
pub async fn fetch_preview(url: &str) -> AppResult<LinkPreview> {
    fetch_with(url, false, TIMEOUT).await
}

/// `allow_private` exists for tests, which serve pages from a loopback port.
async fn fetch_with(url: &str, allow_private: bool, timeout: Duration) -> AppResult<LinkPreview> {
    Ok(try_fetch(url, allow_private, timeout)
        .await
        .unwrap_or_else(|| LinkPreview::bare(url)))
}

async fn try_fetch(url: &str, allow_private: bool, timeout: Duration) -> Option<LinkPreview> {
    if !allow_private && !is_public_target(url) {
        return None;
    }
    // Every hop of a redirect is held to the same rule as the first address.
    let redirects = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= MAX_REDIRECTS
            || (!allow_private && !is_public_target(attempt.url().as_str()))
        {
            attempt.stop()
        } else {
            attempt.follow()
        }
    });
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .redirect(redirects)
        .user_agent("Mozilla/5.0 (Macintosh) Damda link preview")
        .build()
        .ok()?;
    let mut response = client.get(url).send().await.ok()?;
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_ascii_lowercase);
    let is_html = content_type
        .as_deref()
        .is_some_and(|v| v.starts_with("text/html"));
    if !response.status().is_success() || !is_html {
        return None;
    }
    let mut body: Vec<u8> = Vec::new();
    while body.len() < MAX_BYTES {
        match response.chunk().await.ok()? {
            Some(chunk) => body.extend_from_slice(&chunk),
            None => break,
        }
    }
    body.truncate(MAX_BYTES);
    let mut preview = parse_preview(url, &decode(content_type.as_deref(), &body));
    // The webview loads the icon itself, so it is held to the same rule as the page.
    preview.icon = preview.icon.filter(|icon| is_public_target(icon));
    (preview != LinkPreview::bare(url)).then_some(preview)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    #[test]
    fn prefers_og_tags_then_twitter_then_title() {
        let html = r#"<html><head><title>Plain title</title>
            <meta name="twitter:title" content="Twitter title">
            <meta property="og:title" content="OG title">
            <meta name="description" content="Meta description">
            <meta property='og:description' content='OG description'></head></html>"#;
        let p = parse_preview("https://a.example/x", html);
        assert_eq!(p.title.as_deref(), Some("OG title"));
        assert_eq!(p.description.as_deref(), Some("OG description"));

        let p = parse_preview(
            "https://a.example/x",
            r#"<TITLE>Plain</TITLE><META NAME="twitter:title" CONTENT="Tw">"#,
        );
        assert_eq!(p.title.as_deref(), Some("Tw"));
        let p = parse_preview("https://a.example/x", "<title>Only title</title>");
        assert_eq!(p.title.as_deref(), Some("Only title"));
        assert_eq!(p.description, None);
    }

    #[test]
    fn resolves_a_relative_icon_against_the_page_url() {
        let p = parse_preview(
            "https://a.example/docs/page.html",
            r#"<link rel="shortcut icon" href="/fav.png">"#,
        );
        assert_eq!(p.icon.as_deref(), Some("https://a.example/fav.png"));
        let p = parse_preview(
            "https://a.example/docs/page.html",
            r#"<link href="img/i.svg" rel="icon">"#,
        );
        assert_eq!(p.icon.as_deref(), Some("https://a.example/docs/img/i.svg"));
        let p = parse_preview(
            "https://a.example/",
            r#"<link rel="icon" href="https://cdn.example/i.ico"><link rel="stylesheet" href="/x.css">"#,
        );
        assert_eq!(p.icon.as_deref(), Some("https://cdn.example/i.ico"));
        // Not a web address: dropped rather than handed to an <img>.
        let p = parse_preview(
            "https://a.example/",
            r#"<link rel="icon" href="javascript:alert(1)">"#,
        );
        assert_eq!(p.icon, None);
    }

    #[test]
    fn decodes_entities_and_collapses_whitespace_and_truncates() {
        let html = format!(
            "<title>  Tom &amp; Jerry&#39;s\n   &quot;show&quot; &#x1F35A; &lt;b&gt;  </title><meta name=description content=\"{}\">",
            "가".repeat(400)
        );
        let p = parse_preview("https://a.example/", &html);
        assert_eq!(p.title.as_deref(), Some("Tom & Jerry's \"show\" 🍚 <b>"));
        assert_eq!(p.description.unwrap().chars().count(), 300);
    }

    #[test]
    fn returns_only_the_url_for_html_without_metadata_or_for_garbage() {
        for html in [
            "",
            "<html><body>hi</body></html>",
            "<title></title>",
            "<meta property=og:title>",
            "\u{0}\u{1}<<<>>>",
            "<title>unclosed",
        ] {
            let p = parse_preview("https://a.example/x", html);
            assert_eq!(
                p,
                LinkPreview {
                    url: "https://a.example/x".into(),
                    title: None,
                    description: None,
                    icon: None
                },
                "{html:?}"
            );
        }
    }

    #[test]
    fn refuses_non_http_schemes_and_private_hosts() {
        for url in [
            "file:///etc/passwd",
            "ftp://example.com/",
            "javascript:alert(1)",
            "http://localhost/",
            "http://127.0.0.1:8080/",
            "http://10.0.0.1/",
            "http://192.168.1.1/",
            "http://172.16.0.1/",
            "http://169.254.1.1/",
            "http://[::1]/",
            "http://0.0.0.0/",
            "http://[fc00::1]/",
            "http://[fe80::1]/",
            // IPv6 forms that carry a private IPv4 address inside them.
            "http://[64:ff9b::7f00:1]/",
            "http://[2002:c0a8:0101::1]/",
            "http://[::192.168.1.1]/",
            "http://[::ffff:10.0.0.1]/",
            "not a url",
            "http://",
        ] {
            assert!(!is_public_target(url), "{url}");
        }
        assert!(is_public_target("https://93.184.216.34/"));
        assert!(is_public_target("http://8.8.8.8:80/x"));
        assert!(is_public_target("http://[2606:4700:4700::1111]/"));
        assert!(is_public_target("http://[64:ff9b::808:808]/"));
    }

    /// Serves one canned response on a loopback port and returns the URL to it.
    fn serve(response: Vec<u8>, delay: Duration) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/page", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                std::thread::sleep(delay);
                let _ = stream.write_all(&response);
            }
        });
        url
    }

    fn http(content_type: &str, body: &[u8]) -> Vec<u8> {
        let mut out = format!("HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
        out.extend_from_slice(body);
        out
    }

    fn fetch(url: &str, timeout: Duration) -> LinkPreview {
        tauri::async_runtime::block_on(fetch_with(url, true, timeout)).unwrap()
    }

    #[test]
    fn fetches_and_parses_an_html_page() {
        let url = serve(
            http("text/html; charset=utf-8", b"<title>Hello</title>"),
            Duration::ZERO,
        );
        assert_eq!(
            fetch(&url, Duration::from_secs(5)).title.as_deref(),
            Some("Hello")
        );
    }

    #[test]
    fn a_slow_or_huge_or_non_html_response_falls_back_to_the_url() {
        let bare = |url: &str| LinkPreview {
            url: url.into(),
            title: None,
            description: None,
            icon: None,
        };

        let slow = serve(
            http("text/html", b"<title>Late</title>"),
            Duration::from_millis(800),
        );
        assert_eq!(fetch(&slow, Duration::from_millis(200)), bare(&slow));

        let pdf = serve(
            http("application/pdf", b"<title>Not html</title>"),
            Duration::ZERO,
        );
        assert_eq!(fetch(&pdf, Duration::from_secs(5)), bare(&pdf));

        // The title sits past the read limit: the page is cut off before it, not read whole.
        let mut big = vec![b' '; MAX_BYTES + 10];
        big.extend_from_slice(b"<title>Too far</title>");
        let huge = serve(http("text/html", &big), Duration::ZERO);
        assert_eq!(fetch(&huge, Duration::from_secs(5)), bare(&huge));

        // Nothing listens here.
        let dead = "http://127.0.0.1:9/";
        assert_eq!(fetch(dead, Duration::from_secs(2)), bare(dead));
    }

    #[test]
    fn the_public_entry_point_refuses_a_private_address_without_connecting() {
        let url = serve(http("text/html", b"<title>Secret</title>"), Duration::ZERO);
        let got = tauri::async_runtime::block_on(fetch_preview(&url)).unwrap();
        assert_eq!(got.title, None);
    }

    #[test]
    fn an_icon_on_a_private_address_is_dropped() {
        let html = br#"<title>T</title><link rel="icon" href="http://192.168.0.1/favicon.ico">"#;
        let url = serve(http("text/html", html), Duration::ZERO);
        let got = fetch(&url, Duration::from_secs(5));
        assert_eq!(got.title.as_deref(), Some("T"));
        assert_eq!(got.icon, None);
    }

    /// "한글 제목" in EUC-KR.
    const EUC_KR_TITLE: &[u8] = &[0xc7, 0xd1, 0xb1, 0xdb, 0x20, 0xc1, 0xa6, 0xb8, 0xf1];

    #[test]
    fn decodes_a_page_in_the_charset_its_header_names() {
        let mut body = b"<title>".to_vec();
        body.extend_from_slice(EUC_KR_TITLE);
        body.extend_from_slice(b"</title>");
        let url = serve(http("text/html; charset=EUC-KR", &body), Duration::ZERO);
        assert_eq!(
            fetch(&url, Duration::from_secs(5)).title.as_deref(),
            Some("한글 제목")
        );
    }

    #[test]
    fn decodes_a_page_in_the_charset_its_meta_tag_names() {
        for meta in [
            &b"<meta charset=\"euc-kr\">"[..],
            &b"<meta http-equiv='Content-Type' content='text/html; charset=euc-kr'>"[..],
        ] {
            let mut body = meta.to_vec();
            body.extend_from_slice(b"<title>");
            body.extend_from_slice(EUC_KR_TITLE);
            body.extend_from_slice(b"</title>");
            let url = serve(http("text/html", &body), Duration::ZERO);
            assert_eq!(
                fetch(&url, Duration::from_secs(5)).title.as_deref(),
                Some("한글 제목")
            );
        }
    }

    #[test]
    fn an_unknown_charset_label_falls_back_to_utf_8() {
        assert_eq!(
            decode(
                Some("text/html; charset=klingon"),
                "<title>ok</title>".as_bytes()
            ),
            "<title>ok</title>"
        );
        assert_eq!(
            decode(None, "<title>한글</title>".as_bytes()),
            "<title>한글</title>"
        );
    }
}
