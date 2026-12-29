use super::{fetch, valid_hash};
use java_manager_core::i18n::text;
use serde::Deserialize;
use std::io::{self, Error, Read};

const DOWNLOAD: &str = "https://github.com/bell-sw/Liberica/releases/download/";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

fn canonical(uri: &str) -> String {
    uri.replace("%2B", "+").replace("%2b", "+")
}

fn validate(uri: &str, version: &str, filename: &str) -> io::Result<()> {
    if !version
        .bytes()
        .all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'+' | b'-' | b'_'))
        || !version.starts_with(|c: char| c.is_ascii_digit())
        || !filename.starts_with("bellsoft-")
        || !std::path::Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
        || !filename
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'+' | b'-' | b'_'))
        || canonical(uri) != format!("{DOWNLOAD}{version}/{filename}")
    {
        return Err(Error::other(text::bellsoft_url()));
    }
    Ok(())
}

impl Release {
    fn checksum(self, uri: &str, version: &str, filename: &str) -> io::Result<String> {
        if self.tag_name != version {
            return Err(Error::other(text::bellsoft_version()));
        }
        self.assets
            .into_iter()
            .find(|a| a.name == filename && canonical(&a.browser_download_url) == canonical(uri))
            .and_then(|a| a.digest)
            .and_then(|digest| {
                digest
                    .strip_prefix("sha256:")
                    .filter(|hash| valid_hash(hash))
                    .map(str::to_owned)
            })
            .ok_or_else(|| Error::other(text::bellsoft_hash()))
    }
}

pub(super) fn checksum(uri: &str, version: &str, filename: &str) -> io::Result<String> {
    validate(uri, version, filename)?;
    let tag = version.replace('+', "%2B");
    let url = format!("https://api.github.com/repos/bell-sw/Liberica/releases/tags/{tag}");
    let release: Release = serde_json::from_reader(fetch(&url, 35)?.take(4_000_000))?;
    release.checksum(uri, version, filename)
}

#[cfg(test)]
mod tests {
    use super::*;
    const VERSION: &str = "21.0.1+2";
    const FILE: &str = "bellsoft-jdk21.0.1+2-windows-amd64.zip";
    fn fixture() -> Release {
        Release {
            tag_name: VERSION.into(),
            assets: vec![Asset {
                name: FILE.into(),
                browser_download_url: format!("{DOWNLOAD}{VERSION}/{FILE}").replace('+', "%2B"),
                digest: Some(format!("sha256:{}", "a".repeat(64))),
            }],
        }
    }
    #[test]
    fn accepts_encoded_build_number_only_for_matching_asset() -> io::Result<()> {
        let uri = format!("{DOWNLOAD}{VERSION}/{FILE}");
        validate(&uri, VERSION, FILE)?;
        assert_eq!(fixture().checksum(&uri, VERSION, FILE)?, "a".repeat(64));
        assert!(validate(&uri.replace("bell-sw", "other"), VERSION, FILE).is_err());
        assert!(validate(&uri, "21.0.2+2", FILE).is_err());
        assert!(fixture().checksum(&uri, "21.0.2+2", FILE).is_err());
        assert!(fixture().checksum(&uri, VERSION, "other.zip").is_err());
        assert!(
            fixture()
                .checksum(&uri.replace("Liberica", "other"), VERSION, FILE)
                .is_err()
        );
        Ok(())
    }
    #[test]
    fn refuses_wrong_digest_algorithm() {
        let mut release = fixture();
        for asset in &mut release.assets {
            asset.digest = Some(format!("sha1:{}", "b".repeat(64)));
        }
        assert!(
            release
                .checksum(&format!("{DOWNLOAD}{VERSION}/{FILE}"), VERSION, FILE)
                .is_err()
        );
    }
}
