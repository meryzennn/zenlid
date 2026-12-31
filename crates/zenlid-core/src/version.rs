//! Finds the newest release in an answer of the GitHub API.

use serde::Deserialize;
use std::cmp::Ordering;

pub const HOST: &str = "api.github.com";
/// Previews count as well, which `releases/latest` would leave out. GitHub sorts the names as
/// text, so beta.10 comes after beta.2 and only the whole page is sure to have the newest.
pub const PATH: &str = "/repos/meryzennn/zenlid/releases?per_page=100";
/// The file that every release brings along.
pub const INSTALLER: &str = "Zenlid-Setup.exe";
const DOWNLOADS: &str = "https://github.com/meryzennn/zenlid/releases/download/";

/// A newer version with the address and the SHA-256 of its installer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// The path on github.com.
    pub path: String,
    pub sha256: [u8; 32],
}

#[derive(Deserialize)]
struct Entry {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

/// Compares versions such as `0.2.0` and `0.2.0-beta.3`. A finished version comes after its
/// previews. Anything else has no order.
#[must_use]
pub fn compare(a: &str, b: &str) -> Option<Ordering> {
    fn split(text: &str) -> Option<([u64; 3], Option<&str>)> {
        let (numbers, preview) = match text.split_once('-') {
            Some((numbers, preview)) => (numbers, Some(preview)),
            None => (text, None),
        };
        let mut parts = numbers.split('.').map(|part| part.parse().ok());
        let numbers = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some((numbers, preview))
    }
    let ((a, a_preview), (b, b_preview)) = (split(a)?, split(b)?);
    let previews = match (a_preview, b_preview) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) => {
            let key = |text: &str| -> Vec<(bool, u64, String)> {
                text.split('.')
                    .map(|part| match part.parse() {
                        Ok(number) => (false, number, String::new()),
                        Err(_) => (true, 0, part.to_owned()),
                    })
                    .collect()
            };
            key(a).cmp(&key(b))
        }
    };
    Some(a.cmp(&b).then(previews))
}

fn sha256(digest: &str) -> Option<[u8; 32]> {
    let hex = digest.strip_prefix("sha256:")?;
    let mut bytes = [0; 32];
    if hex.len() != 64 || !hex.is_ascii() {
        return None;
    }
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

/// The newest release after `current` that can be checked. A release without an installer or
/// without its hash is skipped, because nothing would prove what was downloaded.
pub fn newest(json: &[u8], current: &str) -> serde_json::Result<Option<Release>> {
    let entries: Vec<Entry> = serde_json::from_slice(json)?;
    let mut best: Option<Release> = None;
    for entry in entries.into_iter().filter(|entry| !entry.draft) {
        let version = entry.tag_name.trim_start_matches('v');
        let known = best.as_ref().map_or(current, |best| &best.version);
        if compare(version, known) != Some(Ordering::Greater) {
            continue;
        }
        let found = entry.assets.iter().find_map(|asset| {
            let rest = asset.browser_download_url.strip_prefix(DOWNLOADS)?;
            let plain = |c: char| c.is_ascii_alphanumeric() || "./-_".contains(c);
            (asset.name == INSTALLER && rest.chars().all(plain)).then_some(())?;
            Some(Release {
                version: version.to_owned(),
                path: format!("/meryzennn/zenlid/releases/download/{rest}"),
                sha256: sha256(asset.digest.as_deref()?)?,
            })
        });
        best = found.or(best);
    }
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_come_before_the_finished_version() {
        let order = [
            "0.1.0-beta.2",
            "0.1.0-beta.10",
            "0.1.0-dev",
            "0.1.0",
            "0.1.1",
            "0.10.0",
        ];
        for pair in order.windows(2) {
            assert_eq!(compare(pair[0], pair[1]), Some(Ordering::Less), "{pair:?}");
        }
        assert_eq!(compare("1.0", "0.1.0"), None);
        assert_eq!(compare("next", "0.1.0"), None);
    }

    #[test]
    fn only_a_newer_installer_with_a_hash_is_offered() {
        let entry = |tag: &str, draft: bool, url: &str, digest: &str| {
            format!(
                r#"{{"tag_name":"{tag}","draft":{draft},"assets":[{{"name":"{INSTALLER}","browser_download_url":"{url}","digest":{digest}}}]}}"#
            )
        };
        let good = format!("{DOWNLOADS}v0.3.0/{INSTALLER}");
        let hash = format!("\"sha256:{}\"", "ab".repeat(32));
        let json = format!(
            "[{},{},{},{},{}]",
            entry("v0.9.0", true, &good, &hash),
            entry(
                "v0.8.0",
                false,
                "https://example.com/Zenlid-Setup.exe",
                &hash
            ),
            entry("v0.7.0", false, &good, "null"),
            entry("v0.2.0", false, &good, &hash),
            entry("v0.3.0", false, &good, &hash),
        );
        let release = newest(json.as_bytes(), "0.1.0").unwrap().expect("0.3.0");
        assert_eq!(release.version, "0.3.0");
        assert_eq!(release.sha256, [0xab; 32]);
        assert_eq!(newest(json.as_bytes(), "0.3.0").unwrap(), None);
        assert!(newest(b"{}", "0.1.0").is_err());
    }
}
