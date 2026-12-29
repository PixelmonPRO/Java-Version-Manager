use super::super::RECEIPT_LIMIT;
use super::{Error, File, MARKER, Path, fs, io, present, purge::CheckedTree};
use java_manager_core::i18n::text;
const DEPTH: u8 = 64;
use crate::commands::archive::safe_component;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

pub(super) fn plain(path: &Path) -> io::Result<()> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(Error::other(text::absolute_required()));
    }
    for part in path.ancestors().filter(|p| p.is_absolute()) {
        present(part)?;
    }
    Ok(())
}

pub(super) fn disjoint(source: &Path, root: &Path) -> io::Result<()> {
    plain(source)?;
    plain(root)?;
    let home = source.canonicalize()?;
    for parent in root.ancestors() {
        if present(parent)? {
            if parent.canonicalize()?.starts_with(&home) {
                return Err(Error::other(text::recursive_copy()));
            }
            break;
        }
    }
    Ok(())
}

pub(super) fn digest(home: &Path, stage: Option<&Path>) -> io::Result<String> {
    scan(home, stage, None, false)
}

pub(super) fn scan(
    home: &Path,
    stage: Option<&Path>,
    files: Option<&mut CheckedTree>,
    payload_only: bool,
) -> io::Result<String> {
    let mut snapshot = Snapshot {
        files,
        payload_only,
        hash: Sha256::new(),
        bytes: 2_147_483_648,
        entries: 50_000,
    };
    snapshot.walk(home, stage, DEPTH)?;
    Ok(format!("{:x}", snapshot.hash.finalize()))
}

struct Snapshot<'a> {
    files: Option<&'a mut CheckedTree>,
    payload_only: bool,
    hash: Sha256,
    bytes: u64,
    entries: usize,
}

impl Snapshot<'_> {
    fn walk(&mut self, dir: &Path, stage: Option<&Path>, depth: u8) -> io::Result<()> {
        let next = depth
            .checked_sub(1)
            .ok_or_else(|| Error::other(text::max_depth()))?;
        if let Some(guards) = &mut self.files {
            guards.directory(dir)?;
        }
        let mut files = Vec::new();
        for item in fs::read_dir(dir)? {
            let item = item?;
            let receipt = depth == DEPTH && stage.is_none() && item.file_name() == MARKER;
            if receipt && self.payload_only {
                continue;
            }
            if !receipt {
                self.entries = self
                    .entries
                    .checked_sub(1)
                    .ok_or_else(|| Error::other(text::max_entries()))?;
            }
            files.push((item.path(), receipt));
        }
        files.sort();
        for (path, receipt) in files {
            present(&path)?;
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|n| safe_component(n))
                .ok_or_else(|| Error::other(text::invalid_file()))?;
            let to = stage.map(|s| s.join(name));
            let meta = path.symlink_metadata()?;
            if receipt && (!meta.is_file() || meta.len() > RECEIPT_LIMIT) {
                return Err(Error::other(text::invalid_receipt()));
            }
            self.hash.update(name.as_bytes());
            self.hash.update([0]);
            if meta.is_dir() {
                self.hash.update(b"D");
                if let Some(target) = &to {
                    fs::create_dir(target)?;
                }
                self.walk(&path, to.as_deref(), next)?;
            } else if meta.is_file() {
                if !receipt {
                    self.bytes = self
                        .bytes
                        .checked_sub(meta.len())
                        .ok_or_else(|| Error::other(text::max_size()))?;
                }
                self.file(&path, to.as_deref(), meta.len())?;
            } else {
                return Err(Error::other(text::regular_required()));
            }
        }
        self.hash.update([0]);
        Ok(())
    }

    fn file(&mut self, path: &Path, to: Option<&Path>, size: u64) -> io::Result<()> {
        self.hash.update(b"F");
        self.hash.update(size.to_le_bytes());
        let file = match &mut self.files {
            Some(guards) => guards.file(path, size)?,
            None => File::open(path)?,
        };
        let mut source = file.take(size.saturating_add(1));
        let mut target = to.map(File::create_new).transpose()?;
        let mut buf = [0; 16_384];
        loop {
            let n = source.read(&mut buf)?;
            if n == 0 {
                break;
            }
            let bytes = buf
                .get(..n)
                .ok_or_else(|| Error::other(text::read_failed()))?;
            self.hash.update(bytes);
            if let Some(file) = &mut target {
                file.write_all(bytes)?;
            }
        }
        if source.limit() != 1 {
            return Err(Error::other(text::size_changed()));
        }
        Ok(())
    }
}

#[cfg(windows)]
pub(super) fn available(home: &Path) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    for name in [
        "bin/java.exe",
        "bin/javaw.exe",
        "bin/javac.exe",
        "bin/server/jvm.dll",
        "jre/bin/server/jvm.dll",
    ] {
        let path = home.join(name);
        if present(&path)? {
            File::options()
                .read(true)
                .share_mode(0)
                .open(&path)
                .map_err(|e| Error::other(text::file_busy(path.display(), e)))?;
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub(super) fn available(_: &Path) -> io::Result<()> {
    Ok(())
}

#[test]
fn root_receipt_is_hashed_outside_the_payload_limits() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let home = dir.path();
    let marker = home.join(MARKER);
    fs::write(home.join("payload"), b"1234")?;
    let scan = |bytes, entries| -> io::Result<_> {
        let mut snapshot = Snapshot {
            files: None,
            payload_only: false,
            hash: Sha256::new(),
            bytes,
            entries,
        };
        snapshot.walk(home, None, DEPTH)?;
        Ok(snapshot.hash.finalize())
    };
    let before = scan(4, 1)?;
    fs::write(&marker, b"receipt")?;
    assert_ne!(scan(4, 1)?, before);
    assert!(scan(3, 1).is_err());
    assert!(scan(4, 0).is_err());
    fs::create_dir(home.join("nested"))?;
    fs::rename(&marker, home.join("nested").join(MARKER))?;
    assert!(scan(4, 3).is_err());
    assert!(scan(11, 2).is_err());
    scan(11, 3)?;
    Ok(())
}
