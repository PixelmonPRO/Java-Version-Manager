//! Transactional management of the Windows user Java defaults.

mod paths;
mod planning;
mod transaction;

use paths::persisted;
use planning::plan;
#[cfg(test)]
use transaction::apply;
#[cfg(test)]
use winreg::transaction::Transaction;

use crate::i18n::text;

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{fmt, io};
use winreg::{
    HKCU, HKLM, RegKey,
    enums::{REG_EXPAND_SZ, REG_SZ},
    types::{FromRegValue, ToRegValue},
};

const BACKUP_KEY: &str = r"Software\JavaVersionManager";
const BACKUP: &str = "PreviousEnvironment";
const RESTORED_PATH: &str = "RestoredPathPrefix";
const MACHINE: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";

/// Get persisted Java homes and PATH directories for user and system removal checks.
///
/// # Errors
/// Propagates unreadable or malformed registry settings.
pub fn persistent_paths() -> io::Result<Vec<PathBuf>> {
    persisted(
        &HKCU.open_subkey("Environment")?,
        &HKLM.open_subkey(MACHINE)?,
    )
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Value {
    text: String,
    expand: bool,
}

impl Value {
    fn read(key: &RegKey, name: &str) -> io::Result<Option<Self>> {
        let raw = match key.get_raw_value(name) {
            Ok(raw) => raw,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let text = String::from_reg_value(&raw)?;
        if !matches!(raw.vtype, REG_SZ | REG_EXPAND_SZ)
            || text.contains('\0')
            || text.to_reg_value().bytes != raw.bytes
        {
            return Err(io::Error::other(text::invalid_value(name)));
        }
        Ok(Some(Self {
            text,
            expand: raw.vtype == REG_EXPAND_SZ,
        }))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Environment {
    java_home: Option<Value>,
    jdk_home: Option<Value>,
    path: Option<Value>,
}

impl Environment {
    fn read(key: &RegKey) -> io::Result<Self> {
        Ok(Self {
            java_home: Value::read(key, "JAVA_HOME")?,
            jdk_home: Value::read(key, "JDK_HOME")?,
            path: Value::read(key, "Path")?,
        })
    }
}

/// Registry snapshots in the CLI and previous-environment backup format.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Plan {
    applied: bool,
    before: Environment,
    after: Environment,
}

impl fmt::Display for Plan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "HKCU\\Environment · {}",
            if self.before == self.after {
                text::persisted()
            } else if self.applied {
                text::written()
            } else {
                text::preview_only()
            }
        )?;
        for (name, old, new) in [
            ("JAVA_HOME", &self.before.java_home, &self.after.java_home),
            ("JDK_HOME", &self.before.jdk_home, &self.after.jdk_home),
            ("Path", &self.before.path, &self.after.path),
        ] {
            writeln!(
                f,
                "{name}: {} → {}",
                display(old.as_ref()),
                display(new.as_ref())
            )?;
        }
        Ok(())
    }
}

fn display(value: Option<&Value>) -> &str {
    value.map_or("—", |v| v.text.as_str())
}

#[derive(Debug, PartialEq, Eq)]
struct Target {
    home: PathBuf,
    jdk: bool,
}

/// A preview tied to the inspected installation and exact registry values.
#[derive(Debug)]
pub struct Preview {
    target: Option<Target>,
    previous_prefix: Option<String>,
    roots: std::collections::BTreeSet<PathBuf>,
    plan: Plan,
    options: Variables,
    managed: Option<ManagedPath>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct ManagedPath {
    home: String,
    original: Option<Value>,
}

#[derive(Serialize, Deserialize)]
struct Backup {
    #[serde(flatten)]
    plan: Plan,
    #[serde(default)]
    managed: Option<ManagedPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_prefix: Option<String>,
}

/// Additional user variables to change alongside `JAVA_HOME`.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Prepend the selected bin directory to user PATH.
    pub path: bool,
    /// Set the compiler home when the installation is a JDK.
    pub jdk_home: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            path: true,
            jdk_home: true,
        }
    }
}

/// Independently selectable Windows user variables.
#[derive(Clone, Copy, Debug)]
pub struct Variables {
    /// Set the Java runtime home.
    pub java_home: bool,
    /// Prepend the selected bin directory to user PATH.
    pub path: bool,
    /// Set the compiler home only for a JDK.
    pub jdk_home: bool,
}

impl From<Options> for Variables {
    fn from(options: Options) -> Self {
        Self {
            java_home: true,
            path: options.path,
            jdk_home: options.jdk_home,
        }
    }
}

impl Default for Variables {
    fn default() -> Self {
        Options::default().into()
    }
}

/// Read the user settings and preview a selection or restore (no home).
///
/// # Errors
/// Returns an error for invalid installations, missing or stale backups and registry errors.
pub fn preview(home: Option<&Path>, options: Options) -> io::Result<Preview> {
    preview_variables(home, options.into())
}

/// Preview explicit variable choices, or restore the previous snapshot without a home.
///
/// # Errors
/// Returns an error for invalid installations, missing or stale backups and registry errors.
pub fn preview_variables(home: Option<&Path>, options: Variables) -> io::Result<Preview> {
    let key = HKCU.open_subkey("Environment")?;
    let backup = match HKCU.open_subkey(BACKUP_KEY) {
        Ok(key) => Some(key),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    plan(&key, backup.as_ref(), home, options)
}

impl Preview {
    /// Consume a read-only preview for CLI output.
    #[must_use]
    pub fn into_plan(self) -> Plan {
        self.plan
    }

    /// True if applying this preview would change user variables.
    #[must_use]
    pub fn changes(&self) -> bool {
        self.plan.before != self.plan.after
    }

    /// Names written by this plan, including changes to the registry value type.
    #[must_use]
    pub fn changed_variables(&self) -> Vec<&'static str> {
        let before = &self.plan.before;
        let after = &self.plan.after;
        [
            ("JAVA_HOME", before.java_home != after.java_home),
            ("JDK_HOME", before.jdk_home != after.jdk_home),
            ("PATH", before.path != after.path),
        ]
        .into_iter()
        .filter_map(|(name, changed)| changed.then_some(name))
        .collect()
    }

    /// True for a runtime without a compiler. Its selection preserves `JDK_HOME`.
    #[must_use]
    pub fn is_jre(&self) -> bool {
        self.target.as_ref().is_some_and(|t| !t.jdk)
    }

    /// User variables before and after. Limit PATH to its leading entry and count.
    #[must_use]
    pub fn rows(&self) -> [(&'static str, String, String); 3] {
        let before = &self.plan.before;
        let after = &self.plan.after;
        [
            (
                "JAVA_HOME",
                display(before.java_home.as_ref()).into(),
                display(after.java_home.as_ref()).into(),
            ),
            (
                "JDK_HOME",
                display(before.jdk_home.as_ref()).into(),
                display(after.jdk_home.as_ref()).into(),
            ),
            (
                "PATH",
                path_summary(before.path.as_ref()),
                path_summary(after.path.as_ref()),
            ),
        ]
    }
}

fn path_summary(path: Option<&Value>) -> String {
    path.map_or_else(
        || "—".to_owned(),
        |value| {
            let first = value.text.split(';').next().unwrap_or_default();
            let count = value.text.split(';').filter(|s| !s.is_empty()).count();
            text::total(
                if first.is_empty() {
                    text::empty()
                } else {
                    first
                },
                count,
            )
        },
    )
}

#[cfg(test)]
mod tests;
