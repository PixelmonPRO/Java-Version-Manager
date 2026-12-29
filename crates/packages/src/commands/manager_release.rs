use super::catalog::fetch_body;
mod download;
#[cfg(test)]
#[path = "manager_release/tests.rs"]
mod installation_tests;
mod provenance;
mod replace;
mod restart;
pub use download::ManagerUpdate;
pub use restart::{apply_manager_update, manager_started};
use serde::Deserialize;
use std::{
    io::{self, Read},
    time::{Duration, Instant},
};

const PAGE_SIZE: usize = 30;
const MAX_PAGES: usize = 5;
const MAX_BYTES: u64 = 4_000_000;
const BUDGET: Duration = Duration::from_secs(25);

/// Stable Windows x64 release published in the project's repository.
#[derive(Clone, Debug)]
pub struct ManagerRelease {
    tag: String,
    size: u64,
    checksum: bool,
}
impl ManagerRelease {
    /// Published version tag.
    #[must_use]
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Link constructed locally from a numeric tag.
    #[must_use]
    pub fn url(&self) -> String {
        format!(
            "https://github.com/PixelmonPRO/Java-Version-Manager/releases/tag/{}",
            self.tag
        )
    }
}

#[cfg_attr(test, derive(serde::Serialize))]
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[cfg_attr(test, derive(serde::Serialize))]
#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
}

fn version(value: &str) -> Option<[u32; 3]> {
    let mut parts = value.split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let s = parts.next()?;
        *n = s.parse().ok()?;
        if n.to_string() != s {
            return None;
        }
    }
    parts.next().is_none().then_some(numbers)
}

fn select(releases: Vec<Release>, installed: &str) -> Option<ManagerRelease> {
    let (base, dev) = installed
        .split_once('-')
        .map_or((installed, false), |(base, _)| (base, true));
    let current = version(base)?;
    releases
        .into_iter()
        .filter_map(|release| {
            let tag = release.tag_name;
            let number = tag.strip_prefix('v').unwrap_or(&tag);
            let parsed @ [2, ..] = version(number)? else {
                return None;
            };
            let file = format!("Java-Version-Manager-{number}-windows-x64.zip");
            if release.draft
                || release.prerelease
                || parsed < current
                || (parsed == current && !dev)
            {
                return None;
            }
            let size = release
                .assets
                .iter()
                .find(|a| a.name == file && a.size > 0 && a.state == "uploaded")?
                .size;
            let checksum = tag.starts_with('v')
                && release.assets.iter().any(|a| {
                    a.name == format!("{file}.sha256")
                        && a.state == "uploaded"
                        && (1..=512).contains(&a.size)
                });
            Some((
                parsed,
                ManagerRelease {
                    tag,
                    size,
                    checksum,
                },
            ))
        })
        .max_by_key(|(key, _)| *key)
        .map(|(_, release)| release)
}

fn pages<R: Read>(
    installed: &str,
    mut get: impl FnMut(&str, u64) -> io::Result<R>,
) -> io::Result<Option<ManagerRelease>> {
    let started = Instant::now();
    let mut releases = Vec::new();
    for page in 1..=MAX_PAGES {
        let url = format!(
            "https://api.github.com/repos/PixelmonPRO/Java-Version-Manager/releases?per_page={PAGE_SIZE}&page={page}"
        );
        let remaining = BUDGET.saturating_sub(started.elapsed()).as_secs();
        if remaining == 0 {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let mut bytes = Vec::new();
        get(&url, remaining)?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let batch: Vec<Release> = serde_json::from_slice(&bytes)?;
        if started.elapsed() >= BUDGET {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let count = batch.len();
        if count > PAGE_SIZE {
            return Err(io::ErrorKind::InvalidData.into());
        }
        releases.extend(batch);
        if count < PAGE_SIZE {
            return Ok(select(releases, installed));
        }
    }
    Err(io::Error::other(
        "GitHub release list exceeds the page limit",
    ))
}

/// Check up to five pages of public releases without downloading a binary.
///
/// # Errors
/// Returns an error on a network or metadata failure, timeout, or if the
/// final page is full and the release list may be incomplete.
pub fn manager_update() -> io::Result<Option<ManagerRelease>> {
    pages(env!("CARGO_PKG_VERSION"), |url, seconds| {
        Ok(fetch_body(url, seconds)?.into_reader())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release(tag: &str) -> Release {
        Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: format!(
                    "Java-Version-Manager-{}-windows-x64.zip",
                    tag.trim_start_matches('v')
                ),
                size: 1,
                state: "uploaded".into(),
            }],
        }
    }
    #[test]
    fn requires_stable_v2_windows_asset_and_safe_tag() {
        let mut wrong = release("v2.5.0");
        wrong.assets = vec![Asset {
            name: "Java-Version-Manager-2.5.0-linux-x64.zip".into(),
            size: 10,
            state: "uploaded".into(),
        }];
        let mut test = release("v2.7.0");
        test.prerelease = true;
        let mut draft = release("v2.8.0");
        draft.draft = true;
        let mut bad = vec![test, draft, wrong];
        bad.extend(
            [
                "v1.99.0",
                "v2.1.0-beta",
                "v3.0.0",
                "v2.1.0/../other",
                "v2.3",
                "v2.01.3",
                "v2.+9.0",
                "2.9.0?x",
            ]
            .map(release),
        );
        assert!(select(bad, "2.0.0-dev").is_none());
        assert!(select(vec![release("v2.0.0")], "2.0.0").is_none());
        assert!(select(vec![release("v2.0.0")], "2.0.0-dev").is_some());
        assert!(select(vec![release("v2.0.0")], "2.0.0-rc.1").is_some());
        assert!(select(vec![release("v2.0.0-rc.2")], "2.0.0-rc.1").is_none());
        let found = select(vec![release("v2.9.0"), release("v2.10.0")], "2.8.0");
        assert_eq!(
            found.map(|r| r.url()).as_deref(),
            Some("https://github.com/PixelmonPRO/Java-Version-Manager/releases/tag/v2.10.0")
        );
    }

    fn batch(tags: impl IntoIterator<Item = &'static str>) -> io::Result<Vec<u8>> {
        let records: Vec<_> = tags.into_iter().map(release).collect();
        Ok(serde_json::to_vec(&records)?)
    }

    #[test]
    fn follows_legacy_pages_and_compares_numeric_versions_across_pages() -> io::Result<()> {
        let mut calls = 0;
        let found = pages("2.0.0", |url, seconds| {
            calls += 1;
            assert_eq!(
                url,
                format!(
                    "https://api.github.com/repos/PixelmonPRO/Java-Version-Manager/releases?per_page=30&page={calls}"
                )
            );
            assert!((1..=25).contains(&seconds));
            match calls {
                1 => batch(["v1.9.0"; PAGE_SIZE]),
                2 => batch(["v2.10.0"; PAGE_SIZE]),
                3 => batch(["v2.9.0", "v3.1.0"]),
                _ => Err(io::Error::other("unexpected page")),
            }
            .map(io::Cursor::new)
        })?;
        assert_eq!(calls, 3);
        assert_eq!(found.as_ref().map(ManagerRelease::tag), Some("v2.10.0"));
        Ok(())
    }

    #[test]
    fn short_legacy_page_completes_without_an_update() -> io::Result<()> {
        let mut calls = 0;
        let found = pages("2.0.0", |_, _| {
            calls += 1;
            batch(["v1.9.0"]).map(io::Cursor::new)
        })?;
        assert_eq!(calls, 1);
        assert!(found.is_none());
        Ok(())
    }

    #[test]
    fn incomplete_release_lists_fail_even_with_a_candidate() -> io::Result<()> {
        for failure in [
            Err(io::Error::from(io::ErrorKind::TimedOut)),
            Ok(b"[".to_vec()),
            Ok(batch(["v1.0.0"; PAGE_SIZE + 1])?),
            Ok([b"[]".as_slice(), &vec![b' '; 4_000_000]].concat()),
        ] {
            let mut replies = [Ok(batch(["v2.5.0"; PAGE_SIZE])?), failure].into_iter();
            assert!(
                pages("2.0.0", |_, _| {
                    replies
                        .next()
                        .ok_or_else(|| io::Error::other("unexpected page"))?
                        .map(io::Cursor::new)
                })
                .is_err()
            );
            assert_eq!(replies.len(), 0);
        }
        let mut calls = 0;
        assert!(
            pages("2.0.0", |_, _| {
                calls += 1;
                batch(["v2.5.0"; PAGE_SIZE]).map(io::Cursor::new)
            })
            .is_err()
        );
        assert_eq!(calls, MAX_PAGES);
        Ok(())
    }
}
