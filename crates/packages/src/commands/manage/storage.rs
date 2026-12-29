//! Local Java storage operations with separate confirmation for permanent deletion.
use java_manager_core::i18n::text;
mod purge;
pub(super) use purge::payload_digest;
mod references;
#[cfg(all(test, windows))]
mod tests;
mod tree;
pub(super) use references::ensure_unused;

use super::{MARKER, Receipt, Target, Transfer, default_root, move_dir, present, receipt, updates};

use std::{
    fs::{self, File},
    io::{self, Error},
    path::{Path, PathBuf},
};

/// Operation shown for explicit confirmation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageAction {
    /// Copy an external Java without modifying the source.
    Import,
    /// Move into the package's recovery directory.
    Remove,
    /// Move back from the recovery directory.
    Restore,
    /// Permanently delete one verified recovery copy.
    Purge,
}

/// An immutable preview bound to the selected tree and destination.
#[derive(Debug)]
pub struct StoragePlan {
    action: StorageAction,
    source: PathBuf,
    destination: PathBuf,
    target: Target,
    info: Receipt,
    digest: String,
    purge: Option<purge::Summary>,
}

fn root() -> io::Result<PathBuf> {
    default_root().ok_or_else(|| Error::other(text::no_local_app_data()))
}

fn managed_id(home: &Path, root: &Path) -> Option<String> {
    let id = home.file_name()?.to_str()?;
    if id.starts_with('.') || home.parent()?.canonicalize().ok()? != root.canonicalize().ok()? {
        return None;
    }
    receipt(home, id).ok().map(|r| r.id)
}

/// Check the local receipt without scanning the Java tree.
#[must_use]
pub fn is_managed_home(home: &Path) -> bool {
    default_root().is_some_and(|base| managed_id(home, &base).is_some())
}

/// List recoverable Java copies, preserving individual failures.
///
/// # Errors
/// Returns directory access errors.
pub fn removed_java() -> io::Result<Vec<io::Result<StoragePlan>>> {
    trash(&root()?)
}

fn trash(base: &Path) -> io::Result<Vec<io::Result<StoragePlan>>> {
    tree::plain(base)?;
    let mut result = Vec::new();
    if present(base)? {
        for entry in fs::read_dir(base)? {
            let file = entry?.file_name();
            if let Some(id) = file
                .to_str()
                .and_then(|n| n.strip_prefix('.'))
                .and_then(|n| n.strip_suffix(".removed"))
            {
                result.push(
                    StoragePlan::transfer(base, id, Transfer::Restore)
                        .map_err(|e| Error::other(format!("{id} · {e}"))),
                );
            }
        }
    }
    Ok(result)
}

impl StoragePlan {
    /// Preview a managed removal or a separate copy of an external installation.
    ///
    /// # Errors
    /// Rejects invalid trees, occupied destinations and unsafe paths.
    pub fn preview(home: &Path) -> io::Result<Self> {
        Self::read(home, &root()?)
    }

    fn read(home: &Path, base: &Path) -> io::Result<Self> {
        tree::disjoint(home, base)?;
        if let Some(id) = managed_id(home, base) {
            return Self::transfer(base, &id, Transfer::Remove);
        }
        if present(&home.join(MARKER))? {
            return Err(Error::other(text::foreign_receipt()));
        }
        let (version, _, selection) = updates::inspect_import(home)?;
        let major = selection.version;
        let digest = tree::digest(home, None)?;
        let id = format!("local-{major}-{digest:.12}");
        let target = Target {
            id: id.clone(),
            root: Some(base.to_owned()),
            apply: false,
        };
        let paths = target.paths()?;
        paths.check_available()?;
        let info = Receipt {
            id,
            version: Some(version),
            selection,
            sha256: digest.clone(),
            payload_sha256: None,
            imported_from: Some(home.to_owned()),
        };
        Ok(Self {
            action: StorageAction::Import,
            source: home.to_owned(),
            destination: paths.home,
            target,
            info,
            digest,
            purge: None,
        })
    }

    fn transfer(base: &Path, id: &str, operation: Transfer) -> io::Result<Self> {
        let target = Target {
            id: id.to_owned(),
            root: Some(base.to_owned()),
            apply: false,
        };
        let paths = target.paths()?;
        let (action, source, destination) = match operation {
            Transfer::Remove => (StorageAction::Remove, paths.home, paths.removed),
            Transfer::Restore => (StorageAction::Restore, paths.removed, paths.home),
            Transfer::Rollback => return Err(Error::other(text::rollback_updates())),
        };
        if present(&destination)? {
            return Err(Error::other(text::target_taken()));
        }
        let info = updates::inspect(&source, id)?.info;
        let digest = tree::digest(&source, None)?;
        if action == StorageAction::Remove {
            ensure_unused(&source)?;
        } else {
            tree::available(&source)?;
        }
        Ok(Self {
            action,
            source,
            destination,
            target,
            info,
            digest,
            purge: None,
        })
    }

    /// Planned operation.
    #[must_use]
    pub const fn action(&self) -> StorageAction {
        self.action
    }
    /// Current Java directory.
    #[must_use]
    pub fn source(&self) -> &Path {
        &self.source
    }
    /// Directory to be created, or the unused restore path for a purge.
    #[must_use]
    pub fn destination(&self) -> &Path {
        &self.destination
    }
    /// Java version recorded by the manager, when present.
    #[must_use]
    pub fn version(&self) -> Option<&str> {
        self.info
            .version
            .as_deref()
            .or_else(|| self.purge.as_ref().map(|s| s.version.as_str()))
    }
    /// SHA-256 of the directory snapshot, distinct from a ZIP hash.
    #[must_use]
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// Execute once under the package lock. The caller checks project-specific references.
    ///
    /// # Errors
    /// Rejects stale, busy or unsafe trees and propagates the caller's veto.
    pub fn apply(mut self, check_removal: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
        let base = self
            .target
            .root
            .as_ref()
            .ok_or_else(|| Error::other(text::no_folder()))?;
        tree::disjoint(&self.source, base)?;
        self.target.apply = true;
        let paths = self.target.paths()?;
        let changed = || Error::other(text::files_changed());
        match self.action {
            StorageAction::Import => {
                paths.check_available()?;
                let stage = tempfile::Builder::new()
                    .prefix(".stage-")
                    .tempdir_in(&paths.root)?;
                if tree::digest(&self.source, Some(stage.path()))? != self.digest {
                    return Err(changed());
                }
                self.info.write(stage.path())?;
                updates::inspect(stage.path(), &self.target.id)?;
                paths.check_available()?;
                move_dir(stage.path(), &paths.home)
            }
            StorageAction::Purge => {
                let files = self.checked_files(&paths, check_removal)?;
                files.delete()
            }
            StorageAction::Remove | StorageAction::Restore => {
                if tree::digest(&self.source, None)? != self.digest {
                    return Err(changed());
                }
                let operation = if self.action == StorageAction::Remove {
                    check_removal(&self.source)?;
                    Transfer::Remove
                } else {
                    tree::available(&self.source)?;
                    Transfer::Restore
                };
                self.target.transfer_locked(operation, &paths)?;
                Ok(())
            }
        }
    }
}
