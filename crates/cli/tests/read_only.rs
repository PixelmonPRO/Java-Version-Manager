//! End-to-end tests of the CLI and compatibility with PowerShell v1 data.

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use tempfile::tempdir;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_set-java"))
}

fn runtime(root: &Path, name: &str) -> Result<PathBuf> {
    let home = root.join(name);
    fs::create_dir_all(home.join("bin"))?;
    fs::write(home.join("bin/java.exe"), b"fixture")?;
    Ok(home)
}

fn output(command: &mut Command, expected_code: i32) -> Result<Value> {
    let result = command.arg("--json").output()?;
    assert_eq!(result.status.code(), Some(expected_code), "{result:?}");
    assert!(result.stderr.is_empty(), "{result:?}");
    Ok(serde_json::from_slice(&result.stdout)?)
}

#[test]
fn config_reads_bom_and_prefers_release_over_legacy_version() -> Result {
    let dir = tempdir()?;
    let config = dir.path().join("config.json");
    let root = dir.path().join("Мои версии Java");
    let home = runtime(&root, "custom")?;
    fs::write(&config, "\u{feff}{\"javaInstallPath\":\"%TEST_JAVA_DIR%\"}")?;
    fs::write(home.join("bin/javac.exe"), b"compiler")?;
    fs::write(
        home.join("release"),
        "JAVA_VERSION=\"1.8.0_412\"\r\nIMPLEMENTOR=\"Test Vendor\"\r\nOS_ARCH=\"amd64\"",
    )?;
    fs::write(
        home.join(".jvm_meta.json"),
        "\u{feff}{\"fullVersion\":\"8\",\"providerName\":\"Archive\",\"hasFx\":null}",
    )?;

    let report = output(
        cli()
            .args(["list", "--config"])
            .arg(config)
            .env("TEST_JAVA_DIR", &root),
        0,
    )?;

    assert_eq!(
        report,
        json!({"warnings": [], "installations": [{
            "home": home, "version": "1.8.0_412", "kind": "jdk", "vendor": "Test Vendor",
            "arch": "amd64", "provider": "Archive", "has_fx": null
        }]})
    );
    Ok(())
}

#[test]
fn list_ignores_non_runtimes_and_deduplicates_overlapping_roots() -> Result {
    let dir = tempdir()?;
    let home = runtime(dir.path(), "runtime")?;
    fs::create_dir_all(dir.path().join("scripts/bin"))?;
    fs::write(dir.path().join("scripts/bin/javac.exe"), b"not java")?;
    fs::write(
        home.join(".jvm_meta.json"),
        r#"{"fullVersion":"17.0.9","packageType":"jdk","hasFx":true}"#,
    )?;

    let report = output(
        cli()
            .args(["list", "--root"])
            .arg(dir.path())
            .arg("--root")
            .arg(&home),
        0,
    )?;

    assert_eq!(
        report.get("installations"),
        Some(&json!([{
            "home": home, "version": "17.0.9", "kind": "jre", "arch": null,
            "vendor": null, "provider": null, "has_fx": true
        }]))
    );
    Ok(())
}

#[test]
fn bad_metadata_keeps_runtime_and_reports_warning() -> Result {
    let dir = tempdir()?;
    let home = runtime(dir.path(), "portable")?;
    fs::write(home.join("release"), "JAVA_VERSION=\"25.0.1\"")?;
    fs::write(home.join(".jvm_meta.json"), b"{")?;

    let report = output(cli().args(["list", "--root"]).arg(&home), 0)?;

    assert_eq!(
        report.pointer("/installations/0/version"),
        Some(&json!("25.0.1"))
    );
    assert_eq!(
        report
            .get("warnings")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(1)
    );
    Ok(())
}

#[test]
fn doctor_uses_first_path_hit_and_keeps_shadowed_candidates() -> Result {
    let dir = tempdir()?;
    let jre = runtime(dir.path(), "jre8")?;
    let jdk = runtime(dir.path(), "jdk25")?;
    fs::write(jdk.join("bin/javac.exe"), b"compiler")?;
    let path = env::join_paths([jre.join("bin"), jdk.join("bin")])?;

    let report = output(
        cli().arg("doctor").env("JAVA_HOME", &jdk).env("PATH", path),
        1,
    )?;

    assert_eq!(
        report.pointer("/environment/java"),
        Some(&json!([
            jre.join("bin").join("java.exe"),
            jdk.join("bin").join("java.exe")
        ]))
    );
    assert_eq!(
        report.get("findings"),
        Some(&json!(["java_mismatch", "compiler_mismatch"]))
    );
    Ok(())
}

#[test]
fn doctor_accepts_runtime_only_and_ignores_registry_overrides() -> Result {
    let dir = tempdir()?;
    let jre = runtime(dir.path(), "portable jre")?;

    let report = output(
        cli()
            .arg("doctor")
            .env("JAVA_HOME", &jre)
            .env("PATH", jre.join("bin")),
        0,
    )?;

    assert_eq!(report.get("findings"), Some(&json!([])));
    Ok(())
}

#[test]
fn doctor_distinguishes_missing_and_invalid_home() -> Result {
    let dir = tempdir()?;
    for (home, finding) in [(None, "home_missing"), (Some(dir.path()), "home_invalid")] {
        let mut command = cli();
        command
            .arg("doctor")
            .env_remove("JAVA_HOME")
            .env("PATH", "");
        if let Some(path) = home {
            command.env("JAVA_HOME", path);
        }

        let report = output(&mut command, 1)?;

        assert_eq!(
            report.get("findings"),
            Some(&json!([finding, "java_missing"]))
        );
    }
    Ok(())
}

#[test]
fn missing_explicit_root_is_an_error_and_is_never_created() -> Result {
    let dir = tempdir()?;
    let missing = dir.path().join("missing");

    let result = cli().args(["list", "--root"]).arg(&missing).output()?;

    assert_eq!(result.status.code(), Some(3));
    assert_eq!(result.stdout, b"");
    assert!(!missing.exists());
    Ok(())
}

#[test]
fn default_search_finds_custom_home_and_second_runtime_on_path() -> Result {
    let dir = tempdir()?;
    let first = runtime(dir.path(), "primary")?;
    let second = runtime(dir.path(), "secondary")?;
    let home = runtime(dir.path(), "custom")?;
    let path = env::join_paths([first.join("bin"), second.join("bin")])?;

    let report = output(
        cli().arg("list").env("PATH", path).env("JAVA_HOME", &home),
        0,
    )?;

    let entries = report
        .get("installations")
        .and_then(Value::as_array)
        .ok_or("missing installations")?;
    let local: Vec<PathBuf> = entries
        .iter()
        .filter_map(|entry| entry.get("home")?.as_str())
        .map(PathBuf::from)
        .filter(|path| path.starts_with(dir.path()))
        .collect();
    assert_eq!(local, [home, first, second]);
    Ok(())
}

#[test]
fn malformed_explicit_config_does_not_fall_back_to_global_search() -> Result {
    let dir = tempdir()?;
    let config = dir.path().join("config.json");
    fs::write(&config, "{}")?;

    let result = cli().args(["list", "--config"]).arg(&config).output()?;

    assert_eq!(result.status.code(), Some(3));
    assert_eq!(result.stdout, b"");
    assert_eq!(fs::read(config)?, b"{}");
    Ok(())
}
