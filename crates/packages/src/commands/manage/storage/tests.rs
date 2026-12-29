use super::*;
use crate::commands::Vendor;
use std::os::windows::fs::OpenOptionsExt;

fn fixture(path: &Path) -> io::Result<PathBuf> {
    let source = path.join("legacy");
    fs::create_dir_all(source.join("bin"))?;
    let windows = std::env::var_os("SystemRoot").ok_or_else(|| Error::other("SystemRoot"))?;
    fs::copy(
        Path::new(&windows).join("System32/where.exe"),
        source.join("bin/java.exe"),
    )?;
    fs::write(source.join("release"), "JAVA_VERSION=21.0.2")?;
    fs::write(source.join(".jvm_meta.json"), r#"{"providerName":"Zulu"}"#)?;
    Ok(source)
}

#[test]
fn windows_integration_offline_copy_preserves_original() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let source = fixture(dir.path())?;
    let root = dir.path().join("managed");
    let plan = StoragePlan::read(&source, &root)?;
    assert_eq!(plan.action(), StorageAction::Import);
    let home = plan.destination().to_owned();
    let digest = plan.digest().to_owned();
    assert!(!root.exists());
    plan.apply(|_| Err(Error::other("unexpected removal")))?;
    let id = managed_id(&home, &root).ok_or_else(|| Error::other("Missing receipt"))?;
    let info = receipt(&home, &id)?;
    assert_eq!(info.imported_from.as_ref(), Some(&source));
    assert_eq!(info.sha256, digest);
    let paths = Target {
        id: id.clone(),
        root: Some(root.clone()),
        apply: false,
    }
    .paths()?;
    let java = updates::ManagedJava::read(&paths, &id)?;
    assert!(!java.online());
    assert!(java.check()?.is_none());
    assert!(StoragePlan::read(&source, &root).is_err());
    let remove = StoragePlan::read(&home, &root)?;
    assert_eq!(remove.action(), StorageAction::Remove);
    remove.apply(|_| Ok(()))?;
    assert!(!home.exists());
    assert!(StoragePlan::read(&source, &root).is_err());
    let restore = trash(&root)?
        .pop()
        .ok_or_else(|| Error::other("missing trash"))??;
    assert_eq!(restore.action(), StorageAction::Restore);
    restore.apply(|_| Err(Error::other("unexpected removal")))?;
    assert!(trash(&root)?.is_empty());
    assert!(!source.join(MARKER).exists());
    for file in ["bin/java.exe", "release", ".jvm_meta.json"] {
        assert_eq!(fs::read(home.join(file))?, fs::read(source.join(file))?);
    }
    Ok(())
}

#[test]
fn changed_copy_conflicts_recursion_and_invalid_executables_fail_closed() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let source = fixture(dir.path())?;
    let root = dir.path().join("managed");
    let nested = source.join("nested/java");
    assert!(StoragePlan::read(&source, &nested).is_err());
    assert!(!nested.exists());
    let plan = StoragePlan::read(&source, &root)?;
    let destination = plan.destination().to_owned();
    fs::write(source.join(".jvm_meta.json"), "changed")?;
    assert!(plan.apply(|_| Ok(())).is_err());
    assert!(!destination.exists());
    assert!(StoragePlan::read(&source, &root).is_err());
    fs::write(source.join(".jvm_meta.json"), r#"{"providerName":"Zulu"}"#)?;
    let plan = StoragePlan::read(&source, &root)?;
    fs::create_dir(plan.destination())?;
    let mine = plan.destination().join("mine");
    fs::write(&mine, "kept")?;
    assert!(plan.apply(|_| Ok(())).is_err());
    assert_eq!(fs::read_to_string(mine)?, "kept");
    fs::write(source.join("bin/java.exe"), "broken")?;
    assert!(StoragePlan::read(&source, &root).is_err());
    Ok(())
}

#[test]
fn windows_integration_removal_rechecks_references_locks_and_receipt() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let source = fixture(dir.path())?;
    let root = dir.path().join("managed");
    let plan = StoragePlan::read(&source, &root)?;
    let home = plan.destination().to_owned();
    plan.apply(|_| Ok(()))?;
    let preview = || StoragePlan::read(&home, &root);
    let refused = preview()?.apply(|_| Err(Error::other("JAVA_HOME")));
    assert!(refused.is_err_and(|e| e.to_string() == "JAVA_HOME"));
    let busy = preview()?;
    let guard = File::options()
        .read(true)
        .share_mode(1)
        .open(home.join("bin/java.exe"))?;
    assert!(busy.apply(|_| Ok(())).is_err());
    drop(guard);
    let stale = preview()?;
    fs::write(home.join(MARKER), "changed")?;
    assert!(stale.apply(|_| Ok(())).is_err());
    assert!(home.is_dir());
    assert!(trash(&root)?.is_empty());
    Ok(())
}

#[test]
fn windows_integration_metadata_only_import_revalidates_recovery() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let source = fixture(dir.path())?;
    let root = dir.path().join("managed");
    fs::remove_file(source.join("release"))?;
    let meta = "\u{feff}{\"fullVersion\":\"1.8.0_422-b05\",\"providerName\":\"Zulu\"}";
    fs::write(source.join(".jvm_meta.json"), meta)?;
    let plan = StoragePlan::read(&source, &root)?;
    assert_eq!(plan.version(), Some("1.8.0_422-b05"));
    let home = plan.destination().to_owned();
    plan.apply(|_| Ok(()))?;
    let remove = StoragePlan::read(&home, &root)?;
    assert_eq!(remove.info.selection.vendor, Vendor::Imported);
    let removed = remove.destination().join(".jvm_meta.json");
    remove.apply(|_| Ok(()))?;
    fs::write(&removed, r#"{"fullVersion":"17.0.1"}"#)?;
    assert!(trash(&root)?.pop().is_some_and(|v| v.is_err()));
    fs::write(removed, meta)?;
    trash(&root)?
        .pop()
        .ok_or_else(|| Error::other("missing trash"))??
        .apply(|_| Ok(()))?;
    for path in [&home, &source] {
        assert!(!path.join("release").exists());
        assert_eq!(fs::read_to_string(path.join(".jvm_meta.json"))?, meta);
    }
    Ok(())
}

#[test]
fn legacy_version_cannot_override_platform_launchers_or_release() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let source = fixture(dir.path())?;
    let root = dir.path().join("managed");
    let check = || StoragePlan::read(&source, &root);
    let release = source.join("release");
    let meta = source.join(".jvm_meta.json");
    fs::write(&release, "OS_ARCH=amd64")?;
    for bad in [
        "{",
        r#"{"fullVersion":"21-ea"}"#,
        r#"{"fullVersion":"21.bad"}"#,
        r#"{"fullVersion":21}"#,
    ] {
        fs::write(&meta, bad)?;
        assert!(check().is_err());
    }
    let valid = r#"{"fullVersion":"21.0.2+4"}"#;
    fs::write(&meta, format!("{valid}{}", " ".repeat(1_048_576)))?;
    assert!(check().is_err());
    fs::write(&meta, valid)?;
    assert_eq!(check()?.version(), Some("21.0.2+4"));
    for bad in [
        "OS_ARCH=aarch64",
        "JAVA_VERSION=21.bad",
        "JAVA_VERSION=17",
        "JAVA_RUNTIME_VERSION=21.0.2+5",
    ] {
        fs::write(&release, bad)?;
        assert!(check().is_err(), "{bad}");
    }
    fs::remove_file(release)?;
    fs::write(source.join("bin/java.exe"), "invalid")?;
    assert!(check().is_err());
    assert!(!root.exists());
    Ok(())
}

fn trashed(base: &Path) -> io::Result<StoragePlan> {
    let source = fixture(base)?;
    let root = base.join("managed");
    let import = StoragePlan::read(&source, &root)?;
    let home = import.destination().to_owned();
    assert!(
        StoragePlan::read(&source, &root)?
            .preview_purge(|_| Ok(()))
            .is_err()
    );
    import.apply(|_| Ok(()))?;
    assert!(
        StoragePlan::read(&home, &root)?
            .preview_purge(|_| Ok(()))
            .is_err()
    );
    StoragePlan::read(&home, &root)?.apply(|_| Ok(()))?;
    trash(&root)?
        .pop()
        .ok_or_else(|| Error::other("missing recovery copy"))?
}

#[test]
fn purge_removes_only_the_confirmed_recovery_copy() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let entry = trashed(dir.path())?;
    let paths = entry.target.paths()?;
    let root = &paths.root;
    let original = dir.path().join("legacy/bin/java.exe");
    let original_bytes = fs::read(&original)?;
    let neighbors = [
        paths.previous,
        root.join("other"),
        root.join(".other.removed"),
    ];
    for path in &neighbors {
        fs::create_dir(path)?;
        fs::write(path.join("keep"), "keep")?;
    }
    let plan = entry.preview_purge(|_| Ok(()))?;
    assert_eq!(plan.action(), StorageAction::Purge);
    assert_eq!(plan.version(), Some("21.0.2"));
    assert_eq!(plan.source(), paths.removed);
    let mut size = 0_u64;
    for file in ["bin/java.exe", "release", ".jvm_meta.json", MARKER] {
        size = size.saturating_add(fs::metadata(paths.removed.join(file))?.len());
    }
    assert_eq!(plan.purge_size(), (4, size));
    plan.apply(|home| {
        assert_eq!(home, paths.removed);
        assert!(super::super::lock(root).is_err());
        Ok(())
    })?;
    assert!(!paths.removed.exists());
    assert_eq!(fs::read(original)?, original_bytes);
    for path in neighbors {
        assert_eq!(fs::read_to_string(path.join("keep"))?, "keep");
    }
    Ok(())
}

#[test]
fn purge_rejects_busy_non_launcher_and_project_veto_before_any_unlink() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let entry = trashed(dir.path())?;
    let root = dir.path().join("managed");
    let home = entry.source().to_owned();
    let snapshot = entry.digest().to_owned();
    let preview = || {
        StoragePlan::transfer(&root, &entry.target.id, Transfer::Restore)?.preview_purge(|_| Ok(()))
    };
    let plan = preview()?;
    let busy = File::options()
        .read(true)
        .share_mode(1)
        .open(home.join("release"))?;
    assert!(preview().is_err());
    assert!(plan.apply(|_| Ok(())).is_err());
    drop(busy);
    assert!(
        preview()?
            .apply(|_| Err(Error::other("project pin")))
            .is_err()
    );
    assert!(
        entry
            .preview_purge(|_| Err(Error::other("project pin")))
            .is_err()
    );
    assert_eq!(tree::digest(&home, None)?, snapshot);
    Ok(())
}

#[test]
fn purge_rejects_new_and_changed_files_and_invalid_receipts() -> io::Result<()> {
    for file in ["mine.txt", "release", MARKER] {
        let dir = tempfile::tempdir()?;
        let entry = trashed(dir.path())?;
        let id = entry.target.id.clone();
        let root = dir.path().join("managed");
        let plan = entry.preview_purge(|_| Ok(()))?;
        let home = plan.source().to_owned();
        fs::write(home.join(file), "changed")?;
        let before = tree::digest(&home, None)?;
        assert!(plan.apply(|_| Ok(())).is_err());
        assert!(
            StoragePlan::transfer(&root, &id, Transfer::Restore)
                .and_then(|plan| plan.preview_purge(|_| Ok(())))
                .is_err()
        );
        assert_eq!(tree::digest(&home, None)?, before);
    }
    Ok(())
}

#[test]
fn purge_rejects_substituted_junction_and_keeps_external_files() -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    let dir = tempfile::tempdir()?;
    let plan = trashed(dir.path())?.preview_purge(|_| Ok(()))?;
    let home = plan.source().to_owned();
    let external = dir.path().join("legacy/bin/java.exe");
    let before = fs::read(&external)?;
    fs::rename(home.join("bin"), home.join("saved"))?;
    let result = std::process::Command::new("cmd.exe")
        .current_dir(&home)
        .args(["/D", "/C", "mklink", "/J", "bin", r"..\..\legacy\bin"])
        .creation_flags(0x0800_0000)
        .output()?;
    assert!(result.status.success(), "{result:?}");
    assert!(present(&home.join("bin")).is_err());
    assert!(plan.apply(|_| Ok(())).is_err());
    assert_eq!(fs::read(external)?, before);
    assert!(home.join(MARKER).is_file());
    assert!(home.join("saved/java.exe").is_file());
    Ok(())
}

#[test]
fn purge_supports_legacy_zip_receipts_and_checks_new_payload_hashes() -> io::Result<()> {
    for legacy in [false, true] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let home = root.join(".jdk.removed");
        fs::rename(fixture(root)?, &home)?;
        let info = Receipt {
            id: "jdk".into(),
            imported_from: None,
            selection: crate::Selection::windows("temurin", 21, "jre", false)?,
            version: Some("21.0.2".into()),
            sha256: "ab".repeat(32),
            payload_sha256: (!legacy).then(|| payload_digest(&home)).transpose()?,
        };
        if legacy {
            serde_json::to_writer(File::create_new(home.join(MARKER))?, &info)?;
        } else {
            info.write(&home)?;
        }
        let preview =
            || StoragePlan::transfer(root, "jdk", Transfer::Restore)?.preview_purge(|_| Ok(()));
        let plan = preview()?;
        let extra = home.join("personal.txt");
        fs::write(&extra, "keep")?;
        assert!(plan.apply(|_| Ok(())).is_err());
        assert_eq!(fs::read_to_string(&extra)?, "keep");
        if !legacy {
            assert!(preview().is_err());
        }
        fs::remove_file(extra)?;
        preview()?.apply(|_| Ok(()))?;
        assert!(!home.exists());
    }
    Ok(())
}

#[test]
fn purge_follows_the_checked_handle_even_when_the_original_name_is_reused() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let name = dir.path().join("original");
    let moved = dir.path().join("moved");
    fs::write(&name, "checked")?;
    // Deliberately allow rename here to reproduce a stale path deterministically.
    // Production guards also deny sharing DELETE for the entire validation.
    let handle = File::options()
        .access_mode(0x8000_0000 | 0x0001_0000)
        .share_mode(7)
        .open(&name)?;
    fs::rename(&name, &moved)?;
    fs::write(&name, "replacement")?;
    purge::delete_entry(&name, handle)?;
    assert_eq!(fs::read_to_string(name)?, "replacement");
    assert!(!moved.try_exists()?);
    Ok(())
}

#[test]
fn purge_rejects_readonly_before_deleting_any_entry() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let plan = trashed(dir.path())?.preview_purge(|_| Ok(()))?;
    let home = plan.source().to_owned();
    let path = home.join("release");
    let original = fs::metadata(&path)?.permissions();
    let mut protected = original.clone();
    protected.set_readonly(true);
    fs::set_permissions(&path, protected)?;
    let result = plan.apply(|_| Ok(()));
    assert!(result.is_err());
    assert!(fs::metadata(&path)?.permissions().readonly());
    fs::set_permissions(&path, original)?;
    assert!(home.join("bin/java.exe").is_file());
    assert!(home.join(MARKER).is_file());
    Ok(())
}

#[test]
fn catalog_after_purge_preserves_rollback_and_rechecks_alternate_name() -> io::Result<()> {
    use crate::commands::Deployment;
    use sha2::{Digest, Sha256};
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let source = fixture(root)?;
    let archive = root.join("fixture.zip");
    let mut writer = ZipWriter::new(File::create_new(&archive)?);
    for file in ["bin/java.exe", "release"] {
        writer.start_file(file, SimpleFileOptions::default())?;
        writer.write_all(&fs::read(source.join(file))?)?;
    }
    writer.finish()?;
    let hash = format!("{:x}", Sha256::digest(fs::read(&archive)?));
    let selection = crate::Selection::windows("temurin", 21, "jre", false)?;
    let deploy = |apply| Deployment {
        target: Target {
            id: "jdk".into(),
            root: Some(root.into()),
            apply,
        },
        selection: selection.clone(),
        archive: Some(archive.clone()),
        sha256: Some(hash.clone()),
        approved: None,
        progress: None,
    };
    deploy(true).deploy(false)?;
    deploy(true).deploy(true)?;
    let previous = root.join(".jdk.previous");
    let saved = tree::digest(&previous, None)?;
    assert!(deploy(false).preview().is_err());
    StoragePlan::transfer(root, "jdk", Transfer::Remove)?.apply(|_| Ok(()))?;
    assert!(deploy(false).preview().is_err());
    StoragePlan::transfer(root, "jdk", Transfer::Restore)?
        .preview_purge(|_| Ok(()))?
        .apply(|_| Ok(()))?;
    assert!(deploy(true).deploy(false).is_err());
    let plan = deploy(false).preview()?;
    let alternate = root.join("jdk-2");
    assert_eq!(plan.destination(), alternate);
    fs::create_dir(&alternate)?;
    assert!(plan.install().is_err());
    assert!(deploy(false).preview().is_err());
    fs::remove_dir(&alternate)?;
    assert_eq!(deploy(false).preview()?.install()?, alternate);
    receipt(&alternate, "jdk-2")?;
    assert_eq!(tree::digest(&previous, None)?, saved);
    deploy(true).target.transfer(Transfer::Rollback)?;
    assert_eq!(tree::digest(&root.join("jdk"), None)?, saved);
    receipt(&alternate, "jdk-2")?;
    Ok(())
}
