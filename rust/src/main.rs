#![cfg_attr(windows, windows_subsystem = "windows")]

#[allow(dead_code)] // wired into the window in the next step
mod bridge;
#[cfg(windows)]
mod win;

fn resolve_address(input: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }

    if input == "about:blank" {
        return Some(input.to_owned());
    }

    if input.starts_with("data:") || input.starts_with("file://") {
        return Some(input.to_owned());
    }

    if input.chars().any(char::is_whitespace) {
        return Some(search_url(input));
    }

    if let Some((scheme, _)) = input.split_once("://") {
        return match scheme.to_ascii_lowercase().as_str() {
            "http" | "https" => Some(input.to_owned()),
            _ => None,
        };
    }

    let host = input
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();

    if is_local_host(&host) {
        Some(format!("http://{input}"))
    } else if host.contains('.') || host.starts_with('[') {
        Some(format!("https://{input}"))
    } else {
        Some(search_url(input))
    }
}

fn is_local_host(host: &str) -> bool {
    let hostname = if host.starts_with('[') {
        host.split(']').next().unwrap_or(host)
    } else {
        host.split(':').next().unwrap_or(host)
    };

    if hostname == "localhost"
        || hostname.ends_with(".localhost")
        || hostname.ends_with(".local")
        || host.starts_with("[::1]")
        || hostname == "0.0.0.0"
        || hostname.starts_with("127.")
    {
        return true;
    }

    let octets = hostname
        .split('.')
        .map(str::parse::<u8>)
        .collect::<Result<Vec<_>, _>>();
    let Ok([a, b, _, _]) = octets.as_deref() else {
        return false;
    };
    *a == 10 || (*a == 192 && *b == 168) || (*a == 172 && (16..=31).contains(b))
}

fn search_url(query: &str) -> String {
    let mut encoded = String::new();
    for byte in query.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(byte as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    format!("https://www.google.com/search?q={encoded}")
}

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    win::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Orie is a Windows-only WebView2 application.");
}

#[cfg(test)]
mod tests {
    use super::resolve_address;

    #[test]
    fn resolves_web_addresses_and_local_hosts() {
        assert_eq!(
            resolve_address("example.com/path"),
            Some("https://example.com/path".to_owned())
        );
        assert_eq!(
            resolve_address("localhost:3000"),
            Some("http://localhost:3000".to_owned())
        );
        assert_eq!(
            resolve_address("192.168.1.2"),
            Some("http://192.168.1.2".to_owned())
        );
        assert_eq!(
            resolve_address("[::1]:8080"),
            Some("http://[::1]:8080".to_owned())
        );
        assert_eq!(
            resolve_address("https://example.com"),
            Some("https://example.com".to_owned())
        );
        assert_eq!(
            resolve_address("about:blank"),
            Some("about:blank".to_owned())
        );
        assert_eq!(
            resolve_address("file:///C:/Users/test/page.html"),
            Some("file:///C:/Users/test/page.html".to_owned())
        );
    }

    #[test]
    fn searches_words_and_rejects_unknown_schemes() {
        assert_eq!(
            resolve_address("two words"),
            Some("https://www.google.com/search?q=two%20words".to_owned())
        );
        assert_eq!(
            resolve_address("javascript:alert(1)"),
            Some("https://www.google.com/search?q=javascript%3Aalert%281%29".to_owned())
        );
        assert_eq!(resolve_address("javascript://alert(1)"), None);
        assert_eq!(resolve_address("  "), None);
    }
}
