use super::{Version, version::runtime_from};
use crate::commands::{Kind, Selection, Vendor, archive, catalog};
use java_manager_core::{Installation, i18n::text};
use std::{io, path::PathBuf};

/// Whether an external installation can be compared with a catalog release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExternalStatus {
    /// A compatible catalog query.
    Supported(Selection),
    /// Missing or ambiguous release metadata.
    Unknown,
    /// The distribution has no supported online source.
    Unsupported,
    /// The target platform differs from Windows x64.
    Platform,
}

/// Read-only inventory snapshot. Has no deployment or rollback operations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalJava {
    /// Original location, used only for display and local identity.
    pub home: PathBuf,
    /// Distribution and package type.
    pub label: String,
    /// Runtime version, including a build number when available.
    pub version: String,
    /// Local eligibility for online comparison.
    pub status: ExternalStatus,
}

fn field<'a>(release: &'a str, name: &str) -> Option<&'a str> {
    release.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        let value = value.trim().trim_matches('"');
        (key.trim() == name && !value.is_empty()).then_some(value)
    })
}

fn distribution(item: &Installation, release: &str) -> Result<Vendor, ExternalStatus> {
    let folder = item
        .home
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let name = item
        .vendor
        .as_deref()
        .or(item.provider.as_deref())
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let brand = field(release, "IMPLEMENTOR_VERSION")
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name == "pro-java"
        || (name.is_empty() && (folder.starts_with("pro-jdk-") || folder.starts_with("pro-jre-")))
    {
        return Ok(Vendor::ProJava);
    }
    if field(release, "GRAALVM_VERSION").is_some() {
        if folder.starts_with("graalvm-ce-")
            || folder.starts_with("graalvm-community-")
            || matches!(
                name.as_str(),
                "graalvm ce" | "graalvm-ce" | "graalvm community"
            )
            || brand.contains("graalvm community")
            || brand.contains("graalvm ce")
            || field(release, "GRAALVM_EDITION").is_some_and(|v| v.eq_ignore_ascii_case("ce"))
        {
            return Ok(Vendor::GraalvmCe);
        }
        if name == "oracle corporation"
            || name.starts_with("oracle graalvm")
            || folder.starts_with("graalvm-ee-")
            || field(release, "BUILD_TYPE") == Some("commercial")
        {
            return Ok(Vendor::Graalvm);
        }
        return Err(ExternalStatus::Unknown);
    }
    match name.as_str() {
        "azul systems, inc." | "azul systems, inc" | "azul systems" | "azul zulu" | "zulu"
            if !brand.starts_with("zing") =>
        {
            Ok(Vendor::Zulu)
        }
        "eclipse adoptium" | "eclipse temurin" | "temurin" | "adoptium" => Ok(Vendor::Temurin),
        "amazon.com inc." | "amazon.com, inc." | "amazon.com inc" | "amazon corretto"
        | "corretto" | "amazon" => Ok(Vendor::Corretto),
        "bellsoft" | "bellsoft liberica" | "liberica" => Ok(Vendor::Liberica),
        "graalvm ce" | "graalvm-ce" | "graalvm community" => Ok(Vendor::GraalvmCe),
        "oracle graalvm" | "graalvm" => Ok(Vendor::Graalvm),
        "" => Err(ExternalStatus::Unknown),
        _ => Err(ExternalStatus::Unsupported),
    }
}

fn javafx(item: &Installation, release: &str) -> bool {
    item.has_fx == Some(true)
        || field(release, "MODULES")
            .is_some_and(|m| m.split_whitespace().any(|v| v.starts_with("javafx.")))
        || [
            "lib/ext/jfxrt.jar",
            "jre/lib/ext/jfxrt.jar",
            "jmods/javafx.base.jmod",
            "lib/javafx.base.jar",
        ]
        .iter()
        .any(|file| item.home.join(file).is_file())
}

impl ExternalJava {
    /// Read metadata and inspect `JavaFX` files without running Java.
    ///
    /// # Errors
    /// Propagates unreadable release files or metadata changes during discovery.
    pub fn inspect(item: &Installation) -> io::Result<Self> {
        let release = match archive::read_release(&item.home) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            result => result?,
        };
        if field(&release, "IMPLEMENTOR") != item.vendor.as_deref()
            || field(&release, "OS_ARCH") != item.arch.as_deref()
            || field(&release, "JAVA_VERSION").is_some_and(|v| Some(v) != item.version.as_deref())
        {
            return Err(io::Error::other(text::install_changed()));
        }
        let kind = match item.kind {
            java_manager_core::Kind::Jdk => Kind::Jdk,
            java_manager_core::Kind::Jre => Kind::Jre,
        };
        let fx = javafx(item, &release);
        let vendor = distribution(item, &release);
        let mut version = item.version.clone().unwrap_or_default();
        let runtime = runtime_from(&release, &version);
        if let Ok(full) = &runtime {
            version.clone_from(full);
        }
        let major = runtime.and_then(|v| Version::read(&v)?.major()).ok();
        let selection = vendor.map(|vendor| Selection {
            vendor,
            kind,
            fx,
            version: major.unwrap_or_default(),
        });
        let label = selection.as_ref().map_or_else(
            |_| {
                let name = item
                    .vendor
                    .as_deref()
                    .or(item.provider.as_deref())
                    .unwrap_or_else(|| text::unknown_vendor());
                let suffix = if fx { " + JavaFX" } else { "" };
                let kind = match kind {
                    Kind::Jdk => "JDK",
                    Kind::Jre => "JRE",
                };
                format!("{name} · {kind}{suffix}")
            },
            Selection::label,
        );
        let status = match selection {
            Err(reason) => reason,
            Ok(s) if s.vendor == Vendor::ProJava => ExternalStatus::Unsupported,
            Ok(_) if major.is_none() || item.arch.is_none() => ExternalStatus::Unknown,
            Ok(_)
                if !item
                    .arch
                    .as_ref()
                    .is_some_and(|v| catalog::windows_x64(&v.to_ascii_lowercase()))
                    || field(&release, "OS_NAME").is_some_and(|os| {
                        !os.split_whitespace()
                            .next()
                            .is_some_and(|v| v.eq_ignore_ascii_case("windows"))
                    }) =>
            {
                ExternalStatus::Platform
            }
            Ok(s) => ExternalStatus::Supported(s),
        };
        Ok(Self {
            home: item.home.clone(),
            label,
            version,
            status,
        })
    }

    /// Compare a catalog version for this installation with its installed runtime.
    ///
    /// # Errors
    /// Rejects malformed or unrelated catalog versions.
    pub fn newer(&self, latest: &str) -> io::Result<bool> {
        let ExternalStatus::Supported(selection) = &self.status else {
            return Err(io::Error::other(text::build_missing()));
        };
        let remote = Version::read(latest)?;
        if remote.major()? != selection.version {
            return Err(io::Error::other(text::package_mismatch()));
        }
        Ok(remote.newer(Version::read(&self.version)?, selection.version))
    }

    /// Matching catalog controls for a separate installation.
    #[must_use]
    pub const fn choice(&self) -> Option<(&'static str, u16, &'static str, bool)> {
        let ExternalStatus::Supported(s) = &self.status else {
            return None;
        };
        let vendor = match s.vendor {
            Vendor::Temurin => "temurin",
            Vendor::Zulu => "zulu",
            Vendor::Corretto => "corretto",
            Vendor::Liberica => "liberica",
            Vendor::Graalvm => "graalvm",
            Vendor::GraalvmCe => "graalvm-ce",
            Vendor::Imported | Vendor::ProJava => return None,
        };
        let kind = match s.kind {
            Kind::Jdk => "jdk",
            Kind::Jre => "jre",
        };
        Some((vendor, s.version, kind, s.fx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    fn inspect(home: &Path, release: &str) -> io::Result<ExternalJava> {
        fs::create_dir_all(home.join("bin"))?;
        fs::write(home.join("bin/java.exe"), b"not executable")?;
        fs::write(home.join("release"), release)?;
        let inventory = java_manager_core::scan(&[home.to_owned()], None)?;
        let item = inventory
            .installations
            .first()
            .ok_or_else(|| io::Error::other("fixture"))?;
        ExternalJava::inspect(item)
    }

    #[test]
    fn external_vendors_use_runtime_build_and_keep_release_line() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let home = temp.path();
        fs::create_dir(home.join("bin"))?;
        fs::write(home.join("bin/javac.exe"), [])?;
        for (implementor, other, vendor) in [
            ("Eclipse Adoptium", "", "temurin"),
            ("Amazon.com Inc.", "", "corretto"),
            ("Azul Systems, Inc.", "", "zulu"),
            ("BellSoft", "", "liberica"),
            ("Oracle Corporation", "GRAALVM_VERSION=23.1.8", "graalvm"),
            ("GraalVM Community", "GRAALVM_VERSION=23.1.8", "graalvm-ce"),
        ] {
            let java = inspect(
                home,
                &format!(
                    "IMPLEMENTOR=\"{implementor}\"\nJAVA_VERSION=21.0.8\nJAVA_RUNTIME_VERSION=21.0.8+12-LTS\nOS_ARCH=x86_64\nOS_NAME=Windows\n{other}"
                ),
            )?;
            assert_eq!(java.choice(), Some((vendor, 21, "jdk", false)));
            assert!(java.newer("21.0.8+13")?);
            assert!(!java.newer("21.0.8+12")?);
            assert!(!java.newer("21.0.7+90")?);
            assert!(java.newer("25.0.1").is_err());
        }
        Ok(())
    }

    #[test]
    fn legacy_fx_and_community_override_inaccurate_metadata() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let home = temp.path();
        fs::create_dir_all(home.join("lib/ext"))?;
        fs::write(home.join("lib/ext/jfxrt.jar"), [])?;
        let java = inspect(
            home,
            "JAVA_VERSION=1.8.0_482\nIMPLEMENTOR=Azul Systems, Inc.\nOS_ARCH=amd64",
        )?;
        assert_eq!(java.choice(), Some(("zulu", 8, "jre", true)));
        assert!(java.newer("8.0.492+2")?);
        let ce = home.join("graalvm-ce-java8-21.3.1");
        fs::create_dir(&ce)?;
        fs::write(
            ce.join(".jvm_meta.json"),
            r#"{"providerName":"Oracle GraalVM (for JDK 17+)","fullVersion":"8","hasFx":false}"#,
        )?;
        let java = inspect(
            &ce,
            "JAVA_VERSION=1.8.0_302\nGRAALVM_VERSION=21.3.1\nOS_ARCH=amd64",
        )?;
        assert_eq!(java.choice(), Some(("graalvm-ce", 8, "jre", false)));
        let java = inspect(
            &ce,
            "JAVA_VERSION=21.0.8\nIMPLEMENTOR=BellSoft\nOS_ARCH=x64\nMODULES=\"java.base javafx.controls\"",
        )?;
        assert_eq!(java.choice(), Some(("liberica", 21, "jre", true)));
        Ok(())
    }

    #[test]
    fn incompatible_or_ambiguous_installations_have_no_online_choice() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        for (fields, reason) in [
            ("IMPLEMENTOR=JetBrains s.r.o.", ExternalStatus::Unsupported),
            (
                "IMPLEMENTOR=Oracle Corporation",
                ExternalStatus::Unsupported,
            ),
            ("IMPLEMENTOR=PRO-Java", ExternalStatus::Unsupported),
            (
                "IMPLEMENTOR=Eclipse Adoptium\nOS_ARCH=arm64",
                ExternalStatus::Platform,
            ),
            (
                "IMPLEMENTOR=BellSoft\nOS_ARCH=x64\nOS_NAME=Linux",
                ExternalStatus::Platform,
            ),
            ("IMPLEMENTOR=BellSoft", ExternalStatus::Unknown),
            (
                "IMPLEMENTOR=BellSoft\nOS_ARCH=x64\nJAVA_RUNTIME_VERSION=25.0.1",
                ExternalStatus::Unknown,
            ),
            ("OS_ARCH=amd64", ExternalStatus::Unknown),
        ] {
            let java = inspect(temp.path(), &format!("JAVA_VERSION=21\n{fields}"))?;
            assert_eq!(java.status, reason);
            assert_eq!(java.choice(), None);
        }
        Ok(())
    }
}
