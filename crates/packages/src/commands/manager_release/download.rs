use super::{
    super::{InstallProgress, InstallStage},
    ManagerRelease, fetch_body, provenance, replace, restart, version,
};
use java_manager_core::i18n::text;
use sha2::{Digest as _, Sha256};
use std::{
    env, fs,
    io::{self, Read},
    path::Path,
};

const LIMIT: u64 = 96 * 1024 * 1024;
const PROOF_LIMIT: u64 = 2_000_000;
const REPO: &str = "PixelmonPRO/Java-Version-Manager";

/// A verified package owned by the current window until restart is confirmed.
#[derive(Debug)]
pub struct ManagerUpdate {
    pub(super) stage: tempfile::TempDir,
    pub(super) tag: String,
    pub(super) hash: String,
}

fn filename(tag: &str) -> String {
    format!(
        "Java-Version-Manager-{}-windows-x64.zip",
        tag.trim_start_matches('v')
    )
}

fn bounded(input: impl Read, max: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    input.take(max.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

fn checksum(sidecar: &[u8], file: &str) -> io::Result<String> {
    let value = std::str::from_utf8(sidecar).map_err(io::Error::other)?;
    let hash = value
        .strip_suffix(&format!("  {file}\n"))
        .filter(|s| super::super::catalog::valid_hash(s))
        .ok_or(io::ErrorKind::InvalidData)?;
    Ok(hash.to_ascii_lowercase())
}

fn check_hash(bytes: &[u8], expected: &str) -> io::Result<()> {
    if format!("{:x}", Sha256::digest(bytes)) != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            text::hash_mismatch(),
        ));
    }
    Ok(())
}

fn validate(bytes: &[u8], tag: &str, expected: &str, proof: &[u8]) -> io::Result<()> {
    provenance::verify(
        bytes,
        expected,
        &filename(tag),
        &format!("refs/tags/{tag}"),
        proof,
    )
    .map_err(|_| io::Error::other(text::manager_unverified()))
}

fn attestation(hash: &str) -> io::Result<Vec<u8>> {
    let url = format!("https://api.github.com/repos/{REPO}/attestations/sha256:{hash}");
    bounded(fetch_body(&url, 30)?.into_reader(), PROOF_LIMIT)
}

impl ManagerRelease {
    /// True for a supported archive with a published checksum.
    #[must_use]
    pub const fn can_download(&self) -> bool {
        self.checksum && self.size > 0 && self.size <= LIMIT
    }

    /// Download a stable release without modifying the current installation.
    ///
    /// # Errors
    /// Rejects incomplete installs, network errors, bad checksums and untrusted builds.
    pub fn download(&self, progress: &InstallProgress) -> io::Result<ManagerUpdate> {
        if !self.can_download() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let exe = env::current_exe()?;
        let root = exe.parent().ok_or(io::ErrorKind::NotFound)?;
        if exe.file_name() != Some("java-manager.exe".as_ref()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                text::manager_layout(),
            ));
        }
        replace::layout(root)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, text::manager_layout()))?;
        let stage = tempfile::Builder::new()
            .prefix(restart::PREFIX)
            .rand_bytes(16)
            .tempdir_in(root)?;
        let file = filename(&self.tag);
        let url = format!(
            "https://github.com/{REPO}/releases/download/{}/{file}",
            self.tag
        );
        let sidecar = bounded(fetch_body(&format!("{url}.sha256"), 25)?.into_reader(), 512)?;
        let hash = checksum(&sidecar, &file)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, text::hash_mismatch()))?;
        let reader = progress.track(fetch_body(&url, 300)?.into_reader(), Some(self.size));
        let bytes = bounded(reader, self.size)?;
        progress.report(InstallStage::Verify);
        if bytes.len() as u64 != self.size {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                text::hash_mismatch(),
            ));
        }
        check_hash(&bytes, &hash)?;
        let proof = attestation(&hash)?;
        validate(&bytes, &self.tag, &hash, &proof)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, text::manager_unverified()))?;
        replace::inspect(&bytes)?;
        fs::write(stage.path().join("package.zip"), bytes)?;
        fs::write(stage.path().join("proof.json"), proof)?;
        fs::copy(exe, stage.path().join(restart::HELPER))?;
        Ok(ManagerUpdate {
            stage,
            tag: self.tag.clone(),
            hash,
        })
    }
}

pub(super) fn reopen(stage: &Path, tag: &str, hash: &str) -> io::Result<Vec<u8>> {
    let Some([2, minor, patch]) = tag.strip_prefix('v').and_then(version) else {
        return Err(io::ErrorKind::InvalidData.into());
    };
    let current = env!("CARGO_PKG_VERSION");
    let (base, preview) = current
        .split_once('-')
        .map_or((current, false), |(base, _)| (base, true));
    let installed = version(base).ok_or(io::ErrorKind::InvalidData)?;
    if [2, minor, patch] < installed || (!preview && [2, minor, patch] == installed) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let bytes = bounded(fs::File::open(stage.join("package.zip"))?, LIMIT)?;
    check_hash(&bytes, hash)?;
    let proof = bounded(fs::File::open(stage.join("proof.json"))?, PROOF_LIMIT)?;
    validate(&bytes, tag, hash, &proof)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Runs in release.yml with the ZIP attested for this tag"]
    fn verify_tagged_manager_archive() -> io::Result<()> {
        let dir = env::var_os("JVM_RELEASE_ASSETS").ok_or(io::ErrorKind::NotFound)?;
        let dir = Path::new(&dir);
        let tag = env::var("GITHUB_REF_NAME").map_err(io::Error::other)?;
        if !matches!(tag.strip_prefix('v').and_then(version), Some([2, ..])) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let tag = tag.as_str();
        let file = filename(tag);
        let sidecar = bounded(fs::File::open(dir.join(format!("{file}.sha256")))?, 512)?;
        let hash = checksum(&sidecar, &file)?;
        let bytes = bounded(fs::File::open(dir.join(&file))?, LIMIT)?;
        check_hash(&bytes, &hash)?;
        let proof = attestation(&hash)?;
        validate(&bytes, tag, &hash, &proof)?;
        replace::inspect(&bytes)?;
        let reference = format!("refs/tags/{tag}");
        assert!(
            provenance::verify(
                &bytes,
                &hash,
                &file,
                &format!("{reference}-invalid"),
                &proof
            )
            .is_err()
        );
        assert!(provenance::verify(&bytes, &hash, "other.zip", &reference, &proof).is_err());
        let mut edited = bytes;
        edited.push(0);
        assert!(provenance::verify(&edited, &hash, &file, &reference, &proof).is_err());
        Ok(())
    }

    #[test]
    fn only_checksums_bound_to_the_selected_name_are_accepted() -> io::Result<()> {
        let hash = "ab".repeat(32);
        let line = format!("{hash}  manager.zip\n");
        assert_eq!(checksum(line.as_bytes(), "manager.zip")?, hash);
        assert!(checksum(line.as_bytes(), "other.zip").is_err());
        assert!(checksum(line.repeat(2).as_bytes(), "manager.zip").is_err());
        assert!(check_hash(b"edited", &hash).is_err());
        let actual = format!("{:x}", Sha256::digest(b"edited"));
        assert!(validate(b"edited", "v2.0.1", &actual, br#"{"attestations":[]}"#).is_err());
        assert!(bounded(&b"123"[..], 2).is_err());
        Ok(())
    }
}
