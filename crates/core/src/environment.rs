use std::env;
use std::io;
use std::path::PathBuf;

use serde::Serialize;

use crate::{executable, same_file};

/// The effective process environment and persistent Windows defaults, kept separate.
#[derive(Debug, Serialize)]
#[non_exhaustive]
pub struct Environment {
    /// `JAVA_HOME` inherited by this process.
    pub process_home: Option<PathBuf>,
    /// `JAVA_HOME` stored for the current user.
    pub user_home: Option<PathBuf>,
    /// `JAVA_HOME` stored for all users.
    pub machine_home: Option<PathBuf>,
    /// Executables on PATH in lookup order, including shadowed versions.
    pub java: Vec<PathBuf>,
    /// Compilers on PATH in lookup order.
    pub javac: Vec<PathBuf>,
}

/// Stable diagnostic codes for CLI automation.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Finding {
    /// Process `JAVA_HOME` is empty.
    HomeMissing,
    /// Process `JAVA_HOME` does not contain bin/java.exe.
    HomeInvalid,
    /// No java.exe on PATH.
    JavaMissing,
    /// The first java.exe on PATH differs from the one under `JAVA_HOME`.
    JavaMismatch,
    /// The first javac.exe does not belong to the first java.exe.
    CompilerMismatch,
}

impl Environment {
    /// Take a snapshot without starting Java or modifying the registry.
    ///
    /// # Errors
    /// Returns an I/O error when configured Windows defaults cannot be read.
    pub fn capture() -> io::Result<Self> {
        let process_home = env::var_os("JAVA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        #[cfg(windows)]
        let (user_home, machine_home) = registry_homes()?;
        #[cfg(not(windows))]
        let (user_home, machine_home) = (None, None);
        let path = env::var_os("PATH").unwrap_or_default();
        let candidates = |name: &str| {
            env::split_paths(&path)
                .filter(|dir| !dir.as_os_str().is_empty())
                .map(|dir| dir.join(name))
                .filter(|file| file.is_file())
                .collect()
        };
        Ok(Self {
            process_home,
            user_home,
            machine_home,
            java: candidates("java.exe"),
            javac: candidates("javac.exe"),
        })
    }

    /// Compare the active process settings. A JRE alone does not require javac.
    #[must_use]
    pub fn findings(&self) -> Vec<Finding> {
        let mut issues = Vec::new();
        let java = self.java.first();
        match &self.process_home {
            None => issues.push(Finding::HomeMissing),
            Some(home) => {
                let expected = executable(home, "java.exe");
                if !expected.is_file() {
                    issues.push(Finding::HomeInvalid);
                } else if java.is_some_and(|actual| !same_file(&expected, actual)) {
                    issues.push(Finding::JavaMismatch);
                }
            }
        }
        if let Some(java) = java {
            if let Some(javac) = self.javac.first()
                && !same_file(&java.with_file_name("javac.exe"), javac)
            {
                issues.push(Finding::CompilerMismatch);
            }
        } else {
            issues.push(Finding::JavaMissing);
        }
        issues
    }
}

#[cfg(windows)]
fn registry_homes() -> io::Result<(Option<PathBuf>, Option<PathBuf>)> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    let read = |root: RegKey, key: &str| match root
        .open_subkey(key)
        .and_then(|k| k.get_value::<String, _>("JAVA_HOME"))
    {
        Ok(value) if value.is_empty() => Ok(None),
        Ok(value) => Ok(Some(crate::expand_path(&value))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    };
    Ok((
        read(RegKey::predef(HKEY_CURRENT_USER), "Environment")?,
        read(
            RegKey::predef(HKEY_LOCAL_MACHINE),
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
        )?,
    ))
}
