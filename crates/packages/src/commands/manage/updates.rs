use java_manager_core::i18n::text;
mod external;
mod imported;
pub use external::{ExternalJava, ExternalStatus};
#[cfg(all(test, windows))]
mod tests;
mod version;
use super::{
    Deployment, MARKER, Paths, Receipt, Target, Transfer, default_root, present, read_receipt,
};
use crate::commands::{InstallProgress, Kind, Vendor};
pub(super) use imported::inspect_import;
use std::{
    fs,
    io::{self, Error},
    path::{Path, PathBuf},
};
use version::Version;
pub(super) use version::runtime;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Installed {
    pub(super) info: Receipt,
    // Include unknown fields and formatting when comparing approved plans.
    receipt_bytes: Vec<u8>,
    version: String,
}

pub(super) fn inspect(path: &Path, id: &str) -> io::Result<Installed> {
    let (info, receipt_bytes) = read_receipt(path, id)?;
    let (java, version) = if info.selection.vendor == Vendor::Imported {
        let (java, runtime, selection) = inspect_import(path)?;
        if selection != info.selection || info.imported_from.is_none() || info.version.is_none() {
            return Err(Error::other(text::copy_mismatch()));
        }
        (java, runtime)
    } else {
        let java = info.selection.validate_home(path)?;
        let version = runtime(path, &java)?;
        (java, version)
    };
    if info.version.as_ref().is_some_and(|v| v != &java) {
        return Err(Error::other(text::version_mismatch()));
    }
    Ok(Installed {
        info,
        receipt_bytes,
        version,
    })
}

/// Snapshot of an installation and its possible rollback target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManagedJava {
    root: PathBuf,
    current: Installed,
    previous: Option<Installed>,
}

/// Enumerate local managed packages. Individual failures do not hide healthy installations.
///
/// # Errors
/// Returns an error if the managed directory cannot be enumerated.
pub fn managed_java() -> io::Result<Vec<io::Result<ManagedJava>>> {
    scan(&default_root().ok_or_else(|| Error::other(text::no_local_app_data()))?)
}

fn scan(root: &Path) -> io::Result<Vec<io::Result<ManagedJava>>> {
    if !present(root)? {
        return Ok(Vec::new());
    }
    let mut list = Vec::new();
    for item in fs::read_dir(root)? {
        let dir = item?;
        let Some(id) = dir.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if id.starts_with('.') {
            continue;
        }
        let read = || {
            if !dir.file_type()?.is_dir()
                || !present(&dir.path())?
                || !present(&dir.path().join(MARKER))?
            {
                return Ok(None);
            }
            let target = Target {
                id: id.clone(),
                root: Some(root.into()),
                apply: false,
            };
            ManagedJava::read(&target.paths()?, &id).map(Some)
        };
        if let Some(result) = read().transpose() {
            list.push(result.map_err(|e| Error::other(format!("{id} · {e}"))));
        }
    }
    list.sort_by(|a, b| {
        a.as_ref()
            .ok()
            .map(ManagedJava::id)
            .cmp(&b.as_ref().ok().map(ManagedJava::id))
    });
    Ok(list)
}

impl ManagedJava {
    pub(super) fn read(paths: &Paths, id: &str) -> io::Result<Self> {
        let current = inspect(&paths.home, id)?;
        if present(&paths.removed)? {
            return Err(Error::other(text::removed_found()));
        }
        let previous = present(&paths.previous)?
            .then(|| inspect(&paths.previous, id))
            .transpose()?;
        if previous
            .as_ref()
            .is_some_and(|old| old.info.selection != current.info.selection)
        {
            return Err(Error::other(text::foreign_backup()));
        }
        Ok(Self {
            root: paths.root.clone(),
            current,
            previous,
        })
    }

    /// Local package identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.current.info.id
    }
    /// Installed runtime version.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.current.version
    }
    /// Vendor and package type.
    #[must_use]
    pub fn label(&self) -> String {
        self.current.info.selection.label()
    }
}

impl crate::commands::Selection {
    fn label(&self) -> String {
        let vendor = match self.vendor {
            Vendor::Temurin => "Eclipse Temurin",
            Vendor::Zulu => "Azul Zulu",
            Vendor::Corretto => "Amazon Corretto",
            Vendor::Liberica => "BellSoft Liberica",
            Vendor::Graalvm => "Oracle GraalVM",
            Vendor::GraalvmCe => "GraalVM CE",
            Vendor::ProJava => "PRO-Java",
            Vendor::Imported => text::local_copy(),
        };
        let kind = match self.kind {
            Kind::Jdk => "JDK",
            Kind::Jre => "JRE",
        };
        let fx = if self.fx { " + JavaFX" } else { "" };
        format!("{vendor} · {kind}{fx}")
    }
}

impl ManagedJava {
    /// Whether the publisher has a supported online catalog.
    #[must_use]
    pub const fn online(&self) -> bool {
        !matches!(
            self.current.info.selection.vendor,
            Vendor::ProJava | Vendor::Imported
        )
    }

    fn target(&self) -> Target {
        Target {
            id: self.id().into(),
            root: Some(self.root.clone()),
            apply: true,
        }
    }
    fn verify(&self, paths: &Paths) -> io::Result<()> {
        if &Self::read(paths, self.id())? != self {
            return Err(Error::other(text::install_changed()));
        }
        Ok(())
    }

    /// Query the catalog without installing a package.
    ///
    /// # Errors
    /// Propagates catalog and version errors.
    pub fn check(&self) -> io::Result<Option<UpdatePlan>> {
        if !self.online() {
            return Ok(None);
        }
        let selection = &self.current.info.selection;
        let latest = selection.lookup()?;
        let next = Version::read(&latest.version)?;
        if latest
            .sha256
            .eq_ignore_ascii_case(&self.current.info.sha256)
            || !next.newer(Version::read(self.version())?, selection.version)
        {
            return Ok(None);
        }
        Ok(Some(UpdatePlan {
            installed: self.clone(),
            version: latest.version,
            url: latest.url,
            checksum: latest.sha256.to_ascii_lowercase(),
        }))
    }

    /// Previous validated runtime and original archive checksum.
    #[must_use]
    pub fn backup(&self) -> Option<(&str, &str)> {
        self.previous
            .as_ref()
            .map(|old| (old.version.as_str(), old.info.sha256.as_str()))
    }

    /// Restore the backup after confirmation and verify both recorded payload hashes.
    /// Legacy ZIP receipts only identify the archive. For those copies, receipt,
    /// runtime and tree checks cannot detect every earlier change to installed files.
    ///
    /// # Errors
    /// Fails on a detected change or if the exclusive lock is unavailable.
    pub fn rollback(self) -> io::Result<()> {
        let target = self.target();
        let paths = target.paths()?;
        self.verify(&paths)?;
        target.transfer_locked(Transfer::Rollback, &paths)?;
        Ok(())
    }
    /// Installation directory.
    #[must_use]
    pub fn path(&self) -> PathBuf {
        self.root.join(self.id())
    }
}

/// Approved source and installation snapshot.
///
/// The plan records receipts and runtime versions. Applying it checks recorded
/// payload hashes and compares both trees before and after preparing the update.
/// Legacy ZIP receipts lack a payload hash, so earlier file changes may go undetected.
#[derive(Debug)]
pub struct UpdatePlan {
    installed: ManagedJava,
    version: String,
    url: String,
    checksum: String,
}

impl UpdatePlan {
    /// Target runtime.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }
    /// Exact download location.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }
    /// Approved SHA-256.
    #[must_use]
    pub fn checksum(&self) -> &str {
        &self.checksum
    }

    pub(super) fn verify(&self, paths: &Paths) -> io::Result<()> {
        self.installed.verify(paths)
    }
    pub(super) fn verify_archive(&self, home: &Path, java: &str) -> io::Result<()> {
        let actual = Version::read(&runtime(home, java)?)?;
        if !Version::read(&self.version)?.matches_archive(actual)
            || !actual.newer(
                Version::read(self.installed.version())?,
                self.installed.current.info.selection.version,
            )
        {
            return Err(Error::other(text::archive_version()));
        }
        Ok(())
    }

    /// Install the approved release after confirmation.
    ///
    /// # Errors
    /// Rejects changed installations, modified archives and lock conflicts.
    pub fn install(self) -> io::Result<()> {
        self.apply(None)
    }

    /// Update the approved installation and publish progress to the supplied handle.
    ///
    /// # Errors
    /// Propagates the same failures as [`Self::install`].
    pub fn install_with_progress(self, progress: InstallProgress) -> io::Result<()> {
        self.apply(Some(progress))
    }

    fn apply(self, progress: Option<InstallProgress>) -> io::Result<()> {
        let deployment = Deployment {
            target: self.installed.target(),
            selection: self.installed.current.info.selection.clone(),
            archive: None,
            sha256: None,
            approved: Some((self.url.clone(), self.checksum.clone())),
            progress,
        };
        deployment.deploy_checked(true, Some(&self))?;
        Ok(())
    }
}
