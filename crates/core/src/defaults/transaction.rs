use super::{BACKUP, BACKUP_KEY, Backup, Environment, Plan, Preview, RESTORED_PATH, plan};
use crate::i18n::text;
use std::io;
use winreg::{
    HKCU, RegKey,
    enums::{KEY_READ, KEY_SET_VALUE, REG_EXPAND_SZ},
    transaction::Transaction,
    types::ToRegValue,
};

impl Environment {
    pub(super) fn write_changes(&self, key: &RegKey, before: &Self) -> io::Result<()> {
        for (name, value, old) in [
            ("JAVA_HOME", &self.java_home, &before.java_home),
            ("JDK_HOME", &self.jdk_home, &before.jdk_home),
            ("Path", &self.path, &before.path),
        ] {
            if old == value {
                continue;
            }
            if let Some(v) = value {
                let mut raw = v.text.to_reg_value();
                if v.expand {
                    raw.vtype = REG_EXPAND_SZ;
                }
                key.set_raw_value(name, &raw)?;
            } else if let Err(e) = key.delete_value(name)
                && e.kind() != io::ErrorKind::NotFound
            {
                return Err(e);
            }
        }
        Ok(())
    }
}

pub(super) fn apply(
    key: &RegKey,
    backup: &RegKey,
    preview: &Preview,
) -> io::Result<(Plan, Vec<std::fs::File>)> {
    let guards = preview
        .roots
        .iter()
        .map(|path| crate::lock_package(path))
        .collect::<io::Result<Vec<_>>>()?;
    let current = plan(
        key,
        Some(backup),
        preview.target.as_ref().map(|t| t.home.as_path()),
        preview.options,
    )?;
    if current.plan != preview.plan
        || current.roots != preview.roots
        || current.target != preview.target
        || current.managed != preview.managed
        || current.previous_prefix != preview.previous_prefix
    {
        return Err(io::Error::other(text::preview_stale()));
    }
    let mut result = current.plan;
    if current.target.is_some() {
        if result.before == result.after {
            return Ok((result, guards));
        }
        let snapshot = Backup {
            plan: result,
            managed: current.managed,
            previous_prefix: current.previous_prefix,
        };
        backup.set_value(
            BACKUP,
            &serde_json::to_string(&snapshot).map_err(io::Error::other)?,
        )?;
        result = snapshot.plan;
    } else {
        backup.delete_value(BACKUP)?;
    }
    if current.target.is_none()
        && let Some(source) = &preview.managed
    {
        backup.set_value(
            RESTORED_PATH,
            &serde_json::to_string(source).map_err(io::Error::other)?,
        )?;
    } else if let Err(e) = backup.delete_value(RESTORED_PATH)
        && e.kind() != io::ErrorKind::NotFound
    {
        return Err(e);
    }
    result.after.write_changes(key, &result.before)?;
    result.applied = true;
    Ok((result, guards))
}

impl Preview {
    /// Recheck this preview and atomically commit the settings and backup.
    ///
    /// # Errors
    /// Refuses stale previews and propagates registry and transaction errors.
    pub fn commit(&self) -> io::Result<Plan> {
        let transaction = Transaction::new()?;
        let (result, guards) = {
            let key = HKCU.open_subkey_transacted_with_flags(
                "Environment",
                &transaction,
                KEY_READ | KEY_SET_VALUE,
            )?;
            let (backup, _) = HKCU.create_subkey_transacted(BACKUP_KEY, &transaction)?;
            apply(&key, &backup, self)?
        };
        transaction.commit()?;
        drop(guards);
        Ok(result)
    }
}
