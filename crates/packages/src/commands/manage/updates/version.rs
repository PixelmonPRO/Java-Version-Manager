use java_manager_core::i18n::text;
use std::{
    io::{self, Error},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Version {
    numbers: [u32; 4],
    build: Option<u32>,
}

fn number(raw: &str) -> Option<u32> {
    raw.bytes()
        .all(|c| c.is_ascii_digit())
        .then(|| raw.parse().ok())?
}

impl Version {
    fn parse(raw: &str) -> Option<Self> {
        let (base, build) = match raw.split_once('+').or_else(|| raw.split_once("-b")) {
            Some((base, value)) => {
                let digits = if let Some((digits, suffix)) = value.split_once('-') {
                    if suffix.split(['-', '.']).any(|part| {
                        part.is_empty()
                            || part.eq_ignore_ascii_case("ea")
                            || !part.bytes().all(|c| c.is_ascii_alphanumeric())
                    }) {
                        return None;
                    }
                    digits
                } else {
                    value
                };
                (base, Some(number(digits)?))
            }
            None => (raw.strip_suffix("-LTS").unwrap_or(raw), None),
        };
        let numbers = if let Some(update) = base
            .strip_prefix("1.8.0_")
            .or_else(|| base.strip_prefix("8u"))
        {
            [8, 0, number(update)?, 0]
        } else {
            let mut parts = base.split('.');
            let mut fields = [0; 4];
            for field in &mut fields {
                let Some(value) = parts.next() else { break };
                *field = number(value)?;
            }
            if parts.next().is_some() {
                return None;
            }
            fields
        };
        Some(Self { numbers, build })
    }

    pub(super) fn read(raw: &str) -> io::Result<Self> {
        Self::parse(raw).ok_or_else(|| Error::other(text::compare_failed()))
    }

    pub(super) fn major(self) -> io::Result<u16> {
        let [major, ..] = self.numbers;
        u16::try_from(major)
            .ok()
            .filter(|v| *v >= 8)
            .ok_or_else(|| Error::other(text::java_min()))
    }

    pub(super) fn newer(self, installed: Self, major: u16) -> bool {
        let [feature, ..] = self.numbers;
        feature == u32::from(major)
            && (self.numbers > installed.numbers
                || (self.numbers == installed.numbers
                    && matches!((self.build,installed.build),(Some(a),Some(b)) if a>b)))
    }

    pub(super) fn matches_archive(self, actual: Self) -> bool {
        self.numbers == actual.numbers && (self.build.is_none() || self.build == actual.build)
    }
}

pub(in crate::commands::manage) fn runtime(home: &Path, java: &str) -> io::Result<String> {
    runtime_from(&crate::commands::archive::read_release(home)?, java)
}

pub(super) fn runtime_from(release: &str, java: &str) -> io::Result<String> {
    let plain = Version::read(java)?;
    let Some(runtime) = release.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "JAVA_RUNTIME_VERSION").then(|| value.trim().trim_matches('"'))
    }) else {
        return Ok(java.into());
    };
    if !plain.matches_archive(Version::read(runtime)?) {
        return Err(Error::other(text::runtime_mismatch()));
    }
    Ok(runtime.into())
}

#[test]
fn numeric_release_and_build_order() -> io::Result<()> {
    for (local, remote, major, newer) in [
        ("21.0.9+12-LTS", "21.0.10+1", 21, true),
        ("21.0.12+8-LTS", "21.0.13.1+2", 21, true),
        ("21.0.10+9", "21.0.10+10", 21, true),
        ("21.0.10", "21.0.10+10", 21, false),
        ("21.0.10+9", "21.0.10+9", 21, false),
        ("21.0.10+9", "21.0.10+8", 21, false),
        ("21.0.10+9", "21.0.9+90", 21, false),
        ("21", "22.0.1", 21, false),
        ("1.8.0_422-b05", "8.0.422+6", 8, true),
        ("8u422", "8.0.422", 8, false),
    ] {
        assert_eq!(
            Version::read(remote)?.newer(Version::read(local)?, major),
            newer,
            "{local} → {remote}"
        );
    }
    for invalid in ["21-ea", "21.0.9+bad", "21..0", "21.0.0.0.1"] {
        assert!(Version::read(invalid).is_err());
    }
    Ok(())
}

#[test]
fn vendor_runtime_keeps_display_text_and_compares_numeric_builds() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    for (plain, full, next, major) in [
        ("25.0.5.1", "25.0.5.1+1-projava", "25.0.5.1+2", 25),
        ("26.0.2.1", "26.0.2.1+1-projava", "26.0.2.1+2", 26),
        ("21.0.8", "21.0.8+12-LTS-jvmci-23.1-b72", "21.0.8+13", 21),
        ("25", "25+37-LTS-jvmci-b01", "25+38", 25),
        ("17.0.14", "17.0.14+1-b1367.22", "17.0.14+2", 17),
        ("1.8.0_422", "1.8.0_422-b05", "8.0.422+6", 8),
    ] {
        std::fs::write(
            temp.path().join("release"),
            format!("JAVA_VERSION=\"{plain}\"\nJAVA_RUNTIME_VERSION=\"{full}\""),
        )?;
        assert_eq!(runtime(temp.path(), plain)?, full);
        assert!(Version::read(next)?.newer(Version::read(full)?, major));
    }
    Ok(())
}

#[test]
fn malformed_or_conflicting_metadata_is_rejected() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let file = temp.path().join("release");
    std::fs::write(&file, "JAVA_VERSION=21.bad")?;
    assert!(runtime(temp.path(), "21.bad").is_err());
    for (plain, full) in [
        ("25.0.5", "25.0.5.1+1-projava"),
        ("25.0.5.1+2", "25.0.5.1+1-projava"),
        ("1.8.0_422", "1.8.0_421-b05"),
        ("25", "25-ea+37"),
        ("25", "25+37-EA"),
        ("25", "25+37-"),
        ("25", "25+37-jvmci..42"),
        ("25", "25+37-vendor+12"),
        ("25", "25+37-vendor name"),
    ] {
        std::fs::write(
            &file,
            format!("JAVA_VERSION={plain}\nJAVA_RUNTIME_VERSION={full}"),
        )?;
        assert!(runtime(temp.path(), plain).is_err(), "{plain} vs {full}");
    }
    Ok(())
}
