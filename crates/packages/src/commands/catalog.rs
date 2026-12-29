use java_manager_core::i18n::text;
mod liberica;
use super::{Kind, Selection, Vendor};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Error, Read},
    time::Duration,
};

#[derive(Serialize)]
pub(super) struct Package {
    pub(super) version: String,
    vendor: Vendor,
    kind: Kind,
    fx: bool,
    pub(super) url: String,
    pub(super) sha256: String,
}

pub(super) fn fetch(url: &str, seconds: u64) -> io::Result<impl Read> {
    Ok(fetch_body(url, seconds)?.into_reader())
}

pub(super) fn fetch_body(url: &str, seconds: u64) -> io::Result<ureq::Body> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .user_agent("Java-Version-Manager/2")
        .timeout_connect(Some(Duration::from_secs(12)))
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build()
        .into();
    let response = agent.get(url).call().map_err(Error::other)?;
    Ok(response.into_body())
}

#[derive(Deserialize)]
struct Results<T> {
    result: Vec<T>,
}
#[derive(Deserialize)]
struct Build {
    filename: String,
    id: String,
    distribution: String,
    jdk_version: u16,
    java_version: String,
    javafx_bundled: bool,
    package_type: Kind,
    archive_type: String,
    operating_system: String,
    architecture: String,
    release_status: String,
}
#[derive(Deserialize)]
struct Details {
    direct_download_uri: String,
    checksum: Option<String>,
    checksum_type: Option<String>,
}
fn results<T: serde::de::DeserializeOwned>(url: &str) -> io::Result<Vec<T>> {
    let data: Results<T> = serde_json::from_reader(fetch(url, 35)?.take(2_000_000))?;
    Ok(data.result)
}

pub(super) fn valid_hash(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|c| c.is_ascii_hexdigit())
}

impl Selection {
    fn latest_build(&self) -> io::Result<Option<Build>> {
        let version = self.version;
        let vendor = match self.vendor {
            Vendor::Temurin => "temurin",
            Vendor::Zulu => "zulu",
            Vendor::Corretto => "corretto",
            Vendor::Liberica => "liberica",
            Vendor::Graalvm => "graalvm",
            Vendor::GraalvmCe => match version {
                8 => "graalvm_ce8",
                11 => "graalvm_ce11",
                17 => "graalvm_ce17",
                _ => "graalvm_community",
            },
            Vendor::Imported => return Err(Error::other(text::offline_copy())),
            Vendor::ProJava => {
                return Err(Error::other(text::pro_archive()));
            }
        };
        let kind = match self.kind {
            Kind::Jdk => "jdk",
            Kind::Jre => "jre",
        };
        let fx = self.fx;
        let url = format!(
            "https://api.foojay.io/disco/v3.0/packages?version={version}&distribution={vendor}&operating_system=windows&architecture=x64&archive_type=zip&package_type={kind}&latest=available&directly_downloadable=true&javafx_bundled={fx}&release_status=ga"
        );
        Ok(results::<Build>(&url)?.into_iter().find(|b| {
            b.distribution == vendor
                && b.jdk_version == version
                && b.javafx_bundled == fx
                && b.package_type == self.kind
                && b.archive_type == "zip"
                && b.operating_system == "windows"
                && windows_x64(&b.architecture)
                && b.release_status == "ga"
                && b.id.len() == 32
                && b.id.bytes().all(|c| c.is_ascii_hexdigit())
        }))
    }

    /// Latest compatible GA version for a read-only inventory check.
    /// Installation still requires the full source and checksum lookup.
    ///
    /// # Errors
    /// Returns catalog access and malformed response errors.
    pub fn latest_version(&self) -> io::Result<Option<String>> {
        Ok(self.latest_build()?.map(|build| build.java_version))
    }

    pub(super) fn lookup(&self) -> io::Result<Package> {
        let build = self
            .latest_build()?
            .ok_or_else(|| Error::other(text::build_missing()))?;
        let detail = results::<Details>(&format!(
            "https://api.foojay.io/disco/v3.0/ids/{}",
            build.id
        ))?
        .into_iter()
        .next()
        .ok_or_else(|| Error::other(text::no_metadata()))?;
        let sha256 = match detail.checksum {
            _ if self.vendor == Vendor::Liberica => liberica::checksum(
                &detail.direct_download_uri,
                &build.java_version,
                &build.filename,
            )?,
            Some(v) if valid_hash(&v) && detail.checksum_type.as_deref() == Some("sha256") => v,
            _ => provider_hash(self, &detail.direct_download_uri)?,
        };
        if !detail.direct_download_uri.starts_with("https://") {
            return Err(Error::other(text::https_required()));
        }
        Ok(Package {
            version: build.java_version,
            vendor: self.vendor,
            kind: self.kind,
            fx: self.fx,
            url: detail.direct_download_uri,
            sha256,
        })
    }
}

#[derive(Deserialize)]
struct AzulBuild {
    package_uuid: String,
    download_url: String,
}
#[derive(Deserialize)]
struct AzulDetails {
    download_url: String,
    sha256_hash: String,
}
fn provider_hash(selection: &Selection, uri: &str) -> io::Result<String> {
    let version = selection.version;
    let kind = match selection.kind {
        Kind::Jdk => "jdk",
        Kind::Jre => "jre",
    };
    let hash = match selection.vendor {
        Vendor::Zulu => {
            let url = format!(
                "https://api.azul.com/metadata/v1/zulu/packages?java_version={version}&os=windows&arch=x86_64&archive_type=zip&java_package_type={kind}&javafx_bundled={}&latest=true",
                selection.fx
            );
            let builds: Vec<AzulBuild> = serde_json::from_reader(fetch(&url, 35)?.take(2_000_000))?;
            let build = builds
                .into_iter()
                .find(|b| {
                    b.download_url == uri
                        && b.package_uuid
                            .bytes()
                            .all(|c| c.is_ascii_hexdigit() || c == b'-')
                })
                .ok_or_else(|| Error::other(text::verify_azul()))?;
            let url = format!(
                "https://api.azul.com/metadata/v1/zulu/packages/{}",
                build.package_uuid
            );
            let detail: AzulDetails = serde_json::from_reader(fetch(&url, 35)?.take(2_000_000))?;
            if detail.download_url != uri {
                return Err(Error::other(text::azul_changed()));
            }
            detail.sha256_hash
        }
        Vendor::Corretto | Vendor::Graalvm | Vendor::GraalvmCe => {
            let url = match selection.vendor {
                Vendor::Corretto => format!(
                    "https://corretto.aws/downloads/latest_sha256/amazon-corretto-{version}-x64-windows-{kind}.zip"
                ),
                _ => format!("{uri}.sha256"),
            };
            let mut body = String::new();
            fetch(&url, 35)?.take(1024).read_to_string(&mut body)?;
            body.split_whitespace()
                .next()
                .unwrap_or_default()
                .to_owned()
        }
        Vendor::Liberica | Vendor::Temurin | Vendor::ProJava | Vendor::Imported => String::new(),
    };
    if !valid_hash(&hash) {
        return Err(Error::other(text::missing_digest()));
    }
    Ok(hash)
}

pub(super) fn windows_x64(arch: &str) -> bool {
    matches!(arch, "x64" | "amd64" | "x86_64")
}

#[test]
fn recognizes_only_windows_x64_aliases() {
    for arch in ["x64", "amd64", "x86_64"] {
        assert!(windows_x64(arch));
    }
    for arch in ["x86", "aarch64", "arm64", "x32"] {
        assert!(!windows_x64(arch));
    }
}
