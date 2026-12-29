//! Windows recovery with a real executable and isolated managed copies.
#![cfg(windows)]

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

fn invoke(root: &Path, args: &[&str], expected: ExitCode) -> io::Result<()> {
    let path = root.to_string_lossy();
    let cli = Cli::try_parse_from(
        std::iter::once("set-java")
            .chain(args.iter().copied())
            .chain(["work", "--root", &path, "--apply"]),
    )
    .map_err(io::Error::other)?;
    let mut output = Vec::new();
    let code = run(cli.command, true, &mut output)?;
    assert_eq!(
        code,
        expected,
        "{args:?}: {}",
        String::from_utf8_lossy(&output)
    );
    Ok(())
}

fn deploy(root: &Path, op: &str, version: &str) -> io::Result<()> {
    let exe = std::env::var_os("SystemRoot").ok_or_else(|| io::Error::other("SystemRoot"))?;
    let bytes = fs::read(Path::new(&exe).join("System32/where.exe"))?;
    let zip = root.join("fixture.zip");
    let mut writer = ZipWriter::new(File::create(&zip)?);
    for name in ["bin/java.exe", "bin/javac.exe"] {
        writer.start_file(name, SimpleFileOptions::default())?;
        writer.write_all(&bytes)?;
    }
    writer.start_file("release", SimpleFileOptions::default())?;
    writeln!(writer, "JAVA_VERSION={version}")?;
    writer.finish()?;
    let hash = format!("{:x}", Sha256::digest(fs::read(&zip)?));
    invoke(
        root,
        &[op, "--archive", &zip.to_string_lossy(), "--sha256", &hash],
        ExitCode::SUCCESS,
    )
}

#[test]
fn incomplete_previous_preserves_current_without_history() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    deploy(root, "install", "21.0.1")?;
    deploy(root, "update", "21.0.2")?;
    let previous = root.join(".work.previous");
    let release = previous.join("release");
    let saved = fs::read(&release)?;
    let altered = "\u{feff}JAVA_RUNTIME_VERSION=21.0.9+7-LTS\nJAVA_VERSION=21.0.1";
    fs::write(&release, altered)?;
    invoke(root, &["rollback"], ExitCode::from(3))?;
    assert_eq!(fs::read_to_string(&release)?, altered);
    assert_eq!(
        fs::read_to_string(root.join("work/release"))?.trim(),
        "JAVA_VERSION=21.0.2"
    );
    fs::write(&release, saved)?;
    fs::rename(previous.join("bin/java.exe"), previous.join("launcher"))?;
    invoke(root, &["rollback"], ExitCode::from(3))?;
    assert_eq!(
        fs::read_to_string(root.join("work/release"))?.trim(),
        "JAVA_VERSION=21.0.2"
    );
    for entry in fs::read_dir(root)? {
        assert!(
            !entry?
                .file_name()
                .to_string_lossy()
                .starts_with(".history-")
        );
    }
    fs::rename(previous.join("launcher"), previous.join("bin/java.exe"))?;
    invoke(root, &["rollback"], ExitCode::SUCCESS)?;
    assert_eq!(
        fs::read_to_string(root.join("work/release"))?.trim(),
        "JAVA_VERSION=21.0.1"
    );
    Ok(())
}

#[test]
fn incomplete_removed_is_never_restored() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    deploy(root, "install", "21.0.1")?;
    invoke(root, &["remove"], ExitCode::SUCCESS)?;
    let removed = root.join(".work.removed");
    fs::rename(removed.join("bin/java.exe"), removed.join("launcher"))?;
    invoke(root, &["restore"], ExitCode::from(3))?;
    assert!(!root.join("work").exists());
    assert!(removed.join("launcher").is_file());
    Ok(())
}

#[test]
fn rechecks_stored_release_and_launchers_before_recovery() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    deploy(root, "install", "21.0.1")?;
    invoke(root, &["remove"], ExitCode::SUCCESS)?;
    let removed = root.join(".work.removed");
    let release = removed.join("release");
    for contents in [
        "JAVA_VERSION=17",
        "JAVA_VERSION=21.0.9",
        "JAVA_VERSION=21.0.1\nJAVA_RUNTIME_VERSION=21.0.2+8",
        "invalid",
        "\u{feff}OS_ARCH=aarch64\nJAVA_VERSION=21.0.1",
    ] {
        fs::write(&release, contents)?;
        invoke(root, &["restore"], ExitCode::from(3))?;
        assert!(!root.join("work").exists());
    }
    fs::write(release, "\u{feff}JAVA_VERSION=21.0.1")?;
    let compiler = removed.join("bin/javac.exe");
    let launcher = removed.join("bin/java.exe");
    fs::rename(&compiler, removed.join("compiler"))?;
    invoke(root, &["restore"], ExitCode::from(3))?;
    fs::rename(removed.join("compiler"), compiler)?;
    fs::rename(&launcher, removed.join("launcher"))?;
    fs::write(&launcher, "not PE")?;
    invoke(root, &["restore"], ExitCode::from(3))?;
    fs::copy(removed.join("launcher"), launcher)?;
    invoke(root, &["restore"], ExitCode::SUCCESS)?;
    assert!(root.join("work/bin/java.exe").is_file());
    Ok(())
}

#[test]
fn incomplete_installation_cannot_be_removed() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    deploy(root, "install", "21.0.1")?;
    fs::remove_file(root.join("work/bin/java.exe"))?;
    invoke(root, &["remove"], ExitCode::from(3))?;
    assert!(root.join("work/release").is_file());
    assert!(!root.join(".work.removed").exists());
    Ok(())
}

#[test]
fn active_java_cannot_be_removed() -> io::Result<()> {
    const PROBE: &str = "JAVA_MANAGER_REMOVE_FIXTURE";
    if let Some(root) = std::env::var_os(PROBE) {
        return invoke(Path::new(&root), &["remove"], ExitCode::from(3));
    }
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    deploy(root, "install", "21.0.1")?;
    let home = root.join("work");
    for key in ["JAVA_HOME", "JDK_HOME", "PATH"] {
        let path = if key == "PATH" {
            home.join("bin")
        } else {
            home.clone()
        };
        let outcome = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "active_java_cannot_be_removed"])
            .env(PROBE, root)
            .env(key, path)
            .output()?;
        assert!(
            outcome.status.success(),
            "{key}: {}",
            String::from_utf8_lossy(&outcome.stdout)
        );
        assert!(home.join("bin/java.exe").is_file());
        assert!(!root.join(".work.removed").exists());
    }
    invoke(root, &["remove"], ExitCode::SUCCESS)
}
