//! A purge only consumes a verified restore plan. Never recursively delete an
//! enumerated directory: an unlisted child must survive even a late insertion.
use super::super::Paths;
use super::{
    Error, File, MARKER, Path, PathBuf, StorageAction, StoragePlan, ensure_unused, fs, io, present,
    tree, updates,
};
use java_manager_core::i18n::text;

pub(in crate::commands::manage) fn payload_digest(home: &Path) -> io::Result<String> {
    tree::scan(home, None, None, true)
}

#[derive(Debug)]
pub(super) struct Summary {
    pub(super) version: String,
    size: (usize, u64),
    created: std::time::SystemTime,
}

impl StoragePlan {
    /// Freeze one recovery entry for a separate, irreversible confirmation.
    ///
    /// # Errors
    /// Rejects changed, unsafe, busy or referenced files, including project pins.
    pub fn preview_purge(
        mut self,
        check: impl FnOnce(&Path) -> io::Result<()>,
    ) -> io::Result<Self> {
        if self.action != StorageAction::Restore {
            return Err(Error::other(text::invalid_receipt()));
        }
        let version = match &self.info.version {
            Some(version) => version.clone(),
            None => self.info.selection.validate_home(&self.source)?,
        };
        let files = self.checked_files(&self.target.paths()?, check)?;
        self.purge = Some(Summary {
            version,
            size: (files.files.len(), files.bytes),
            created: files.created()?,
        });
        self.action = StorageAction::Purge;
        Ok(self)
    }

    /// Number of files and total bytes, including the local receipt, for a purge.
    #[must_use]
    pub fn purge_size(&self) -> (usize, u64) {
        self.purge.as_ref().map_or((0, 0), |s| s.size)
    }

    pub(super) fn checked_files(
        &self,
        paths: &Paths,
        check: impl FnOnce(&Path) -> io::Result<()>,
    ) -> io::Result<CheckedTree> {
        let home = &self.source;
        tree::plain(home)?;
        if home != &paths.removed
            || self.destination != paths.home
            || present(&paths.home)?
            || home.canonicalize()?.parent() != Some(paths.root.canonicalize()?.as_path())
            || updates::inspect(home, &self.target.id)?.info != self.info
        {
            return Err(Error::other(text::files_changed()));
        }
        check(home)?;
        tree::plain(home)?;
        ensure_unused(home)?;
        // Old archive receipts contain only the ZIP hash. The confirmed full
        // tree digest below remains mandatory for those copies too.
        if let Some(hash) = self.info.expected_payload()
            && !payload_digest(home)?.eq_ignore_ascii_case(hash)
        {
            return Err(Error::other(text::purge_unverified()));
        }
        let mut files = CheckedTree::default();
        if tree::scan(home, None, Some(&mut files), false)? != self.digest {
            return Err(Error::other(text::files_changed()));
        }
        if let Some(summary) = &self.purge
            && summary.created != files.created()?
        {
            return Err(Error::other(text::files_changed()));
        }
        Ok(files)
    }
}

#[derive(Default)]
pub(super) struct CheckedTree {
    files: Vec<(PathBuf, File)>,
    dirs: Vec<(PathBuf, File)>,
    bytes: u64,
}

impl CheckedTree {
    pub(super) fn directory(&mut self, path: &Path) -> io::Result<()> {
        self.dirs.push((path.to_owned(), guard(path, true)?));
        Ok(())
    }

    pub(super) fn file(&mut self, path: &Path, bytes: u64) -> io::Result<File> {
        let handle = guard(path, false)?;
        self.files.push((path.to_owned(), handle.try_clone()?));
        self.bytes = self.bytes.saturating_add(bytes);
        Ok(handle)
    }

    fn created(&self) -> io::Result<std::time::SystemTime> {
        self.dirs
            .first()
            .ok_or_else(|| Error::other(text::managed_missing()))?
            .1
            .metadata()?
            .created()
    }

    pub(super) fn delete(mut self) -> io::Result<()> {
        let paths: std::collections::HashSet<_> = self
            .dirs
            .iter()
            .chain(&self.files)
            .map(|(path, _)| path.as_path())
            .collect();
        for (dir, _) in &self.dirs {
            for entry in fs::read_dir(dir)? {
                if !paths.contains(entry?.path().as_path()) {
                    return Err(Error::other(text::files_changed()));
                }
            }
        }
        drop(paths);
        // The receipt is retained until the other files have been removed.
        let home = self
            .dirs
            .first()
            .ok_or_else(|| Error::other(text::managed_missing()))?
            .0
            .clone();
        let marker = home.join(MARKER);
        self.files.sort_by_key(|(path, _)| path == &marker);
        for (path, handle) in self.files {
            delete_entry(&path, handle)?;
        }
        for (path, handle) in self.dirs.into_iter().rev() {
            delete_entry(&path, handle)?;
        }
        Ok(())
    }
}

#[cfg(windows)]
pub(super) fn delete_entry(display_path: &Path, handle: File) -> io::Result<()> {
    use fs_at::os::windows::FileExt as _;

    // The Windows disposition API can ignore the read-only attribute.
    // Recheck it on the same object and never retry by name.
    if handle.metadata()?.permissions().readonly() {
        return Err(Error::other(text::purge_readonly(display_path.display())));
    }
    handle.delete_by_handle().map_err(|(_, error)| error)
}

#[cfg(not(windows))]
fn delete_entry(path: &Path, handle: File) -> io::Result<()> {
    let directory = handle.metadata()?.is_dir();
    drop(handle);
    if directory {
        fs::remove_dir(path)
    } else {
        fs::remove_file(path)
    }
}

fn guard(path: &Path, directory: bool) -> io::Result<File> {
    present(path)?;
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Request DELETE up front, never follow a reparse point, and prevent
        // rename/replacement while validating the remaining entries.
        const DELETE: u32 = 0x0001_0000;
        const GENERIC_READ: u32 = 0x8000_0000;
        const BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options
            .access_mode(GENERIC_READ | DELETE)
            .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT)
            .share_mode(if directory { 3 } else { 0 });
    }
    let file = options
        .open(path)
        .map_err(|e| Error::other(text::file_busy(path.display(), e)))?;
    let metadata = file.metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err(Error::other(text::reparse_point()));
        }
    }
    if metadata.is_dir() != directory {
        return Err(Error::other(text::files_changed()));
    }
    if metadata.permissions().readonly() {
        return Err(Error::other(text::purge_readonly(path.display())));
    }
    Ok(file)
}
