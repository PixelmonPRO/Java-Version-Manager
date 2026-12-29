use super::*;
use crate::Selection;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Write, os::windows::fs::OpenOptionsExt};
use zip::{ZipWriter, write::SimpleFileOptions};

fn launcher() -> io::Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("SystemRoot").ok_or_else(|| Error::other("SystemRoot"))?)
            .join("System32/where.exe"),
    )
}
fn fixture(root: &Path, id: &str, vendor: &str) -> io::Result<()> {
    let home = root.join(id);
    fs::create_dir_all(home.join("bin"))?;
    fs::copy(launcher()?, home.join("bin/java.exe"))?;
    fs::write(
        home.join("release"),
        "\u{feff}JAVA_RUNTIME_VERSION=21.0.9+1-LTS\nJAVA_VERSION=21.0.9",
    )?;
    let info = Receipt {
        id: id.into(),
        imported_from: None,
        selection: Selection::windows(vendor, 21, "jre", false)?,
        version: Some("21.0.9".into()),
        sha256: "ab".repeat(32),
        payload_sha256: None,
    };
    serde_json::to_writer(File::create_new(home.join(MARKER))?, &info)?;
    Ok(())
}

#[test]
fn local_scan_skips_unmanaged_and_keeps_pro_without_writes() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fixture(root, "custom", "pro-java")?;
    fs::create_dir(root.join("unmanaged"))?;
    fs::create_dir(root.join("damaged"))?;
    fs::write(root.join("damaged").join(MARKER), "invalid")?;
    let results = scan(root)?;
    assert_eq!(results.len(), 2);
    assert!(results.iter().any(Result::is_err));
    let local = results
        .into_iter()
        .find_map(Result::ok)
        .ok_or_else(|| Error::other("custom missing"))?;
    assert_eq!(local.id(), "custom");
    assert_eq!(local.version(), "21.0.9+1-LTS");
    assert!(!local.online());
    assert!(local.check()?.is_none());
    assert!(!root.join(".packages.lock").exists());
    assert_eq!(fs::read_dir(root)?.count(), 3);
    Ok(())
}

fn first(root: &Path) -> io::Result<ManagedJava> {
    scan(root)?
        .pop()
        .ok_or_else(|| Error::other("fixture missing"))?
}

#[test]
fn network_plan_requires_newer_runtime_even_when_archive_matches_target() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    fixture(temp.path(), "test", "temurin")?;
    let installed = first(temp.path())?;
    let stage = tempfile::tempdir()?;
    for (java, runtime, allowed) in [
        ("21.0.8", "21.0.8+99", false),
        ("21.0.9", "21.0.9+1", false),
        ("21.0.9", "21.0.9+2", true),
    ] {
        fs::write(
            stage.path().join("release"),
            format!("JAVA_VERSION={java}\nJAVA_RUNTIME_VERSION={runtime}"),
        )?;
        let plan = UpdatePlan {
            installed: installed.clone(),
            version: runtime.into(),
            url: "https://example.invalid/new.zip".into(),
            checksum: "cd".repeat(32),
        };
        assert_eq!(
            plan.verify_archive(stage.path(), java).is_ok(),
            allowed,
            "{runtime}"
        );
    }
    Ok(())
}

#[test]
fn excessive_release_is_rejected_by_both_readers() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    fixture(temp.path(), "test", "temurin")?;
    let java = first(temp.path())?;
    let path = java.path();
    let mut content = fs::read(path.join("release"))?;
    content.extend_from_slice(b"\n#");
    content.resize(1_048_576, b'x');
    fs::write(path.join("release"), &content)?;
    assert_eq!(java.current.info.selection.validate_home(&path)?, "21.0.9");
    assert_eq!(runtime(&path, "21.0.9")?, "21.0.9+1-LTS");
    content.push(b'x');
    fs::write(path.join("release"), content)?;
    assert!(java.current.info.selection.validate_home(&path).is_err());
    assert!(runtime(&path, "21.0.9").is_err());
    Ok(())
}

fn update_archive(root: &Path) -> io::Result<(PathBuf, String)> {
    let archive = root.join("new.zip");
    let mut writer = ZipWriter::new(File::create_new(&archive)?);
    writer.start_file("bin/java.exe", SimpleFileOptions::default())?;
    writer.write_all(&fs::read(launcher()?)?)?;
    writer.start_file("release", SimpleFileOptions::default())?;
    writer.write_all(b"JAVA_VERSION=21.0.10\nJAVA_RUNTIME_VERSION=21.0.10+2-LTS")?;
    writer.finish()?;
    let digest = format!("{:x}", Sha256::digest(fs::read(&archive)?));
    Ok((archive, digest))
}

#[test]
fn verified_update_rejects_wrong_build_stale_receipts_and_damaged_backup() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fixture(root, "test", "temurin")?;
    let java = first(root)?;
    let (archive, digest) = update_archive(root)?;
    let mut plan = UpdatePlan {
        installed: java.clone(),
        version: "21.0.10+1".into(),
        url: "https://example.invalid/".into(),
        checksum: digest.clone(),
    };
    let deploy = |progress| Deployment {
        target: java.target(),
        selection: java.current.info.selection.clone(),
        archive: Some(archive.clone()),
        sha256: Some(digest.clone()),
        approved: None,
        progress,
    };
    assert!(!root.join(".packages.lock").exists());
    assert!(deploy(None).deploy_checked(true, Some(&plan)).is_err());
    assert_eq!(first(root)?, java);
    plan.version = "21.0.10+2".into();
    let guard = super::super::lock(root)?;
    assert!(deploy(None).deploy_checked(true, Some(&plan)).is_err());
    drop(guard);
    let progress = InstallProgress::default();
    deploy(Some(progress.clone())).deploy_checked(true, Some(&plan))?;
    assert_eq!(progress.stage(), crate::InstallStage::Install);
    assert_eq!(first(root)?.version(), "21.0.10+2-LTS");
    assert!(
        plan.install_with_progress(InstallProgress::default())
            .is_err_and(|e| e.to_string() == text::install_changed())
    );
    let updated = first(root)?;
    let previous = root.join(".test.previous/release");
    let saved = fs::read(&previous)?;
    fs::write(&previous, "JAVA_VERSION=21.0.1")?;
    assert!(updated.clone().rollback().is_err());
    assert!(fs::read_to_string(root.join("test/release"))?.contains("21.0.10"));
    fs::write(previous, saved)?;
    updated.rollback()?;
    assert_eq!(first(root)?, java);
    Ok(())
}

#[test]
fn receipt_payload_hash_is_optional_but_explicit_values_must_be_sha256() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fixture(root, "test", "temurin")?;
    let marker = root.join("test").join(MARKER);
    let legacy = first(root)?;
    assert!(legacy.current.info.payload_sha256.is_none());
    let mut record: serde_json::Value = serde_json::from_slice(&fs::read(&marker)?)?;
    assert!(record.get("payload_sha256").is_none());
    let fields = record
        .as_object_mut()
        .ok_or_else(|| Error::other("receipt object"))?;
    for bad in [
        serde_json::Value::Null,
        serde_json::json!(""),
        serde_json::json!("ff"),
        serde_json::json!("z".repeat(64)),
        serde_json::json!(false),
    ] {
        fields.insert("payload_sha256".into(), bad);
        fs::write(&marker, serde_json::to_vec(fields)?)?;
        assert!(first(root).is_err());
    }
    let valid = "Ab".repeat(32);
    fields.insert("payload_sha256".into(), serde_json::json!(valid));
    fs::write(&marker, serde_json::to_vec(fields)?)?;
    assert_eq!(first(root)?.current.info.payload_sha256, Some(valid));
    Ok(())
}

#[test]
fn update_and_rollback_reject_payload_only_changes_to_either_receipt() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fixture(root, "test", "temurin")?;
    fs::rename(root.join("test"), root.join(".test.previous"))?;
    fixture(root, "test", "temurin")?;
    let current = root.join("test").join(MARKER);
    let previous = root.join(".test.previous").join(MARKER);
    let mut receipt = first(root)?.current.info;
    receipt.payload_sha256 = Some("ab".repeat(32));
    let original = serde_json::to_vec(&receipt)?;
    for path in [&current, &previous] {
        fs::write(path, &original)?;
    }
    let approved = first(root)?;
    let plan = UpdatePlan {
        installed: approved.clone(),
        version: "21.0.10+2".into(),
        url: "https://example.invalid/".into(),
        checksum: "cd".repeat(32),
    };
    let paths = approved.target().paths()?;
    plan.verify(&paths)?;
    drop(paths);
    receipt.payload_sha256 = Some("ef".repeat(32));
    let changed = serde_json::to_vec(&receipt)?;
    let reformatted = [original.as_slice(), b"\n"].concat();
    for path in [&current, &previous] {
        for replacement in [&changed, &reformatted] {
            fs::write(path, replacement)?;
            let before = first(root)?;
            let paths = approved.target().paths()?;
            assert!(
                plan.verify(&paths)
                    .is_err_and(|e| e.to_string() == text::install_changed())
            );
            drop(paths);
            assert!(
                approved
                    .clone()
                    .rollback()
                    .is_err_and(|e| e.to_string() == text::install_changed())
            );
            assert_eq!(first(root)?, before);
            fs::write(path, &original)?;
        }
    }
    assert_eq!(first(root)?, approved);
    Ok(())
}

fn protected_fixture(root: &Path, tag: &str) -> io::Result<()> {
    fixture(root, "test", "temurin")?;
    let home = root.join("test");
    fs::create_dir_all(home.join("lib"))?;
    fs::create_dir_all(home.join("bin/server"))?;
    fs::write(home.join("lib/modules"), tag)?;
    fs::write(home.join("bin/server/jvm.dll"), tag)?;
    let mut info = first(root)?.current.info;
    info.payload_sha256 = Some(super::super::storage::payload_digest(&home)?.to_ascii_uppercase());
    fs::write(home.join(MARKER), serde_json::to_vec(&info)?)?;
    Ok(())
}

#[test]
fn damaged_payload_blocks_update_and_rollback_before_either_copy_moves() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let home = root.join("test");
    let previous = root.join(".test.previous");
    protected_fixture(root, "old")?;
    fs::rename(&home, &previous)?;
    protected_fixture(root, "new")?;
    // Enumeration must still work when an unrelated payload file cannot be read.
    let locked = File::options()
        .read(true)
        .share_mode(0)
        .open(previous.join("lib/modules"))?;
    assert!(super::super::storage::payload_digest(&previous).is_err());
    let approved = first(root)?;
    drop(locked);
    let (archive, digest) = update_archive(root)?;
    let deploy = || Deployment {
        target: approved.target(),
        selection: approved.current.info.selection.clone(),
        archive: Some(archive.clone()),
        sha256: Some(digest.clone()),
        approved: None,
        progress: None,
    };
    let plan = UpdatePlan {
        installed: approved.clone(),
        version: "21.0.10+2".into(),
        url: "https://example.invalid/".into(),
        checksum: digest.clone(),
    };
    let snapshots = || -> io::Result<_> {
        Ok((
            first(root)?,
            super::super::storage::payload_digest(&home)?,
            super::super::storage::payload_digest(&previous)?,
        ))
    };
    for dir in [&previous, &home] {
        for file in ["lib/modules", "bin/server/jvm.dll"] {
            let path = dir.join(file);
            let saved = fs::read(&path)?;
            if file == "lib/modules" {
                fs::remove_file(&path)?;
            } else {
                fs::write(&path, "bad")?;
            }
            let before = snapshots()?;
            assert_eq!(before.0, approved);
            assert!(approved.clone().rollback().is_err());
            assert!(approved.target().transfer(Transfer::Rollback).is_err());
            assert!(deploy().deploy_checked(true, Some(&plan)).is_err());
            assert!(deploy().deploy(true).is_err());
            assert_eq!(snapshots()?, before);
            assert_eq!(fs::read_dir(root)?.count(), 4);
            fs::write(path, saved)?;
        }
    }
    deploy().deploy_checked(true, Some(&plan))?;
    let updated = first(root)?;
    assert_eq!(updated.version(), "21.0.10+2-LTS");
    updated.rollback()?;
    assert_eq!(fs::read(home.join("lib/modules"))?, b"new");
    Ok(())
}
