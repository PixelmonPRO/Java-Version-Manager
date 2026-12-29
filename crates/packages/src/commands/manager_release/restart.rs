use super::{super::manage::present, ManagerUpdate, download, replace};
use std::{
    env,
    fs::{self, File},
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub(super) const PREFIX: &str = ".jvm-update-";
pub(super) const HELPER: &str = "apply.exe";
const MANAGER: &str = "java-manager.exe";
const APPLY: &str = "--apply-manager-update";
const START: &str = "--manager-started";
const RESTORED: &str = "--manager-restored";
const LOCK: &str = ".jvm-update.lock";

fn reserve(root: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.read(true).write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        const DELETE_ON_CLOSE: u32 = 0x0400_0000;
        options.share_mode(0).custom_flags(DELETE_ON_CLOSE);
    }
    options.open(root.join(LOCK))
}

fn stage_name(name: &str) -> bool {
    name.strip_prefix(PREFIX).is_some_and(|suffix| {
        suffix.len() == 16 && suffix.bytes().all(|c| c.is_ascii_alphanumeric())
    })
}

impl ManagerUpdate {
    /// Start the local replacement process. The calling window must then quit.
    ///
    /// # Errors
    /// Returns a launch error before giving up ownership of the staging folder.
    pub fn restart(self) -> io::Result<()> {
        let root = self.stage.path().parent().ok_or(ErrorKind::NotFound)?;
        if present(&root.join(LOCK))? {
            return Err(ErrorKind::AlreadyExists.into());
        }
        let helper = self.stage.path().join(HELPER);
        if !present(self.stage.path())?
            || !present(&helper)?
            || !same_file(&helper, &env::current_exe()?)?
        {
            return Err(ErrorKind::InvalidData.into());
        }
        let accepted = self.stage.path().join("accepted");
        if present(&accepted)? {
            return Err(ErrorKind::AlreadyExists.into());
        }
        let mut worker = Command::new(helper)
            .args([APPLY, &self.tag, &self.hash])
            .stdin(Stdio::null())
            .spawn()?;
        let handshake = health(&mut worker, &accepted, Duration::from_secs(5))
            .and_then(|()| fs::remove_file(&accepted));
        if let Err(error) = handshake {
            if worker.try_wait()?.is_none() {
                worker.kill()?;
                worker.wait()?;
            }
            return Err(error);
        }
        drop(self.stage.keep());
        Ok(())
    }
}

fn same_file(left: &Path, right: &Path) -> io::Result<bool> {
    use sha2::{Digest as _, Sha256};
    let digest = |path: &Path| {
        let mut hash = Sha256::new();
        io::copy(&mut File::open(path)?, &mut hash)?;
        Ok::<_, io::Error>(hash.finalize())
    };
    Ok(digest(left)? == digest(right)?)
}

fn wait_until(timeout: Duration, mut check: impl FnMut() -> io::Result<bool>) -> io::Result<()> {
    let start = Instant::now();
    while !check()? {
        if start.elapsed() >= timeout {
            return Err(ErrorKind::TimedOut.into());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn health(child: &mut Child, marker: &Path, timeout: Duration) -> io::Result<()> {
    wait_until(timeout, || {
        if child.try_wait()?.is_some() {
            return Err(ErrorKind::BrokenPipe.into());
        }
        Ok(marker.is_file())
    })
}

fn start_and_commit(
    child: &mut Child,
    marker: &Path,
    commit: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let result = health(child, marker, Duration::from_secs(45)).and_then(|()| commit());
    if result.is_err() && child.try_wait()?.is_none() {
        child.kill()?;
        child.wait()?;
    }
    result
}

fn apply(root: &Path, stage: &Path, name: &str, tag: &str, hash: &str) -> io::Result<()> {
    let bytes = download::reopen(stage, tag, hash)?;
    let exe = root.join(MANAGER);
    wait_until(Duration::from_secs(20), || {
        Ok(File::options().write(true).open(&exe).is_ok())
    })
    .map_err(|_| io::Error::from(ErrorKind::WouldBlock))?;
    if !same_file(&exe, &stage.join(HELPER))? {
        return Err(ErrorKind::InvalidData.into());
    }
    let version = tag.trim_start_matches('v');
    #[cfg(windows)]
    let registration = replace::registration(root, version)?;
    let marker = stage.join("ready");
    if present(&marker)? {
        return Err(ErrorKind::AlreadyExists.into());
    }
    replace::install(root, &bytes, || {
        let mut child = Command::new(&exe)
            .args([START, name, version])
            .stdin(Stdio::null())
            .spawn()?;
        start_and_commit(&mut child, &marker, || {
            #[cfg(windows)]
            if let Some(transaction) = registration {
                transaction.commit()?;
            }
            Ok(())
        })
    })
}

fn run_helper(exe: &Path, tag: &str, hash: &str) -> io::Result<()> {
    let stage = exe.parent().ok_or(ErrorKind::NotFound)?;
    let root = stage.parent().ok_or(ErrorKind::NotFound)?;
    let name = stage
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|name| stage_name(name))
        .ok_or(ErrorKind::InvalidInput)?;
    let manager = root.join(MANAGER);
    if !present(stage)? || !present(&manager)? || !same_file(&manager, exe)? {
        return Err(ErrorKind::InvalidInput.into());
    }
    let Ok(_lock) = reserve(root) else {
        return Ok(());
    };
    let accepted = stage.join("accepted");
    File::create_new(&accepted)?;
    wait_until(Duration::from_secs(10), || Ok(!accepted.try_exists()?))?;
    let result = apply(root, stage, name, tag, hash);
    for file in ["package.zip", "proof.json", "ready"] {
        drop(fs::remove_file(stage.join(file)));
    }
    if let Err(error) = result {
        if matches!(error.get_ref(), Some(cause) if cause.is::<replace::IncompleteRestore>())
            || !same_file(&manager, exe)?
        {
            return Err(error);
        }
        let reason = if error.kind() == ErrorKind::WouldBlock
            || matches!(error.raw_os_error(), Some(5 | 32 | 33))
        {
            "locked"
        } else if error.kind() == ErrorKind::InvalidData {
            "invalid"
        } else {
            "startup"
        };
        Command::new(manager)
            .args([RESTORED, name, reason])
            .stdin(Stdio::null())
            .spawn()?;
    }
    Ok(())
}

/// Handle the private restart entry point only in the staged executable.
///
/// # Errors
/// Returns a recovery error when the previous installation cannot be reopened safely.
pub fn apply_manager_update() -> io::Result<bool> {
    let exe = env::current_exe()?;
    if exe.file_name() != Some(HELPER.as_ref()) {
        return Ok(false);
    }
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(APPLY.as_ref()) {
        return Ok(false);
    }
    if let (Some(tag), Some(hash)) = (args.next(), args.next())
        && let (Some(tag), Some(hash)) = (tag.to_str(), hash.to_str())
    {
        run_helper(&exe, tag, hash)?;
    }
    Ok(true)
}

fn session() -> Option<(PathBuf, bool)> {
    let exe = env::current_exe().ok()?;
    let mut args = env::args_os().skip(1);
    let mode = args.next()?;
    let name = args.next()?;
    let success = mode == START && args.next()?.to_str()? == env!("CARGO_PKG_VERSION");
    if (mode != RESTORED && !success) || !stage_name(name.to_str()?) {
        return None;
    }
    let stage = exe.parent()?.join(name);
    (present(&stage).ok()? && present(&stage.join(HELPER)).ok()?).then_some((stage, success))
}

/// Acknowledge the first frame, then wait off the UI thread for the installer to finish.
///
/// # Errors
/// A restored session reports the reason for returning to the previous version.
pub fn manager_started() -> Option<Result<(), &'static str>> {
    let (stage, success) = session()?;
    if success {
        let marker = stage.join("ready");
        File::create_new(&marker).ok()?;
        wait_until(Duration::from_secs(50), || Ok(!marker.try_exists()?)).ok()?;
    }
    thread::spawn(move || {
        drop(wait_until(Duration::from_secs(30), || {
            Ok(fs::remove_file(stage.join(HELPER)).is_ok())
        }));
        drop(fs::remove_dir(stage));
    });
    Some(if success {
        Ok(())
    } else {
        let reason = env::args_os().nth(3);
        Err(match reason.as_deref().and_then(std::ffi::OsStr::to_str) {
            Some("locked") => java_manager_core::i18n::text::manager_locked(),
            Some("invalid") => java_manager_core::i18n::text::manager_layout(),
            _ => java_manager_core::i18n::text::manager_start_failed(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn competing_restart_keeps_the_window_and_discards_its_staging_directory() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let guard = reserve(root.path())?;
        let stage = tempfile::tempdir_in(root.path())?;
        let path = stage.path().to_owned();
        fs::write(path.join("package.zip"), b"staged")?;
        let pending = ManagerUpdate {
            stage,
            tag: "v2.0.1".into(),
            hash: String::new(),
        };
        let conflict = pending.restart().err().ok_or(ErrorKind::InvalidData)?;
        assert!(
            matches!(
                conflict.kind(),
                ErrorKind::AlreadyExists | ErrorKind::PermissionDenied
            ) || conflict.raw_os_error() == Some(32)
        );
        assert!(!path.try_exists()?);
        assert!(present(&root.path().join(LOCK))?);
        drop(guard);
        assert!(!root.path().join(LOCK).try_exists()?);
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn child_readiness_controls_windows_registration() -> io::Result<()> {
        use std::io::Read as _;
        use winreg::{HKCU, enums::RegDisposition::REG_CREATED_NEW_KEY};
        const CHILD: &str = "JVM_TEST_MANAGER_CHILD";
        if env::var_os(CHILD).is_some() {
            File::create_new("ready")?;
            let mut end = [0_u8];
            assert_eq!(io::stdin().read(&mut end)?, 0);
            return Ok(());
        }
        let dir = tempfile::tempdir()?;
        let marker = dir.path().join("ready");
        let name = format!(
            r"Software\JVM-registration-test-{}",
            dir.path()
                .file_name()
                .ok_or(ErrorKind::NotFound)?
                .to_string_lossy()
        );
        let (key, disposition) = HKCU.create_subkey(&name)?;
        if disposition != REG_CREATED_NEW_KEY {
            return Err(ErrorKind::AlreadyExists.into());
        }
        let previous = env!("CARGO_PKG_VERSION");
        let next = "2.99.0";
        let result = (|| {
            key.set_value("InstallLocation", &dir.path().to_string_lossy().as_ref())?;
            key.set_value("DisplayVersion", &previous)?;
            key.set_value("DisplayName", &format!("Java Version Manager {previous}"))?;
            let transaction = || {
                replace::registration_at(dir.path(), next, &name)?
                    .ok_or_else(|| io::Error::from(ErrorKind::NotFound))
            };
            let other = tempfile::tempdir()?;
            assert!(replace::registration_at(other.path(), next, &name)?.is_none());
            let aborted = transaction()?;
            let mut early = Command::new(env::current_exe()?)
                .arg("--list")
                .stdout(Stdio::null())
                .spawn()?;
            early.wait()?;
            assert!(start_and_commit(&mut early, &marker, || aborted.commit()).is_err());
            assert_eq!(key.get_value::<String, _>("DisplayVersion")?, previous);
            let approved = transaction()?;
            let mut child = Command::new(env::current_exe()?)
                .arg("child_readiness_controls_windows_registration")
                .current_dir(dir.path())
                .env(CHILD, "1")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()?;
            start_and_commit(&mut child, &marker, || approved.commit())?;
            drop(child.stdin.take());
            assert!(child.wait()?.success());
            assert_eq!(key.get_value::<String, _>("DisplayVersion")?, next);
            assert_eq!(
                key.get_value::<String, _>("DisplayName")?,
                format!("Java Version Manager {next}")
            );
            Ok::<_, io::Error>(())
        })();
        drop(key);
        HKCU.delete_subkey(name)?;
        result
    }

    #[test]
    fn stage_identifier_must_be_one_generated_directory_name() {
        assert!(stage_name(".jvm-update-2A5ds9fg50Ickg92"));
        for name in [
            ".jvm-update-abc",
            ".jvm-update-2A5ds9fg50Ickg9/",
            "../.jvm-update-2A5ds9fg50Ickg92",
        ] {
            assert!(!stage_name(name));
        }
    }

    #[test]
    fn early_exit_beats_a_stale_ready_marker() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let marker = dir.path().join("ready");
        File::create_new(&marker)?;
        let mut child = Command::new(env::current_exe()?)
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()?;
        assert!(child.wait()?.success());
        assert_eq!(
            health(&mut child, &marker, Duration::ZERO)
                .err()
                .map(|e| e.kind()),
            Some(ErrorKind::BrokenPipe)
        );
        assert_eq!(
            wait_until(Duration::ZERO, || Ok(false))
                .err()
                .map(|e| e.kind()),
            Some(ErrorKind::TimedOut)
        );
        Ok(())
    }
}
