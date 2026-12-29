use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{executable, read_json, read_metadata};

/// Package capabilities determined by the executables that are present.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Runtime with a Java compiler.
    Jdk,
    /// Runtime without a Java compiler.
    Jre,
}

/// An installation identified by its home directory, independent of folder naming.
#[derive(Debug, Serialize)]
#[non_exhaustive]
pub struct Installation {
    /// Directory containing bin/java.exe.
    pub home: PathBuf,
    /// Availability of the compiler.
    pub kind: Kind,
    /// Original Java version string, including the legacy 1.8 notation.
    pub version: Option<String>,
    /// Implementor from the Java release file.
    pub vendor: Option<String>,
    /// Architecture reported by the distribution.
    pub arch: Option<String>,
    /// Provider recorded by the PowerShell installer, if available.
    pub provider: Option<String>,
    /// `JavaFX` flag when explicitly available in legacy metadata.
    pub has_fx: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Legacy {
    provider_name: Option<String>,
    full_version: Option<String>,
    has_fx: Option<bool>,
}

fn optional<T: Default>(path: &Path, result: io::Result<T>, warnings: &mut Vec<String>) -> T {
    match result {
        Ok(data) => data,
        Err(e) => {
            if e.kind() != io::ErrorKind::NotFound {
                warnings.push(format!("{}: {e}", path.display()));
            }
            T::default()
        }
    }
}

pub(super) fn inspect(home: &Path, warnings: &mut Vec<String>) -> Installation {
    let release = home.join("release");
    let text = optional(&release, read_metadata(&release), warnings);
    let value = |key: &str| {
        text.trim_start_matches('\u{feff}')
            .lines()
            .find_map(|line| {
                let (field, raw) = line.split_once('=')?;
                let raw = raw.trim().trim_matches('"');
                (field.trim() == key && !raw.is_empty()).then(|| raw.to_owned())
            })
    };
    let meta = home.join(".jvm_meta.json");
    let legacy: Legacy = optional(&meta, read_json(&meta), warnings);
    Installation {
        home: home.to_owned(),
        kind: if executable(home, "javac.exe").is_file() {
            Kind::Jdk
        } else {
            Kind::Jre
        },
        version: value("JAVA_VERSION").or(legacy.full_version),
        vendor: value("IMPLEMENTOR"),
        arch: value("OS_ARCH"),
        provider: legacy.provider_name,
        has_fx: legacy.has_fx,
    }
}

#[test]
fn oversized_metadata_warns_without_losing_the_installation() -> io::Result<()> {
    use std::fs;
    let fixture = tempfile::tempdir()?;
    let home = fixture.path();
    fs::create_dir(home.join("bin"))?;
    fs::write(home.join("bin/java.exe"), [])?;
    let mut release = b"JAVA_VERSION=21".to_vec();
    let mut meta = br#"{"providerName":"Example"}"#.to_vec();
    for bytes in [&mut release, &mut meta] {
        bytes.resize(1024 * 1024, b' ');
    }
    let roots = [home.to_owned()];
    fs::write(home.join("release"), &release)?;
    fs::write(home.join(".jvm_meta.json"), &meta)?;
    let accepted = crate::scan(&roots, None)?;
    let [item] = accepted.installations.as_slice() else {
        return Err(io::Error::other("Expected one Java home"));
    };
    assert_eq!(accepted.warnings.len(), 0);
    assert_eq!(item.version.as_deref(), Some("21"));
    assert_eq!(item.provider.as_deref(), Some("Example"));

    release.push(b' ');
    meta.push(b' ');
    fs::write(home.join("release"), release)?;
    fs::write(home.join(".jvm_meta.json"), meta)?;
    let oversized = crate::scan(&roots, None)?;
    let [item] = oversized.installations.as_slice() else {
        return Err(io::Error::other("Expected one Java home"));
    };
    assert_eq!(item.version, None);
    assert_eq!(item.provider, None);
    assert_eq!(oversized.warnings.len(), 2);
    for name in ["release", ".jvm_meta.json"] {
        assert!(
            oversized
                .warnings
                .iter()
                .any(|w| w.contains(name) && w.contains("1 МиБ"))
        );
    }
    Ok(())
}
