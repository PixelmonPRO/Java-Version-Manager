//! Java discovery, diagnostics and child process activation.
use crate::i18n::text;

#[cfg(windows)]
pub mod defaults;
mod environment;
pub mod i18n;
mod inventory;
pub mod legal;
mod selection;

pub use environment::{Environment, Finding};
pub use inventory::{Installation, Inventory, Kind, default_inventory, scan};
pub use selection::{discover, pin, resolve, resolve_with_folders, select};

use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

/// Configure a child process without changing its parent.
///
/// # Errors
/// Rejects missing runtimes and paths unsafe for a Windows PATH entry.
pub fn activate(command: &mut std::process::Command, home: &Path) -> std::io::Result<()> {
    use std::{env, io};
    let home = std::path::absolute(home)?;
    if !executable(&home, "java.exe").is_file()
        || home.to_string_lossy().contains([';', '\n', '\r'])
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            text::invalid_java(),
        ));
    }
    let bin = home.join("bin");
    let mut path = bin.into_os_string();
    if let Some(old) = env::var_os("PATH").filter(|s| !s.is_empty()) {
        path.push(if cfg!(windows) { ";" } else { ":" });
        path.push(old);
    }
    command
        .env("JAVA_HOME", &home)
        .env("JDK_HOME", &home)
        .env("PATH", path);
    Ok(())
}

fn executable(home: &Path, name: &str) -> PathBuf {
    home.join("bin").join(name)
}

const MAX_METADATA_BYTES: usize = 1024 * 1024;

fn read_metadata(path: &Path) -> io::Result<String> {
    let mut bytes = Vec::new();
    let limit = u64::try_from(MAX_METADATA_BYTES).map_err(io::Error::other)?;
    fs::File::open(path)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_METADATA_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            text::oversized(),
        ));
    }
    String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> std::io::Result<T> {
    let contents = read_metadata(path)?;
    serde_json::from_str(contents.trim_start_matches('\u{feff}')).map_err(std::io::Error::other)
}

// The PowerShell configuration accepts Windows-style %NAME% references.
fn expand_path(value: &str) -> PathBuf {
    let mut expanded = String::new();
    let mut rest = value;
    while let Some((prefix, tail)) = rest.split_once('%')
        && let Some((name, suffix)) = tail.split_once('%')
    {
        expanded.push_str(prefix);
        if let Ok(replacement) = std::env::var(name) {
            expanded.push_str(&replacement);
        } else {
            expanded.push('%');
            expanded.push_str(name);
            expanded.push('%');
        }
        rest = suffix;
    }
    expanded.push_str(rest);
    PathBuf::from(expanded)
}

fn same_file(left: &Path, right: &Path) -> bool {
    left == right
        || matches!(
            (left.canonicalize(), right.canonicalize()),
            (Ok(a), Ok(b)) if a == b
        )
}

#[derive(serde::Deserialize)]
struct PackageReceipt {
    id: String,
    sha256: String,
}

// Match the storage manager's receipt and parent lock, also for custom CLI roots.
fn package_root(home: &Path) -> io::Result<Option<PathBuf>> {
    let home = home.canonicalize()?;
    let marker = home.join(".java-manager-v2.json");
    let meta = match fs::symlink_metadata(&marker) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if !meta.is_file() || meta.len() > 4096 {
        return Ok(None);
    }
    let Ok(info) = serde_json::from_str::<PackageReceipt>(&crate::read_metadata(&marker)?) else {
        return Ok(None);
    };
    if home.file_name() != Some(info.id.as_ref())
        || info.sha256.len() != 64
        || !info.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Ok(None);
    }
    Ok(home.parent().map(Path::to_owned))
}

fn lock_package(root: &Path) -> io::Result<fs::File> {
    let path = root.join(".packages.lock");
    match fs::symlink_metadata(&path) {
        Ok(meta) => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt as _;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err(io::Error::other(text::lock_link()));
                }
            }
            if !meta.is_file() {
                return Err(io::Error::other(text::lock_file()));
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    let guard = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    guard
        .try_lock()
        .map_err(|e| io::Error::other(text::store_locked(e)))?;
    Ok(guard)
}
