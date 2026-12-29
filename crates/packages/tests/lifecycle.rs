//! End-to-end command tests using only temporary fixtures.
use clap::Parser;
use java_manager_packages::{PackageCommand, run};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
    process::ExitCode,
};
use zip::{ZipWriter, write::SimpleFileOptions};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: PackageCommand,
}

fn invoke(root: &Path, args: &[&str], success: bool) -> io::Result<()> {
    let mut output = Vec::new();
    let cli = Cli::try_parse_from(
        std::iter::once("set-java")
            .chain(args.iter().copied())
            .chain([
                "--root",
                root.to_str().ok_or_else(|| io::Error::other("path"))?,
            ]),
    )
    .map_err(io::Error::other)?;
    let status = run(cli.command, true, &mut output)?;
    let report: serde_json::Value = serde_json::from_slice(&output)?;
    assert_eq!(
        status,
        if success {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(3)
        },
        "{report}"
    );
    assert_eq!(report.get("error").is_none(), success);
    Ok(())
}

fn archive(contents: &str, extra: Option<&str>) -> io::Result<(tempfile::NamedTempFile, String)> {
    package(contents, extra, None)
}

fn package(
    contents: &str,
    extra: Option<&str>,
    fault: Option<&str>,
) -> io::Result<(tempfile::NamedTempFile, String)> {
    let file = tempfile::NamedTempFile::new()?;
    let mut writer = ZipWriter::new(File::create(file.path())?);
    let options = SimpleFileOptions::default();
    let pe = launcher()?;
    let mut java = pe.clone();
    let mut javac = pe;
    let mut release = String::from("JAVA_VERSION=21.0.2");
    match fault {
        Some("oversize") => release.push_str(&"1".repeat(4000)),
        Some("bom-version") => release.insert(0, '\u{feff}'),
        Some("bom-arch") => release.insert_str(0, "\u{feff}OS_ARCH=\"aarch64\"\n"),
        Some("text") => java = b"text".to_vec(),
        Some("compiler") => javac.clear(),
        Some("machine") => patch(&mut java, 132, 0x0001_aa64)?,
        Some("dll") => patch(&mut java, 148, 0x2022_00f0)?,
        Some("pe32") => patch(&mut java, 152, 0x10b)?,
        Some("offset") => patch(&mut java, 60, u32::MAX)?,
        Some("truncated") => java.truncate(600),
        Some(field) => {
            release.push(char::from(10));
            release.push_str(field);
        }
        None => {}
    }
    for (name, data) in [
        ("jdk/bin/java.exe", java.as_slice()),
        ("jdk/bin/javac.exe", javac.as_slice()),
        ("jdk/release", release.as_bytes()),
        ("jdk/tag", contents.as_bytes()),
    ] {
        writer.start_file(name, options)?;
        writer.write_all(data)?;
    }
    match extra {
        Some("link") => writer.add_symlink("jdk/link", "../../other", options)?,
        Some(path) => {
            writer.start_file(path, options)?;
            writer.write_all(b"extra")?;
        }
        None => {}
    }
    writer.finish()?;
    let hash = format!("{:x}", Sha256::digest(fs::read(file.path())?));
    Ok((file, hash))
}

fn deploy_args<'a>(action: &'a str, path: &'a str, hash: &'a str) -> Vec<&'a str> {
    vec![
        action,
        "work",
        "--archive",
        path,
        "--sha256",
        hash,
        "--apply",
    ]
}

#[test]
fn preview_update_rollback_and_restore() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("private");
    let (first, hash) = archive("old", None)?;
    let first_path = first.path().to_string_lossy();
    let mut args = deploy_args("install", &first_path, &hash);
    args.pop();
    invoke(&root, &args, true)?;
    assert!(!root.exists());
    args.push("--apply");
    invoke(&root, &args, true)?;
    invoke(&root, &args, false)?;
    let tag = root.join("work/tag");
    let (second, digest) = archive("new", None)?;
    let path = second.path().to_string_lossy();
    invoke(&root, &deploy_args("update", &path, &digest), true)?;
    assert_eq!(fs::read_to_string(&tag)?, "new");
    invoke(&root, &["remove", "work", "--apply"], true)?;
    invoke(&root, &["rollback", "work"], false)?;
    invoke(&root, &["rollback", "work", "--apply"], false)?;
    assert!(!tag.exists());
    invoke(&root, &["restore", "work", "--apply"], true)?;
    assert_eq!(fs::read_to_string(&tag)?, "new");
    invoke(&root, &["rollback", "work", "--apply"], true)?;
    assert_eq!(fs::read_to_string(&tag)?, "old");
    invoke(&root, &["remove", "work", "--apply"], true)?;
    assert!(!tag.exists());
    invoke(&root, &["restore", "work", "--apply"], true)?;
    assert_eq!(fs::read_to_string(tag)?, "old");
    Ok(())
}

#[test]
fn rejects_unmanaged_and_unsafe_packages() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::create_dir(root.join("mine"))?;
    fs::write(root.join("mine/keep"), "untouched")?;
    invoke(root, &["remove", "mine", "--apply"], false)?;
    assert_eq!(fs::read_to_string(root.join("mine/keep"))?, "untouched");
    for extra in [
        Some("jdk/../../escape"),
        Some("link"),
        Some("jdk/bin/java.exe:stream"),
        None,
    ] {
        let (file, hash) = archive("bad", extra)?;
        let digest = if extra.is_none() {
            "0".repeat(64)
        } else {
            hash
        };
        let path = file.path().to_string_lossy();
        invoke(root, &deploy_args("install", &path, &digest), false)?;
        assert!(!root.join("work").exists());
        assert!(!root.join("escape").exists());
    }
    Ok(())
}

#[test]
fn failed_update_and_concurrent_remove_preserve_installed_bytes() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let (file, hash) = archive("original", None)?;
    let path = file.path().to_string_lossy();
    invoke(root, &deploy_args("install", &path, &hash), true)?;
    invoke(root, &deploy_args("update", &path, &"0".repeat(64)), false)?;
    let mut args = deploy_args("update", &path, &hash);
    args.extend(["--version", "17"]);
    invoke(root, &args, false)?;
    let guard = File::options()
        .write(true)
        .open(root.join(".packages.lock"))?;
    guard.try_lock().map_err(io::Error::other)?;
    invoke(root, &["remove", "work", "--apply"], false)?;
    assert_eq!(fs::read_to_string(root.join("work/tag"))?, "original");
    Ok(())
}

fn patch(bytes: &mut [u8], offset: usize, value: u32) -> io::Result<()> {
    bytes
        .get_mut(offset..)
        .ok_or_else(|| io::Error::other("fixture offset"))?
        .write_all(&value.to_le_bytes())
}

// A PE32+ image with one 512-byte executable section and a single RET.
fn launcher() -> io::Result<Vec<u8>> {
    let mut bytes = vec![0; 1024];
    for (offset, value) in [
        (0, 0x5a4d),
        (60, 128),
        (128, 0x4550),
        (132, 0x0001_8664),
        (148, 0x0022_00f0),
        (152, 0x020b),
        (156, 512),
        (168, 4096),
        (172, 4096),
        (176, 0x0040_0000),
        (184, 4096),
        (188, 512),
        (192, 6),
        (200, 6),
        (208, 8192),
        (212, 512),
        (220, 3),
        (224, 0x0010_0000),
        (232, 4096),
        (240, 0x0010_0000),
        (248, 4096),
        (260, 16),
        (392, 0x7865_742e),
        (396, 0x74),
        (400, 1),
        (404, 4096),
        (408, 512),
        (412, 512),
        (428, 0x6000_0020),
        (512, 0xc3),
    ] {
        patch(&mut bytes, offset, value)?;
    }
    Ok(bytes)
}

#[test]
fn local_zip_with_conflicting_runtime_never_reaches_the_destination() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let (invalid, hash) = package("wrong", None, Some("JAVA_RUNTIME_VERSION=21.0.3+2-LTS"))?;
    let path = invalid.path().to_string_lossy();
    invoke(root, &deploy_args("install", &path, &hash), false)?;
    assert!(!root.join("work").exists());
    let (valid, digest) = package("current", None, Some("JAVA_RUNTIME_VERSION=21.0.2+2-LTS"))?;
    invoke(
        root,
        &deploy_args("install", &valid.path().to_string_lossy(), &digest),
        true,
    )?;
    invoke(root, &deploy_args("update", &path, &hash), false)?;
    assert_eq!(fs::read_to_string(root.join("work/tag"))?, "current");
    assert!(!root.join(".work.previous").exists());
    Ok(())
}

#[test]
fn correct_sha_cannot_authorize_incompatible_packages() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    for fault in [
        None,
        Some("text"),
        Some("compiler"),
        Some("machine"),
        Some("dll"),
        Some("pe32"),
        Some("offset"),
        Some("truncated"),
        Some("OS_NAME=Linux"),
        Some("OS_ARCH=aarch64"),
    ] {
        let (file, hash) = package(fault.unwrap_or("original"), None, fault)?;
        let action = if fault.is_some() { "update" } else { "install" };
        let path = file.path().to_string_lossy();
        invoke(root, &deploy_args(action, &path, &hash), fault.is_none())?;
        assert_eq!(fs::read(root.join("work/bin/java.exe"))?, launcher()?);
        assert_eq!(fs::read_to_string(root.join("work/tag"))?, "original");
        assert!(!root.join(".work.previous").exists());
    }
    fs::rename(root.join("work"), root.join(".work.previous"))?;
    invoke(root, &["rollback", "work", "--apply"], true)?;
    assert_eq!(fs::read_to_string(root.join("work/tag"))?, "original");
    Ok(())
}

#[test]
fn oversized_receipt_preserves_current_and_previous() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    for (action, tag) in [("install", "old"), ("update", "current")] {
        let (zip, hash) = archive(tag, None)?;
        invoke(
            root,
            &deploy_args(action, &zip.path().to_string_lossy(), &hash),
            true,
        )?;
    }
    let (zip, hash) = package("oversized", None, Some("oversize"))?;
    invoke(
        root,
        &deploy_args("update", &zip.path().to_string_lossy(), &hash),
        false,
    )?;
    assert_eq!(fs::read_to_string(root.join("work/tag"))?, "current");
    assert_eq!(fs::read_to_string(root.join(".work.previous/tag"))?, "old");
    invoke(root, &["rollback", "work", "--apply"], true)?;
    assert_eq!(fs::read_to_string(root.join("work/tag"))?, "old");
    Ok(())
}

#[test]
fn bom_is_removed_before_version_and_platform_checks() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    for (fault, success) in [("bom-arch", false), ("bom-version", true)] {
        let (zip, hash) = package("bom", None, Some(fault))?;
        invoke(
            dir.path(),
            &deploy_args("install", &zip.path().to_string_lossy(), &hash),
            success,
        )?;
        assert_eq!(dir.path().join("work").exists(), success);
    }
    Ok(())
}

#[test]
fn plain_operation_errors_are_returned_without_stdout() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let cli = Cli::try_parse_from([
        "set-java",
        "remove",
        "absent",
        "--root",
        &dir.path().to_string_lossy(),
    ])
    .map_err(io::Error::other)?;
    let mut output = Vec::new();
    assert!(run(cli.command, false, &mut output).is_err());
    assert_eq!(output, b"");
    invoke(dir.path(), &["remove", "absent"], false)
}

#[cfg(windows)]
#[test]
fn locked_third_update_preserves_previous_and_rollback() -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    for (action, tag) in [("install", "old"), ("update", "current")] {
        let (zip, hash) = archive(tag, None)?;
        invoke(
            root,
            &deploy_args(action, &zip.path().to_string_lossy(), &hash),
            true,
        )?;
    }
    let lock = File::options()
        .read(true)
        .share_mode(0)
        .open(root.join("work/bin/java.exe"))?;
    let (zip, hash) = archive("next", None)?;
    invoke(
        root,
        &deploy_args("update", &zip.path().to_string_lossy(), &hash),
        false,
    )?;
    drop(lock);
    assert_eq!(fs::read_to_string(root.join("work/tag"))?, "current");
    assert_eq!(fs::read_to_string(root.join(".work.previous/tag"))?, "old");
    for item in fs::read_dir(root)? {
        assert!(!item?.file_name().to_string_lossy().starts_with(".history-"));
    }
    invoke(root, &["rollback", "work", "--apply"], true)?;
    assert_eq!(fs::read_to_string(root.join("work/tag"))?, "old");
    Ok(())
}

#[test]
fn legacy_metadata_cannot_replace_release_in_zip() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = tempfile::NamedTempFile::new()?;
    let mut writer = ZipWriter::new(File::create(file.path())?);
    for name in ["bin/java.exe", "bin/javac.exe"] {
        writer.start_file(name, SimpleFileOptions::default())?;
        writer.write_all(&launcher()?)?;
    }
    writer.start_file(".jvm_meta.json", SimpleFileOptions::default())?;
    writer.write_all(b"\xef\xbb\xbf{\"fullVersion\":\"21.0.2\"}")?;
    writer.finish()?;
    let hash = format!("{:x}", Sha256::digest(fs::read(file.path())?));
    let path = file.path().to_string_lossy();
    invoke(dir.path(), &deploy_args("install", &path, &hash), false)?;
    assert!(!dir.path().join("work").exists());
    Ok(())
}
