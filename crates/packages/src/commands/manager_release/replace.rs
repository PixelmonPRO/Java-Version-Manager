use super::super::manage::present;
use java_manager_core::i18n::text;
use std::{
    fs::{self, File},
    io::{self, Cursor, Read},
    path::Path,
};
use zip::ZipArchive;

#[derive(Debug)]
pub(super) struct IncompleteRestore {
    pub(super) backup: std::path::PathBuf,
    cause: io::Error,
    restore: io::Error,
}

impl std::fmt::Display for IncompleteRestore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&text::backup_location(
            &self.cause,
            self.backup.display(),
            &self.restore,
        ))
    }
}
impl std::error::Error for IncompleteRestore {}

pub(super) const FILES: &[&str] = &[
    "set-java.exe",
    "jav.cmd",
    "javas.cmd",
    "CHANGELOG.md",
    "START-EN.txt",
    "START-RU.txt",
    "LICENSE",
    "NOTICE",
    "JAVA-DISTRIBUTIONS.txt",
    "ADDITIONAL-TERMS.txt",
    "THIRD-PARTY-NOTICES.txt",
    "docs/ACTIVATION.md",
    "docs/PACKAGES.md",
    "docs/SETTINGS.md",
    "docs/UPDATES.md",
    "docs/IDE.md",
    "docs/RUST-MIGRATION.md",
    "java-manager.exe",
];

pub(super) fn layout(root: &Path) -> io::Result<()> {
    if !present(root)? || !present(&root.join("docs"))? {
        return Err(io::Error::other(text::manager_layout()));
    }
    for name in FILES {
        let path = root.join(name);
        if !present(&path)? || !path.is_file() {
            return Err(io::Error::other(text::manager_layout()));
        }
    }
    Ok(())
}

fn checked_archive(bytes: &[u8]) -> io::Result<ZipArchive<Cursor<&[u8]>>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() != FILES.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut remaining = 256_u64 * 1024 * 1024;
    for name in FILES {
        let entry = archive.by_name(name)?;
        if entry.name()? != *name || entry.is_symlink() || entry.encrypted() || entry.size() == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        remaining = remaining
            .checked_sub(entry.size())
            .ok_or(io::ErrorKind::InvalidData)?;
    }
    Ok(archive)
}

pub(super) fn inspect(bytes: &[u8]) -> io::Result<()> {
    checked_archive(bytes).map(drop)
}

fn extract(bytes: &[u8], dir: &Path) -> io::Result<()> {
    let mut archive = checked_archive(bytes)?;
    fs::create_dir(dir.join("docs"))?;
    for name in FILES {
        let entry = archive.by_name(name)?;
        let size = entry.size();
        let mut output = File::create_new(dir.join(name))?;
        if io::copy(&mut entry.take(size.saturating_add(1)), &mut output)? != size {
            return Err(io::ErrorKind::InvalidData.into());
        }
        output.sync_all()?;
    }
    Ok(())
}

pub(super) fn install(
    root: &Path,
    bytes: &[u8],
    start: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    layout(root)?;
    let new = tempfile::tempdir_in(root)?;
    extract(bytes, new.path())?;
    let old = tempfile::Builder::new()
        .prefix(".jvm-backup-")
        .tempdir_in(root)?;
    fs::create_dir(old.path().join("docs"))?;
    for name in FILES {
        fs::copy(root.join(name), old.path().join(name))?;
    }
    let mut replaced = Vec::new();
    let result = FILES
        .iter()
        .try_for_each(|&name| {
            fs::rename(new.path().join(name), root.join(name))?;
            replaced.push(name);
            Ok(())
        })
        .and_then(|()| start());
    if let Err(error) = result {
        let mut failed = None;
        for name in replaced.into_iter().rev() {
            if let Err(e) = fs::rename(old.path().join(name), root.join(name)) {
                failed = Some(e);
            }
        }
        if let Some(restore) = failed {
            return Err(io::Error::other(IncompleteRestore {
                backup: old.keep(),
                cause: error,
                restore,
            }));
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(windows)]
pub(super) fn registration(
    root: &Path,
    version: &str,
) -> io::Result<Option<winreg::transaction::Transaction>> {
    registration_at(
        root,
        version,
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PixelmonPRO.JavaVersionManager.2_is1",
    )
}

#[cfg(windows)]
pub(super) fn registration_at(
    root: &Path,
    version: &str,
    path: &str,
) -> io::Result<Option<winreg::transaction::Transaction>> {
    use winreg::{
        HKCU,
        enums::{KEY_READ, KEY_SET_VALUE},
        transaction::Transaction,
    };
    let original = match HKCU.open_subkey(path) {
        Ok(key) => key,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let location: String = original.get_value("InstallLocation")?;
    if Path::new(&location).canonicalize().ok().as_deref() != Some(root.canonicalize()?.as_path()) {
        return Ok(None);
    }
    let tx = Transaction::new()?;
    let key = HKCU.open_subkey_transacted_with_flags(path, &tx, KEY_READ | KEY_SET_VALUE)?;
    let previous: String = key.get_value("DisplayVersion")?;
    if previous != env!("CARGO_PKG_VERSION")
        || key.get_value::<String, _>("InstallLocation")? != location
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let title: String = key.get_value("DisplayName")?;
    if let Some(prefix) = title.strip_suffix(&previous) {
        key.set_value("DisplayName", &format!("{prefix}{version}"))?;
    }
    key.set_value("DisplayVersion", &version)?;
    Ok(Some(tx))
}
