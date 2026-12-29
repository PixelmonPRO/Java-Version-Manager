use crate::i18n::text;
use crate::{Environment, Installation, Inventory, default_inventory, scan};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

/// Scan configured roots or the default Windows inventory.
///
/// # Errors
/// Returns errors reading explicit roots, configuration or environment.
pub fn discover(roots: &[PathBuf], config: Option<&Path>) -> io::Result<Inventory> {
    if roots.is_empty() && config.is_none() {
        Ok(default_inventory(&Environment::capture()?))
    } else {
        scan(roots, config)
    }
}

/// Select one installation by path, directory name, version or one-based #N.
///
/// # Errors
/// Rejects invalid, missing and ambiguous selections.
pub fn select(
    selector: &str,
    roots: &[PathBuf],
    config: Option<&Path>,
) -> io::Result<Installation> {
    select_with(selector, roots, config, &[])
}

fn select_with(
    selector: &str,
    roots: &[PathBuf],
    config: Option<&Path>,
    additional: &[PathBuf],
) -> io::Result<Installation> {
    if selector.is_empty() || selector.contains([';', '\n', '\r', '\0']) {
        return Err(io::Error::other(text::invalid_id()));
    }
    let path = Path::new(selector);
    let home = if path.is_absolute() || selector.contains(['/', '\\']) {
        let absolute = std::path::absolute(path)?;
        if !absolute.join("bin/java.exe").is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                text::java_missing(),
            ));
        }
        Some(absolute)
    } else {
        None
    };
    let inventory = if let Some(home) = &home
        && roots.is_empty()
        && config.is_none()
    {
        scan(std::slice::from_ref(home), None)?
    } else if !additional.is_empty() {
        Inventory::discover(&Environment::capture()?, additional)
    } else {
        discover(roots, config)?
    };
    let target = home.as_deref().map(Path::canonicalize).transpose()?;
    let mut entries = inventory.installations.into_iter();
    let mut selected = if let Some(index) = selector.strip_prefix('#') {
        index
            .parse::<usize>()
            .ok()
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| entries.nth(i))
    } else {
        let mut matches = entries.filter(|item| {
            if let Some(target) = &target {
                return item.home.canonicalize().is_ok_and(|path| path == *target);
            }
            item.home.file_name().is_some_and(|name| {
                name == selector
                    || (cfg!(windows)
                        && name
                            .to_str()
                            .is_some_and(|s| s.to_lowercase() == selector.to_lowercase())
                        && item.home.canonicalize().is_ok_and(|path| {
                            item.home
                                .with_file_name(selector)
                                .canonicalize()
                                .is_ok_and(|other| other == path)
                        }))
            }) || item.version.as_deref().is_some_and(|v| {
                let normalized = v.strip_prefix("1.").unwrap_or(v);
                v == selector || normalized.split(['.', '-', '_', '+']).next() == Some(selector)
            })
        });
        let first = matches.next();
        if matches.next().is_some() {
            return Err(io::Error::other(text::ambiguous()));
        }
        first
    }
    .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, text::no_match()))?;
    selected.home = std::path::absolute(&selected.home)?;
    if selected
        .home
        .to_str()
        .is_none_or(|s| s.contains([';', '\r', '\n']))
    {
        return Err(io::Error::other(text::bad_home()));
    }
    Ok(selected)
}

/// Resolve a project's local .java-version file without executing Java.
///
/// # Errors
/// Rejects unreadable files, relative paths and ambiguous selectors.
pub fn resolve(
    project: &Path,
    roots: &[PathBuf],
    config: Option<&Path>,
) -> io::Result<Installation> {
    select(&project_selector(project)?, roots, config)
}

/// Resolve a pin against default discovery sources plus the desktop search folders.
///
/// # Errors
/// Rejects invalid pins, unavailable environments and ambiguous matches.
pub fn resolve_with_folders(project: &Path, additional: &[PathBuf]) -> io::Result<Installation> {
    select_with(&project_selector(project)?, &[], None, additional)
}

fn project_selector(project: &Path) -> io::Result<String> {
    let file = project.join(".java-version");
    let value = crate::read_metadata(&file)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", file.display())))?;
    let selector = value.trim_start_matches('\u{feff}').trim();
    if selector.starts_with(['#', '\\'])
        || (cfg!(windows) && selector.starts_with('/'))
        || (!Path::new(selector).is_absolute() && selector.contains(['\\', '/']))
    {
        return Err(io::Error::other(text::invalid_pin()));
    }
    Ok(selector.to_owned())
}

/// Atomically publish a local project pin. Existing pins require explicit replacement.
///
/// # Errors
/// Returns an error for invalid Java homes, existing pins or filesystem failures.
pub fn pin(project: &Path, home: &Path, force: bool) -> io::Result<()> {
    let home = std::path::absolute(home)?;
    let root = crate::package_root(&home)?;
    let _guard = root.as_deref().map(crate::lock_package).transpose()?;
    if !home.join("bin/java.exe").is_file()
        || crate::package_root(&home)? != root
        || home
            .to_str()
            .is_none_or(|s| s.starts_with('\\') || s.contains([';', '\r', '\n']))
    {
        return Err(io::Error::other(text::invalid_local_path()));
    }
    let target = project.join(".java-version");
    let mut temp = NamedTempFile::new_in(project)?;
    writeln!(temp, "{}", home.display())?;
    temp.as_file().sync_all()?;
    if force {
        temp.persist(target)?;
    } else {
        temp.persist_noclobber(target)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn desktop_pins_include_extra_folders_and_preserve_ambiguity() -> io::Result<()> {
        let fixture = tempfile::tempdir()?;
        let project = fixture.path();
        let first = project.join("first");
        let second = project.join("second");
        for home in [&first, &second] {
            fs::create_dir_all(home.join("bin"))?;
            fs::write(home.join("bin/java.exe"), [])?;
            fs::write(home.join("release"), "JAVA_VERSION=731902.0.1")?;
        }
        fs::write(project.join(".java-version"), "731902")?;
        let extra = std::slice::from_ref(&first);
        assert_eq!(resolve_with_folders(project, extra)?.home, first);
        let both = [first.clone(), second.clone()];
        let Err(ambiguity) = resolve_with_folders(project, &both) else {
            return Err(io::Error::other("Expected ambiguous version"));
        };
        assert!(ambiguity.to_string().contains("несколько установок"));
        assert_eq!(resolve(project, extra, None)?.home, first);

        pin(project, &second, true)?;
        assert_eq!(resolve_with_folders(project, extra)?.home, second);
        assert!(resolve(project, extra, None).is_err());
        Ok(())
    }

    #[test]
    fn oversized_project_pin_and_legacy_config_report_file_and_limit() -> io::Result<()> {
        let fixture = tempfile::tempdir()?;
        let project = fixture.path();
        let config = project.join("config.json");
        let oversized = vec![b' '; 1_048_577];
        fs::write(project.join(".java-version"), &oversized)?;
        fs::write(&config, oversized)?;
        for (name, error) in [
            (".java-version", resolve_with_folders(project, &[]).err()),
            ("config.json", scan(&[], Some(&config)).err()),
        ] {
            let error = error.ok_or_else(|| io::Error::other("Expected size error"))?;
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
            assert!(error.to_string().contains(name));
            assert!(error.to_string().contains("1 МиБ"));
        }
        Ok(())
    }
}
