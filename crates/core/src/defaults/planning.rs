use super::{
    BACKUP, Backup, Environment, MACHINE, ManagedPath, Plan, Preview, RESTORED_PATH, Target, Value,
    Variables, paths,
};
use crate::i18n::text;
use std::{
    io,
    path::{Path, PathBuf},
};
use winreg::{HKLM, RegKey};

impl Environment {
    fn select(&self, home: &str, options: Variables) -> io::Result<Self> {
        if home.contains(['%', ';', '\n', '\r', '"', '\0']) {
            return Err(io::Error::other(text::bad_path_char()));
        }
        let variable = || {
            Some(Value {
                text: home.to_owned(),
                expand: false,
            })
        };
        let mut text = Path::new(home).join("bin").display().to_string();
        if let Some(path) = &self.path {
            let bin = text.to_ascii_lowercase();
            for entry in path.text.split(';').filter(|entry| {
                let literal = entry
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .unwrap_or(entry);
                Path::new(&literal.to_ascii_lowercase()) != Path::new(&bin)
            }) {
                text.push(';');
                text.push_str(entry);
            }
        }
        if options.path && text.encode_utf16().count() >= 32767 {
            return Err(io::Error::other(text::path_limit()));
        }
        Ok(Self {
            java_home: if options.java_home {
                variable()
            } else {
                self.java_home.clone()
            },
            jdk_home: if options.jdk_home {
                variable()
            } else {
                self.jdk_home.clone()
            },
            path: if options.path {
                Some(Value {
                    text,
                    expand: self.path.as_ref().is_some_and(|v| v.expand),
                })
            } else {
                self.path.clone()
            },
        })
    }
}

impl Target {
    fn inspect(home: &Path) -> io::Result<Self> {
        let home = std::path::absolute(home)?;
        if !crate::executable(&home, "java.exe").is_file() {
            return Err(io::Error::other(text::no_bin()));
        }
        let jdk = match crate::executable(&home, "javac.exe").metadata() {
            Ok(metadata) => metadata.is_file(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(e),
        };
        Ok(Self { home, jdk })
    }
}

impl Backup {
    fn verified_path(self, current: &Environment) -> Option<ManagedPath> {
        let previous = self.plan;
        if previous.after.path != current.path {
            return None;
        }
        let source = match self.managed {
            Some(source) => source,
            None if previous.before.path != previous.after.path => ManagedPath {
                home: previous.after.java_home?.text,
                original: previous.before.path,
            },
            None => return None,
        };
        source.verified(current)
    }
}

impl ManagedPath {
    fn verified(self, current: &Environment) -> Option<Self> {
        if self.original == current.path {
            return None;
        }
        let base = Environment {
            path: self.original.clone(),
            java_home: None,
            jdk_home: None,
        };
        let expected = base.select(&self.home, Variables::default()).ok()?;
        (expected.path == current.path).then_some(self)
    }
}

fn restored_prefix(key: Option<&RegKey>, current: &Environment) -> io::Result<Option<ManagedPath>> {
    let Some(key) = key else {
        return Ok(None);
    };
    let json: String = match key.get_value(RESTORED_PATH) {
        Ok(value) => value,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(serde_json::from_str::<ManagedPath>(&json)
        .ok()
        .and_then(|path| path.verified(current)))
}

fn read_backup(backup: Option<&RegKey>) -> io::Result<Option<Backup>> {
    let Some(key) = backup else {
        return Ok(None);
    };
    let saved: String = match key.get_value(BACKUP) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    serde_json::from_str(&saved)
        .map(Some)
        .map_err(|_| io::Error::other(text::backup_damaged()))
}

fn validate_restore(
    key: &RegKey,
    saved: &Plan,
    before: &Environment,
    managed: Option<&ManagedPath>,
    roots: &mut std::collections::BTreeSet<PathBuf>,
) -> io::Result<()> {
    if saved.before.path != before.path
        && let Some(prefix) = managed
    {
        let home = Path::new(&prefix.home);
        if !home.is_absolute() || !crate::executable(home, "java.exe").is_file() {
            return Err(io::Error::other(text::missing_previous(
                "PATH",
                home.display(),
                "java.exe",
            )));
        }
        roots.extend(crate::package_root(home)?);
    }
    for (name, value, current, executable) in [
        (
            "JAVA_HOME",
            &saved.before.java_home,
            &before.java_home,
            "java.exe",
        ),
        (
            "JDK_HOME",
            &saved.before.jdk_home,
            &before.jdk_home,
            "javac.exe",
        ),
    ] {
        let Some(value) = value.as_ref().filter(|_| value != current) else {
            continue;
        };
        let machine = value
            .expand
            .then(|| HKLM.open_subkey(MACHINE))
            .transpose()?;
        let home = PathBuf::from(paths::expand_home(
            &saved.before,
            key,
            machine.as_ref(),
            value,
        )?);
        if !home.is_absolute() {
            continue;
        }
        if !crate::executable(&home, executable).is_file() {
            return Err(io::Error::other(text::missing_previous(
                name,
                home.display(),
                executable,
            )));
        }
        roots.extend(crate::package_root(&home)?);
    }
    Ok(())
}

pub(super) fn plan(
    key: &RegKey,
    backup: Option<&RegKey>,
    home: Option<&Path>,
    options: impl Into<Variables>,
) -> io::Result<Preview> {
    let options = options.into();
    let before = Environment::read(key)?;
    let target = home.map(Target::inspect).transpose()?;
    let saved = read_backup(backup)?;
    let mut managed;
    let mut previous_prefix = None;
    let mut roots = std::collections::BTreeSet::new();
    let after = if let Some(target) = &target {
        roots.extend(crate::package_root(&target.home)?);
        managed = match saved {
            Some(snapshot) => snapshot.verified_path(&before),
            None => restored_prefix(backup, &before)?,
        };
        previous_prefix = managed.as_ref().map(|source| source.home.clone());
        let mut base = before.clone();
        let home = target
            .home
            .to_str()
            .ok_or_else(|| io::Error::other(text::invalid_home()))?;
        if options.path {
            if let Some(source) = &managed {
                base.path.clone_from(&source.original);
            }
            managed = Some(ManagedPath {
                home: home.to_owned(),
                original: base.path.clone(),
            });
        }
        base.select(
            home,
            Variables {
                jdk_home: target.jdk && options.jdk_home,
                ..options
            },
        )?
    } else {
        let snapshot = saved.ok_or_else(|| io::Error::other(text::no_backup()))?;
        let saved = snapshot.plan;
        managed = snapshot
            .previous_prefix
            .zip(snapshot.managed)
            .and_then(|(home, source)| {
                ManagedPath {
                    home,
                    original: source.original,
                }
                .verified(&saved.before)
            });
        if saved.after != before {
            return Err(io::Error::other(text::backup_conflict()));
        }
        validate_restore(key, &saved, &before, managed.as_ref(), &mut roots)?;
        saved.before
    };
    Ok(Preview {
        target,
        previous_prefix,
        roots,
        options,
        managed,
        plan: Plan {
            applied: false,
            before,
            after,
        },
    })
}
