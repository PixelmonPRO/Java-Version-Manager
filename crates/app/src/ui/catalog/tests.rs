use super::{Catalog, Status};

#[test]
fn cancel_keeps_the_choice_and_never_interrupts_an_installation() {
    let mut catalog = Catalog::default();
    catalog.change("j");
    let selection = catalog.choice;
    catalog.status = Status::Busy(None);
    catalog.cancel_lookup();
    assert_eq!(catalog.choice, selection);
    assert!(!catalog.has_plan());
    catalog.status = Status::Busy(Some(java_manager_packages::InstallProgress::default()));
    catalog.cancel_lookup();
    assert!(matches!(catalog.status, Status::Busy(Some(_))));
}

#[test]
fn keyboard_choices_wrap_in_both_layouts_and_lock_during_installation() {
    let mut catalog = Catalog::default();
    catalog.change("left");
    assert_eq!(catalog.choice.vendor, "graalvm-ce");
    catalog.change("right");
    assert_eq!(catalog.choice.vendor, "temurin");
    for key in ["down", "down", "down", "о", "ч"] {
        catalog.change(key);
    }
    assert_eq!(catalog.choice.version, 8);
    assert_eq!(catalog.choice.kind, "jre");
    assert!(catalog.choice.fx);
    catalog.status = Status::Busy(Some(java_manager_packages::InstallProgress::default()));
    for key in ["right", "up", "j", "x"] {
        catalog.change(key);
    }
    assert_eq!(catalog.choice.vendor, "temurin");
    assert_eq!(catalog.choice.version, 8);
    assert_eq!(catalog.choice.kind, "jre");
    assert!(catalog.choice.fx);
    assert!(matches!(catalog.status, Status::Busy(_)));
}

#[test]
fn installed_link_requires_fresh_scan_of_the_same_directory() -> std::io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("jdk");
    std::fs::create_dir(&path)?;
    let installed = Status::installed(path.clone());
    let key = path.canonicalize()?;
    let mut keys = std::collections::HashMap::from([(path.clone(), key.clone())]);
    assert_eq!(installed.target(false, Some(&keys)), Some(&path));
    assert_eq!(installed.target(true, Some(&keys)), None);
    assert_eq!(installed.target(false, None), None);
    keys.clear();
    assert_eq!(installed.target(false, Some(&keys)), None);
    let alias = tmp.path().join("alias");
    keys.insert(alias.clone(), key);
    assert_eq!(installed.target(false, Some(&keys)), Some(&alias));
    keys.insert(path, tmp.path().canonicalize()?);
    assert_eq!(installed.target(false, Some(&keys)), None);
    let mut catalog = Catalog {
        status: installed,
        ..Catalog::default()
    };
    catalog.change("down");
    assert!(matches!(catalog.status, Status::Idle));
    Ok(())
}

#[test]
fn f5_recovers_missing_key_only_for_the_exact_installation() -> std::io::Result<()> {
    let tmp = tempfile::tempdir()?;
    // TEMP can contain a Windows short name. Only the final directory is missing.
    let root = tmp.path().canonicalize()?;
    let path = root.join("jdks").join("temurin-jdk-21");
    let installed = Status::installed(path.clone());
    assert!(matches!(installed, Status::Installed { key: None, .. }));

    let other = root.join("other").join("temurin-jdk-21");
    std::fs::create_dir_all(&other)?;
    let mut keys = std::collections::HashMap::from([(other.clone(), other.canonicalize()?)]);
    assert_eq!(installed.target(false, Some(&keys)), None);

    std::fs::create_dir_all(&path)?;
    let actual = path.canonicalize()?;
    keys.insert(path.clone(), actual.clone());
    assert_eq!(installed.target(true, Some(&keys)), None);
    assert_eq!(installed.target(false, None), None);
    assert_eq!(installed.target(false, Some(&keys)), Some(&path));

    keys.insert(path, other.canonicalize()?);
    keys.insert(root.join("alias"), actual);
    assert_eq!(installed.target(false, Some(&keys)), None);
    keys.clear();
    assert_eq!(installed.target(false, Some(&keys)), None);
    Ok(())
}

#[test]
fn stale_click_cannot_change_choices_while_busy() {
    let mut catalog = Catalog::default();
    let original = catalog.choice;
    let next = super::Choice {
        fx: !original.fx,
        ..original
    };
    catalog.status = Status::Busy(None);
    catalog.choose(next);
    assert!(matches!(catalog.status, Status::Busy(None)));
    assert_eq!(catalog.choice, original);
    catalog.status = Status::Idle;
    catalog.choose(next);
    assert_eq!(catalog.choice, next);
}

#[cfg(windows)]
#[test]
fn missing_key_accepts_only_matching_drive_or_unc_share() {
    use std::path::Path;
    let local = Path::new(r"C:\Java\jdk");
    let network = Path::new(r"\\host\share\Java\jdk");
    assert!(super::same_destination(
        local,
        Path::new(r"\\?\C:\Java\jdk")
    ));
    assert!(super::same_destination(
        network,
        Path::new(r"\\?\UNC\host\share\Java\jdk")
    ));
    assert!(!super::same_destination(
        local,
        Path::new(r"\\?\D:\Java\jdk")
    ));
    assert!(!super::same_destination(
        network,
        Path::new(r"\\?\UNC\host\other\Java\jdk")
    ));
    assert!(!super::same_destination(
        network,
        Path::new(r"\\?\UNC\other\share\Java\jdk")
    ));
}
#[test]
fn known_key_cannot_be_replaced_by_a_matching_display_path() -> std::io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().canonicalize()?.join("jdk");
    let key = tmp.path().canonicalize()?.join("original");
    let installed = Status::Installed {
        path: path.clone(),
        key: Some(key.clone()),
    };
    let keys =
        std::collections::HashMap::from([(path.clone(), path), (tmp.path().join("alias"), key)]);
    assert_eq!(installed.target(false, Some(&keys)), None);
    Ok(())
}
