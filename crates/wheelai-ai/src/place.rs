//! Where an AI without a fixed address lives: the user's Azure OpenAI resource, their Cloudflare
//! account, or any service that speaks the OpenAI API. Kept in the system's safe next to the
//! key, checked again each time it's read, and only ever HTTPS with no name, password, query or
//! fragment in it, so a key can't be sent anywhere the user didn't mean.
use crate::{Check, Kind, keys};

/// An AI's API address, and the model the user named when the service names them per user.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The address requests start from, without a trailing slash.
    pub base: String,
    pub model: Option<String>,
}

const WRONG: &str = "Check the address";
/// Azure's own host names for OpenAI resources.
const AZURE: [&str; 3] = [
    ".openai.azure.com",
    ".services.ai.azure.com",
    ".cognitiveservices.azure.com",
];

/// A host name: dot-separated labels of letters, digits and inner dashes.
fn host(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 253
        && h.split('.').all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}
/// An HTTPS address split into its lowercase host, with any port, and its path without a
/// trailing slash. Anything else in it is refused.
fn https(address: &str) -> Option<(String, String)> {
    let address = address.trim();
    if address.len() > 200 || !address.get(..8)?.eq_ignore_ascii_case("https://") {
        return None;
    }
    let rest = &address[8..];
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let authority = authority.to_ascii_lowercase();
    let (name, port) = match authority.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (authority.as_str(), None),
    };
    let port_ok = port.is_none_or(|p| {
        p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u16>().is_ok_and(|p| p > 0)
    });
    let path = path.trim_end_matches('/');
    let path_ok = path
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'.' | b'_' | b'~'))
        && path
            .split('/')
            .skip(1)
            .all(|s| !s.is_empty() && s != "." && s != "..");
    (host(name) && port_ok && path_ok).then(|| (authority.clone(), path.to_string()))
}
/// Checks what the user typed and turns it into the place requests go.
pub fn parse(kind: Kind, address: &str, model: &str) -> Check<Place> {
    let model = model.trim();
    if !wheelai_core::model_id(model) {
        return Err("Check the model name".into());
    }
    let model = (!model.is_empty()).then(|| model.to_string());
    match kind {
        Kind::Azure => {
            let (host, path) = https(address).ok_or(WRONG)?;
            if !AZURE.iter().any(|s| host.ends_with(s))
                || !matches!(path.as_str(), "" | "/openai" | "/openai/v1")
            {
                return Err(WRONG.into());
            }
            Ok(Place {
                base: format!("https://{host}/openai/v1"),
                model: Some(model.ok_or("Enter the deployment name")?),
            })
        }
        Kind::Cloudflare => {
            let id = address.trim().to_ascii_lowercase();
            if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Check the account ID".into());
            }
            Ok(Place {
                base: format!("https://api.cloudflare.com/client/v4/accounts/{id}/ai/v1"),
                model: None,
            })
        }
        Kind::Compatible => {
            let (host, path) = https(address).ok_or(WRONG)?;
            Ok(Place {
                base: format!("https://{host}{path}"),
                model,
            })
        }
        _ => Err(WRONG.into()),
    }
}
/// The safe's name for this AI's address, next to its key.
fn entry(kind: Kind) -> String {
    format!("{}-address", kind.id())
}
/// The address saved for this AI, if it still checks out.
pub fn load(kind: Kind) -> Option<Place> {
    let saved = keys::load(&entry(kind))?;
    let (address, model) = saved.split_once('|')?;
    parse(kind, address, model).ok()
}
/// Saves what the user typed, once [`parse`] accepted it.
pub fn save(kind: Kind, address: &str, model: &str) -> Check<()> {
    keys::save(
        &entry(kind),
        &format!("{}|{}", address.trim(), model.trim()),
    )
    .map_err(|_| "Couldn't save the address".into())
}
pub fn forget(kind: Kind) -> Check<()> {
    keys::forget(&entry(kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn azure_endpoints_only() {
        let p = parse(
            Kind::Azure,
            " https://Contoso.openai.azure.com/ ",
            "Rewriter-Prod",
        )
        .unwrap();
        assert_eq!(p.base, "https://contoso.openai.azure.com/openai/v1");
        assert_eq!(p.model.as_deref(), Some("Rewriter-Prod"));
        let p = parse(
            Kind::Azure,
            "https://x.services.ai.azure.com/openai/v1",
            "gpt",
        )
        .unwrap();
        assert_eq!(p.base, "https://x.services.ai.azure.com/openai/v1");
        for a in [
            "http://contoso.openai.azure.com",
            "https://contoso.openai.azure.com.evil.example",
            "https://evil.example/openai.azure.com",
            "https://contoso.openai.azure.com/other",
            "https://user@contoso.openai.azure.com",
        ] {
            assert!(parse(Kind::Azure, a, "gpt").is_err(), "{a}");
        }
        assert_eq!(
            parse(Kind::Azure, "https://contoso.openai.azure.com", ""),
            Err("Enter the deployment name".into())
        );
    }
    #[test]
    fn cloudflare_account_ids() {
        let p = parse(Kind::Cloudflare, "023E105F4ECEF8AD9CA31A8372D0C353", "").unwrap();
        assert_eq!(
            p.base,
            "https://api.cloudflare.com/client/v4/accounts/023e105f4ecef8ad9ca31a8372d0c353/ai/v1"
        );
        for a in [
            "",
            "023e105f",
            "https://api.cloudflare.com",
            &"g".repeat(32),
        ] {
            assert!(parse(Kind::Cloudflare, a, "").is_err(), "{a}");
        }
    }
    #[test]
    fn other_services_over_https_only() {
        let p = parse(Kind::Compatible, "https://API.example.com:8443/v1/", "").unwrap();
        assert_eq!(
            (p.base.as_str(), p.model),
            ("https://api.example.com:8443/v1", None)
        );
        let p = parse(Kind::Compatible, "https://h.example/v1", "Org/Model-7B").unwrap();
        assert_eq!(p.model.as_deref(), Some("Org/Model-7B"));
        for a in [
            "http://api.example.com/v1",
            "https://user:pass@api.example.com",
            "https://api.example.com/v1?key=x",
            "https://api.example.com/v1#x",
            "https://api.example.com/../v1",
            "https://api.example.com//v1",
            "https://api.example.com:0",
            "https://api.example.com:99999",
            "https://-bad.example",
            "https://api example.com",
            "https://api.example.com/v1\nurl = x",
            "file:///etc/passwd",
        ] {
            assert!(parse(Kind::Compatible, a, "").is_err(), "{a}");
        }
        assert!(parse(Kind::Compatible, "https://h.example", "bad model").is_err());
        assert!(parse(Kind::Groq, "https://h.example", "").is_err());
    }
}
