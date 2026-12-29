use super::{Deployment, Selection, Target, archive::safe_component, catalog::valid_hash};
use java_manager_core::i18n::text;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, Error, Read, Write},
    path::{Path, PathBuf},
};

const MARKER: &str = ".java-manager-v2.json";
const RECEIPT_LIMIT: u64 = 4096;
pub(super) mod storage;
pub(super) mod updates;
#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
struct Receipt {
    id: String,
    selection: Selection,
    #[serde(default)]
    version: Option<String>,
    sha256: String,
    #[serde(
        default,
        deserialize_with = "payload_hash",
        skip_serializing_if = "Option::is_none"
    )]
    payload_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    imported_from: Option<PathBuf>,
}

// Only an absent field denotes a legacy receipt. Explicit null must not
// downgrade a protected installation to an unverified payload.
fn payload_hash<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<String>, D::Error> {
    String::deserialize(input).map(Some)
}

pub(super) fn present(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err(Error::other(text::reparse_point()));
                }
            }
            if meta.is_symlink() {
                return Err(Error::other(text::link_rejected()));
            }
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

fn receipt(path: &Path, id: &str) -> io::Result<Receipt> {
    read_receipt(path, id).map(|(info, _)| info)
}

fn read_receipt(path: &Path, id: &str) -> io::Result<(Receipt, Vec<u8>)> {
    let marker = path.join(MARKER);
    if !present(path)?
        || !present(&marker)?
        || !marker.is_file()
        || marker.metadata()?.len() > RECEIPT_LIMIT
    {
        return Err(Error::other(text::managed_missing()));
    }
    let mut bytes = Vec::new();
    File::open(marker)?
        .take(RECEIPT_LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).map_err(Error::other)? > RECEIPT_LIMIT {
        return Err(Error::other(text::receipt_too_large()));
    }
    let info: Receipt = serde_json::from_slice(&bytes)?;
    if info.id != id
        || !valid_hash(&info.sha256)
        || info
            .payload_sha256
            .as_deref()
            .is_some_and(|hash| !valid_hash(hash))
    {
        return Err(Error::other(text::invalid_receipt()));
    }
    Ok((info, bytes))
}

fn lock(root: &Path) -> io::Result<File> {
    fs::create_dir_all(root)?;
    let path = root.join(".packages.lock");
    present(&path)?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    file.try_lock().map_err(Error::other)?;
    Ok(file)
}

fn move_dir(from: &Path, to: &Path) -> io::Result<()> {
    if present(to)? {
        return Err(Error::other(text::path_taken(to.display())));
    }
    fs::rename(from, to)
}

struct Paths {
    root: PathBuf,
    home: PathBuf,
    removed: PathBuf,
    previous: PathBuf,
    _guard: Option<File>,
}

fn default_root() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|s| PathBuf::from(s).join("JavaVersionManager").join("jdks"))
        .filter(|path| path.is_absolute())
}

impl Target {
    fn paths(&self) -> io::Result<Paths> {
        let id = &self.id;
        if id.is_empty()
            || id.len() > 80
            || !safe_component(id)
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err(Error::other(text::name_rules()));
        }
        let root = self
            .root
            .clone()
            .or_else(default_root)
            .ok_or_else(|| Error::other(text::need_root()))?;
        present(&root)?;
        let guard = self.apply.then(|| lock(&root)).transpose()?;
        Ok(Paths {
            home: root.join(id),
            removed: root.join(format!(".{id}.removed")),
            previous: root.join(format!(".{id}.previous")),
            root,
            _guard: guard,
        })
    }

    pub(super) fn transfer(&self, operation: Transfer) -> io::Result<Value> {
        let paths = self.paths()?;
        self.transfer_locked(operation, &paths)
    }

    fn transfer_locked(&self, operation: Transfer, paths: &Paths) -> io::Result<Value> {
        if matches!(operation, Transfer::Rollback) && present(&paths.removed)? {
            return Err(Error::other(text::restore_before_rollback(&self.id)));
        }
        let (action, from, to) = match operation {
            Transfer::Remove => (text::removal(), &paths.home, &paths.removed),
            Transfer::Restore => (text::recovery(), &paths.removed, &paths.home),
            Transfer::Rollback => (text::rollback(), &paths.previous, &paths.home),
        };
        updates::inspect(from, &self.id)?;
        if matches!(operation, Transfer::Remove) {
            storage::ensure_unused(from)?;
        }
        let swap = matches!(operation, Transfer::Rollback) && present(to)?;
        if swap {
            receipt(to, &self.id)?;
        } else if present(to)? {
            return Err(Error::other(text::destination_exists()));
        }
        if self.apply {
            if matches!(operation, Transfer::Rollback) {
                paths.checked_payloads(&self.id)?;
            }
            if swap {
                let backup = paths.unique_backup()?;
                replace(&paths.home, from, &backup)?;
            } else {
                move_dir(from, to)?;
            }
        }
        Ok(json!({"action":action,"applied":self.apply,"from":from,"to":to}))
    }
}

#[derive(Clone, Copy)]
pub(super) enum Transfer {
    Remove,
    Restore,
    Rollback,
}

#[derive(PartialEq, Eq)]
struct Payload {
    receipt: Vec<u8>,
    digest: String,
}

impl Payload {
    fn checked(home: &Path, id: &str) -> io::Result<Self> {
        let (info, receipt) = read_receipt(home, id)?;
        let digest = storage::payload_digest(home)?;
        if info
            .expected_payload()
            .is_some_and(|hash| !digest.eq_ignore_ascii_case(hash))
        {
            return Err(Error::other(text::files_changed()));
        }
        Ok(Self { receipt, digest })
    }
}

impl Paths {
    fn checked_payloads(&self, id: &str) -> io::Result<[Option<Payload>; 2]> {
        let read = |home: &Path| {
            present(home)?
                .then(|| Payload::checked(home, id))
                .transpose()
        };
        Ok([read(&self.home)?, read(&self.previous)?])
    }

    fn check_available(&self) -> io::Result<()> {
        if present(&self.home)? || present(&self.removed)? || present(&self.previous)? {
            return Err(Error::other(text::name_taken()));
        }
        Ok(())
    }

    fn update(&self, incoming: &Path) -> io::Result<()> {
        if !present(&self.previous)? {
            return replace(&self.home, incoming, &self.previous);
        }
        let backup = self.unique_backup()?;
        let error = if let Err(error) = move_dir(&self.previous, &backup) {
            error
        } else {
            let Err(error) = replace(&self.home, incoming, &self.previous) else {
                return Ok(());
            };
            move_dir(&backup, &self.previous).map_err(|restore| {
                Error::other(text::preserved(&error, backup.display(), restore))
            })?;
            error
        };
        if let Some(folder) = backup.parent() {
            fs::remove_dir(folder).map_err(|cleanup| {
                Error::other(text::cleanup_failed(&error, folder.display(), cleanup))
            })?;
        }
        Err(error)
    }

    fn unique_backup(&self) -> io::Result<PathBuf> {
        let folder = tempfile::Builder::new()
            .prefix(".history-")
            .tempdir_in(&self.root)?
            .keep();
        Ok(folder.join("java"))
    }
}

fn replace(home: &Path, new_home: &Path, backup: &Path) -> io::Result<()> {
    move_dir(home, backup)?;
    if let Err(error) = move_dir(new_home, home) {
        move_dir(backup, home).map_err(|restore| {
            Error::other(text::backup_location(&error, backup.display(), restore))
        })?;
        return Err(error);
    }
    Ok(())
}

impl Receipt {
    fn expected_payload(&self) -> Option<&str> {
        if self.imported_from.is_some() {
            Some(&self.sha256)
        } else {
            self.payload_sha256.as_deref()
        }
    }

    fn write(&self, home: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec(self)?;
        if u64::try_from(bytes.len()).map_err(Error::other)? > RECEIPT_LIMIT {
            return Err(Error::other(text::receipt_too_large()));
        }
        File::create_new(home.join(MARKER))?.write_all(&bytes)
    }
}

impl Deployment {
    pub(super) fn preview(mut self) -> io::Result<super::InstallPlan> {
        let mut paths = self.target.paths()?;
        // A purged installation may still have a recoverable rollback copy.
        if !present(&paths.home)? && !present(&paths.removed)? && present(&paths.previous)? {
            receipt(&paths.previous, &self.target.id)?;
            self.target.id.push_str("-2");
            paths = self.target.paths()?;
        }
        paths.check_available()?;
        let (url, checksum) = self.source()?;
        self.target.root = Some(paths.root);
        self.target.apply = true;
        self.approved = Some((url.clone(), checksum.clone()));
        Ok(super::InstallPlan {
            deployment: self,
            destination: paths.home,
            url,
            checksum,
        })
    }

    pub(super) fn deploy(self, update: bool) -> io::Result<Value> {
        self.deploy_checked(update, None)
    }

    fn deploy_checked(
        mut self,
        update: bool,
        plan: Option<&updates::UpdatePlan>,
    ) -> io::Result<Value> {
        let paths = self.target.paths()?;
        if let Some(plan) = plan {
            plan.verify(&paths)?;
        }
        let id = &self.target.id;
        let action = if update {
            let old = receipt(&paths.home, id)?;
            if old.selection != self.selection {
                return Err(Error::other(text::update_mismatch()));
            }
            if present(&paths.previous)? {
                receipt(&paths.previous, id)?;
            }
            text::upgrade()
        } else {
            paths.check_available()?;
            text::installation()
        };
        // Legacy ZIP receipts have no tree hash. Bind both trees to the start
        // of this operation so a change during the download still fails.
        let before = (update && self.target.apply)
            .then(|| paths.checked_payloads(id))
            .transpose()?;
        let network_plan = if update && self.archive.is_none() && plan.is_none() {
            let installed = updates::ManagedJava::read(&paths, id)?;
            let candidate = installed
                .check()?
                .ok_or_else(|| Error::other(text::no_new_build()))?;
            self.approved = Some((candidate.url().into(), candidate.checksum().into()));
            Some(candidate)
        } else {
            None
        };
        let plan = plan.or(network_plan.as_ref());
        let source = self.source()?;
        let report = json!({"action":action,"applied":self.target.apply,"to":paths.home,"source":source.0,"sha256":source.1,"selection":self.selection});
        if self.target.apply {
            let stage = tempfile::Builder::new()
                .prefix(".stage-")
                .tempdir_in(&paths.root)?;
            let (home, version) = self.unpack(stage.path(), &source)?;
            if let Some(plan) = plan {
                plan.verify_archive(&home, &version)?;
            } else {
                updates::runtime(&home, &version)?;
            }
            let marker = Receipt {
                version: Some(version),
                id: self.target.id,
                selection: self.selection,
                sha256: source.1,
                payload_sha256: Some(storage::payload_digest(&home)?),
                imported_from: None,
            };
            marker.write(&home)?;
            if let Some(plan) = plan {
                plan.verify(&paths)?;
            }
            if let Some(before) = before {
                if paths.checked_payloads(&marker.id)? != before {
                    return Err(Error::other(text::files_changed()));
                }
                paths.update(&home)?;
            } else {
                move_dir(&home, &paths.home)?;
            }
        }
        Ok(report)
    }
}
