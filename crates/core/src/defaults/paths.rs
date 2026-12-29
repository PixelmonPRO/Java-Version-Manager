use super::{Environment, MACHINE, Preview, Value};
use crate::i18n::text;
use std::{io, path::PathBuf};
use winreg::{HKCU, HKLM, RegKey};

pub(super) fn persisted(user: &RegKey, machine: &RegKey) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for (key, fallback) in [(user, Some(machine)), (machine, None)] {
        let env = Environment::read(key)?;
        let scope = Scope {
            env: &env,
            key,
            fallback,
        };
        for home in [&env.java_home, &env.jdk_home].into_iter().flatten() {
            paths.push(PathBuf::from(scope.expand(home, 0)?));
        }
        if let Some(path) = &env.path {
            paths.extend(
                std::env::split_paths(&scope.expand(path, 0)?).filter(|dir| dir.is_absolute()),
            );
        }
    }
    Ok(paths)
}

impl Preview {
    /// The first Java in the machine PATH and whether it overrides the planned user Java.
    ///
    /// # Errors
    /// Returns an error when the machine settings are unreadable.
    pub fn machine_priority(&self) -> io::Result<Option<(PathBuf, bool)>> {
        let key = HKLM.open_subkey(MACHINE)?;
        self.priority_from(&key, &HKCU.open_subkey("Environment")?)
    }

    pub(super) fn priority_from(
        &self,
        machine: &RegKey,
        user: &RegKey,
    ) -> io::Result<Option<(PathBuf, bool)>> {
        let env = Environment::read(machine)?;
        let scope = Scope {
            env: &env,
            key: machine,
            fallback: None,
        };
        let Some(file) = scope.first_java()? else {
            return Ok(None);
        };
        let conflict = if let Some(target) = &self.target {
            !crate::same_file(&file, &crate::executable(&target.home, "java.exe"))
        } else {
            self.user_priority_from(user, machine)?
                .is_some_and(|(other, _)| !crate::same_file(&file, &other))
        };
        Ok(Some((file, conflict)))
    }

    /// First Java in the planned user PATH and whether it differs from the selection.
    ///
    /// # Errors
    /// Returns an error if registry references cannot be resolved.
    pub fn user_priority(&self) -> io::Result<Option<(PathBuf, bool)>> {
        self.user_priority_from(
            &HKCU.open_subkey("Environment")?,
            &HKLM.open_subkey(MACHINE)?,
        )
    }

    pub(super) fn user_priority_from(
        &self,
        user: &RegKey,
        machine: &RegKey,
    ) -> io::Result<Option<(PathBuf, bool)>> {
        // A literal managed prefix takes precedence even if a later reference is unresolved.
        if self.options.path
            && let Some(target) = &self.target
        {
            let file = crate::executable(&target.home, "java.exe");
            if file.is_file() {
                return Ok(Some((file, false)));
            }
        }
        let scope = Scope {
            env: &self.plan.after,
            key: user,
            fallback: Some(machine),
        };
        let Some(file) = scope.first_java()? else {
            return Ok(None);
        };
        let conflict = self.target.as_ref().is_some_and(|target| {
            !crate::same_file(&file, &crate::executable(&target.home, "java.exe"))
        });
        Ok(Some((file, conflict)))
    }
}

pub(super) fn expand_home(
    env: &Environment,
    key: &RegKey,
    fallback: Option<&RegKey>,
    value: &Value,
) -> io::Result<String> {
    Scope { env, key, fallback }.expand(value, 0)
}

struct Scope<'a> {
    env: &'a Environment,
    key: &'a RegKey,
    fallback: Option<&'a RegKey>,
}

impl Scope<'_> {
    fn expand(&self, value: &Value, depth: u8) -> io::Result<String> {
        if !value.expand {
            return Ok(value.text.clone());
        }
        if depth >= 8 {
            return Err(io::Error::other(text::nested_vars()));
        }
        let mut result = String::new();
        let mut rest = value.text.as_str();
        while let Some((prefix, tail)) = rest.split_once('%')
            && let Some((name, suffix)) = tail.split_once('%')
        {
            result.push_str(prefix);
            let replacement = self.resolve(name, depth.saturating_add(1))?;
            result.push_str(&replacement);
            if result.len() > 131_072 {
                return Err(io::Error::other(text::long_env()));
            }
            rest = suffix;
        }
        result.push_str(rest);
        Ok(result)
    }

    fn resolve(&self, name: &str, depth: u8) -> io::Result<String> {
        let upper = name.to_ascii_uppercase();
        let value = match upper.as_str() {
            "JAVA_HOME" => self.env.java_home.clone(),
            "JDK_HOME" => self.env.jdk_home.clone(),
            _ => Value::read(self.key, name)?,
        };
        if let Some(value) = value {
            return self.expand(&value, depth);
        }
        if let Some(machine) = self.fallback {
            let env = Environment::read(machine)?;
            return Scope {
                env: &env,
                key: machine,
                fallback: None,
            }
            .resolve(name, depth);
        }
        if matches!(
            upper.as_str(),
            "SYSTEMROOT"
                | "SYSTEMDRIVE"
                | "WINDIR"
                | "PROGRAMFILES"
                | "PROGRAMFILES(X86)"
                | "PROGRAMW6432"
                | "PROGRAMDATA"
                | "USERPROFILE"
                | "APPDATA"
                | "LOCALAPPDATA"
                | "COMMONPROGRAMFILES"
                | "COMMONPROGRAMFILES(X86)"
                | "COMMONPROGRAMW6432"
        ) && let Ok(value) = std::env::var(name)
        {
            return Ok(value);
        }
        Err(io::Error::other(text::unexpanded(name)))
    }

    fn first_java(&self) -> io::Result<Option<PathBuf>> {
        let Some(path) = &self.env.path else {
            return Ok(None);
        };
        Ok(std::env::split_paths(&self.expand(path, 0)?)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join("java.exe"))
            .find(|file| file.is_file()))
    }
}
