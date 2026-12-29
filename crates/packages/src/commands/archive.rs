use java_manager_core::i18n::text;
mod windows;
use super::{Deployment, InstallProgress, InstallStage, Kind, Selection, catalog, manage::present};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, BufRead as _, Error, Read, Seek},
    path::{Path, PathBuf},
};
use zip::ZipArchive;

pub(super) fn safe_component(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !name.is_empty()
        && !name.ends_with(['.', ' '])
        && !name.contains([char::from(92), ':', '*', '?', '"', '<', '>', '|', '/'])
        && !name.chars().any(char::is_control)
        && !matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p).is_some_and(|s| {
                matches!(
                    s,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
}

fn extract(file: File, stage: &Path) -> io::Result<PathBuf> {
    let mut zip = ZipArchive::new(file)?;
    if zip.len() > 50_000 {
        return Err(Error::other(text::zip_entries()));
    }
    let mut remaining = 2_147_483_648_u64;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        let raw = entry.name()?;
        let name = raw.trim_end_matches('/');
        if entry.enclosed_name().is_none()
            || entry.is_symlink()
            || entry.encrypted()
            || !name.split('/').all(safe_component)
            || name.len() > 1024
        {
            return Err(Error::other(text::zip_path()));
        }
        let target = stage.join(name);
        if entry.is_dir() {
            fs::create_dir_all(target)?;
            continue;
        }
        let size = entry.size();
        remaining = remaining
            .checked_sub(size)
            .ok_or_else(|| Error::other(text::zip_expanded()))?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = File::create_new(target)?;
        if io::copy(&mut entry.by_ref().take(size.saturating_add(1)), &mut out)? != size {
            return Err(Error::other(text::zip_size()));
        }
    }
    let mut entries = fs::read_dir(stage)?;
    if let Some(child) = entries.next().transpose()?
        && child.file_type()?.is_dir()
        && entries.next().is_none()
    {
        return Ok(child.path());
    }
    Ok(stage.to_owned())
}

fn copy_archive(
    (input, total): (impl Read, Option<u64>),
    snapshot: &mut impl io::Write,
    progress: Option<&InstallProgress>,
) -> io::Result<()> {
    const LIMIT: u64 = 1_073_741_824;
    let mut input = input.take(LIMIT + 1);
    let size = match progress {
        Some(progress) => io::copy(&mut progress.track(input, total), snapshot)?,
        None => io::copy(&mut input, snapshot)?,
    };
    if size > LIMIT {
        return Err(Error::other(text::zip_limit()));
    }
    Ok(())
}

pub(super) fn sha256(input: impl Read) -> io::Result<String> {
    let mut reader = io::BufReader::new(input);
    let mut digest = Sha256::new();
    loop {
        let bytes = match reader.fill_buf() {
            Ok([]) => break,
            Ok(chunk) => chunk,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let len = bytes.len();
        digest.update(bytes);
        reader.consume(len);
    }
    Ok(hex::encode(digest.finalize()))
}

impl Deployment {
    pub(super) fn source(&self) -> io::Result<(String, String)> {
        if let Some(source) = &self.approved {
            return Ok(source.clone());
        }
        if let Some(path) = &self.archive {
            let hash = self
                .sha256
                .as_ref()
                .filter(|v| catalog::valid_hash(v))
                .ok_or_else(|| Error::other(text::hash_format()))?;
            if !path.is_file() {
                return Err(Error::other(text::archive_missing()));
            }
            return Ok((path.display().to_string(), hash.to_ascii_lowercase()));
        }
        let package = self.selection.lookup()?;
        Ok((package.url, package.sha256.to_ascii_lowercase()))
    }

    pub(super) fn unpack(
        &self,
        stage: &Path,
        source: &(String, String),
    ) -> io::Result<(PathBuf, String)> {
        let (location, hash) = source;
        let input: (Box<dyn Read>, Option<u64>) = if let Some(path) = &self.archive {
            let file = File::open(path)?;
            let size = file.metadata()?.len();
            (Box::new(file), Some(size))
        } else {
            let body = catalog::fetch_body(location, 900)?;
            let size = body.content_length();
            (Box::new(body.into_reader()), size)
        };
        let mut snapshot = tempfile::tempfile_in(stage)?;
        copy_archive(input, &mut snapshot, self.progress.as_ref())?;
        snapshot.rewind()?;
        if let Some(progress) = &self.progress {
            progress.report(InstallStage::Verify);
        }
        if sha256(&mut snapshot)? != *hash {
            return Err(Error::other(text::hash_mismatch()));
        }
        snapshot.rewind()?;
        if let Some(progress) = &self.progress {
            progress.report(InstallStage::Extract);
        }
        let payload = stage.join("payload");
        fs::create_dir(&payload)?;
        let home = extract(snapshot, &payload)?;
        if let Some(progress) = &self.progress {
            progress.report(InstallStage::Install);
        }
        let version = self.selection.validate_home(&home)?;
        let meta = serde_json::json!({"providerName":self.selection.vendor,"fullVersion":version,"hasFx":self.selection.fx});
        if !home.join(".jvm_meta.json").exists() {
            serde_json::to_writer(File::create_new(home.join(".jvm_meta.json"))?, &meta)?;
        }
        Ok((home, version))
    }
}

pub(super) fn read_release(home: &Path) -> io::Result<String> {
    read_metadata(home, "release")
}

pub(super) fn read_metadata(home: &Path, name: &str) -> io::Result<String> {
    const LIMIT: u64 = 1_048_576;
    let mut release = String::new();
    File::open(home.join(name))?
        .take(LIMIT + 1)
        .read_to_string(&mut release)?;
    if u64::try_from(release.len()).map_err(Error::other)? > LIMIT {
        return Err(Error::other(text::file_large(name)));
    }
    if release.starts_with('\u{feff}') {
        release.remove(0);
    }
    Ok(release)
}

impl Selection {
    pub(super) fn validate_home(&self, home: &Path) -> io::Result<String> {
        let (version, major, kind) = inspect_home(home)?;
        if major != self.version || kind != self.kind {
            return Err(Error::other(text::package_mismatch()));
        }
        Ok(version)
    }
}

pub(super) fn release_version(release: &str) -> Option<&str> {
    release.lines().find_map(|line| {
        let (field, raw) = line.split_once('=')?;
        (field.trim() == "JAVA_VERSION").then(|| raw.trim().trim_matches('"'))
    })
}

fn inspect_home(home: &Path) -> io::Result<(String, u16, Kind)> {
    present(&home.join("release"))?;
    let release = read_release(home)?;
    let version = release_version(&release).ok_or_else(|| Error::other(text::release_missing()))?;
    let major = version
        .strip_prefix("1.")
        .unwrap_or(version)
        .split(['.', '-', '+', '_'])
        .next()
        .and_then(|v| v.parse::<u16>().ok());
    let major = major
        .filter(|v| *v >= 8)
        .ok_or_else(|| Error::other(text::java_min()))?;
    Ok((version.to_owned(), major, launchers(home, &release)?))
}

pub(super) fn launchers(home: &Path, release: &str) -> io::Result<Kind> {
    for entry in ["bin", "bin/java.exe", "bin/javac.exe"] {
        present(&home.join(entry))?;
    }
    let kind = if home.join("bin/javac.exe").is_file() {
        Kind::Jdk
    } else {
        Kind::Jre
    };
    windows::validate(home, release, kind)?;
    Ok(kind)
}

#[test]
fn archive_checksum_matches_empty_and_multi_buffer_inputs() -> io::Result<()> {
    assert_eq!(
        sha256(io::repeat(0).take(17_000))?,
        "64fb50a317c36ef5b5944ad609a3e22beb70c907e4377bb7b8fff8c59932d5a8"
    );
    assert_eq!(
        sha256(io::empty())?,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    Ok(())
}

#[test]
fn download_accepts_one_gib_and_stops_at_the_first_excess_byte() -> io::Result<()> {
    const GIB: u64 = 1 << 30;
    let exact = InstallProgress::default();
    copy_archive(
        (io::repeat(0).take(GIB), Some(GIB)),
        &mut io::sink(),
        Some(&exact),
    )?;
    let oversized = InstallProgress::default();
    let mut input = io::repeat(0).take(GIB + 20);
    assert!(copy_archive((&mut input, Some(5)), &mut io::sink(), Some(&oversized)).is_err());
    assert_eq!(input.limit(), 19);
    assert_eq!(
        oversized.stage(),
        InstallStage::Download {
            received: GIB + 1,
            total: None
        }
    );
    assert_eq!(
        exact.stage(),
        InstallStage::Download {
            received: GIB,
            total: Some(GIB)
        }
    );
    Ok(())
}
