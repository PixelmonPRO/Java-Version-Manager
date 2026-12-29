//! End-to-end checks with isolated homes and child processes.

use serde_json::{Value, json};
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::tempdir;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;
const CLI: &str = env!("CARGO_BIN_EXE_set-java");

fn runtime(root: &Path, name: &str) -> Result<PathBuf> {
    let home = root.join(name);
    fs::create_dir_all(home.join("bin"))?;
    fs::write(home.join("bin/java.exe"), b"fixture")?;
    fs::write(home.join("release"), "JAVA_VERSION=\"21.0.2\"")?;
    Ok(home)
}

#[test]
fn unicode_name_and_full_path_follow_system_case_rules() -> Result {
    let dir = tempdir()?;
    let home = runtime(dir.path(), "Ява")?;
    let alternate = dir.path().join("ява").to_string_lossy().replace('\\', "/");
    for selector in ["ява", alternate.as_str()] {
        let output = Command::new(CLI)
            .args(["use", selector, "--json", "--root"])
            .arg(dir.path())
            .output()?;
        let item: Value = serde_json::from_slice(&output.stdout)?;
        if cfg!(windows) {
            assert_eq!(output.status.code(), Some(0), "{output:?}");
            assert_eq!(item.get("home"), Some(&json!(home)));
        } else {
            assert_eq!(output.status.code(), Some(3));
            assert_eq!(item.get("home"), None);
        }
    }
    Ok(())
}

#[test]
fn ambiguous_major_fails_but_index_and_name_select_exact_home() -> Result {
    let dir = tempdir()?;
    runtime(dir.path(), "first")?;
    let second = runtime(dir.path(), "second")?;
    for (selector, code) in [("21", 3), ("21.0.2", 3), ("#2", 0), ("second", 0)] {
        let result = Command::new(CLI)
            .args(["use", selector, "--json", "--root"])
            .arg(dir.path())
            .output()?;
        assert_eq!(result.status.code(), Some(code), "{result:?}");
        let item: Value = serde_json::from_slice(&result.stdout)?;
        assert_eq!(result.stderr, b"");
        if code == 0 {
            assert_eq!(item.get("home"), Some(&json!(second)));
        } else {
            assert!(
                item.get("error")
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.is_empty())
            );
            assert_eq!(item.get("home"), None);
        }
    }
    Ok(())
}

#[test]
fn json_failures_return_only_error_without_selection_or_child_output() -> Result {
    let dir = tempdir()?;
    let home = runtime(dir.path(), "jdk")?;
    let invalid = dir.path().join("config.json");
    fs::write(&invalid, "{")?;
    for args in [
        vec!["list", "--config", invalid.to_str().ok_or("config path")?],
        vec![
            "-Switch",
            "absent",
            "--root",
            dir.path().to_str().ok_or("root path")?,
        ],
        vec![
            "run",
            home.to_str().ok_or("java path")?,
            "--",
            "./missing-program.exe",
        ],
    ] {
        let result = Command::new(CLI)
            .current_dir(dir.path())
            .arg("--json")
            .args(args)
            .output()?;
        assert_eq!(result.status.code(), Some(3), "{result:?}");
        assert_eq!(result.stderr, b"");
        let report: Value = serde_json::from_slice(&result.stdout)?;
        let message = report
            .get("error")
            .and_then(Value::as_str)
            .ok_or("missing error")?;
        assert_ne!(message.trim(), "");
        assert_eq!(report, json!({"error":message}));
    }
    Ok(())
}

#[test]
fn missing_and_path_separator_homes_cannot_activate() -> Result {
    let dir = tempdir()?;
    for home in [
        dir.path().join("missing"),
        runtime(dir.path(), "bad;entry")?,
    ] {
        let output = Command::new(CLI).arg("use").arg(home).output()?;
        assert_eq!(output.status.code(), Some(3));
        assert_eq!(output.stdout, b"");
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn powershell_handles_quoted_paths_as_data() -> Result {
    let dir = tempdir()?;
    let home = runtime(dir.path(), "dev' $(exit 44)")?;
    let result=Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",
        "$original=$env:PATH; 1..2 | ForEach-Object { $script = & $env:CLI use $env:HOME_TEST; if ($LASTEXITCODE) {exit 10}; Invoke-Expression ($script -join [Environment]::NewLine) }; if ($env:JAVA_HOME -ne $env:HOME_TEST -or $env:JDK_HOME -ne $env:HOME_TEST -or $env:PATH -ne ((Join-Path $env:HOME_TEST bin) + ';' + $original)) {exit 11}"])
        .env("CLI",CLI).env("HOME_TEST",home).output()?;
    assert_eq!(result.status.code(), Some(0), "{result:?}");
    Ok(())
}

#[cfg(windows)]
#[test]
fn pinned_project_child_uses_selected_environment_and_returns_exit_status() -> Result {
    let dir = tempdir()?;
    let home = runtime(dir.path(), "portable")?;
    let pin = Command::new(CLI)
        .arg("pin")
        .arg(&home)
        .arg("--project")
        .arg(dir.path())
        .output()?;
    assert!(pin.status.success(), "{pin:?}");
    assert_eq!(
        fs::read_to_string(dir.path().join(".java-version"))?.trim(),
        home.to_str().ok_or("invalid path")?
    );
    let output = Command::new(CLI)
        .args(["run", "--project"])
        .arg(dir.path())
        .args([
            "--",
            "powershell.exe",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
        ])
        .arg(
            "[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
            if ($env:JAVA_HOME -ne $env:HOME_TEST) { exit 10 }
            if ($env:JDK_HOME -ne $env:HOME_TEST) { exit 11 }
            if (($env:PATH -split ';')[0] -ne (Join-Path $env:HOME_TEST bin)) { exit 12 }
            [Console]::Write((Get-Location).Path)
            exit 333",
        )
        .env("HOME_TEST", &home)
        .output()?;
    assert_eq!(output.status.code(), Some(333), "{output:?}");
    let cwd = PathBuf::from(String::from_utf8(output.stdout)?);
    assert_eq!(cwd.canonicalize()?, dir.path().canonicalize()?);
    Ok(())
}

#[test]
fn pin_preserves_an_existing_file_without_force() -> Result {
    let dir = tempdir()?;
    let home = runtime(dir.path(), "new")?;
    let file = dir.path().join(".java-version");
    fs::write(&file, "17\n")?;
    let result = Command::new(CLI)
        .arg("pin")
        .arg(home)
        .current_dir(dir.path())
        .output()?;
    assert_eq!(result.status.code(), Some(3));
    assert_eq!(fs::read_to_string(file)?, "17\n");
    Ok(())
}

#[test]
fn managed_discovery_excludes_backup_and_staging_homes() -> Result {
    let dir = tempdir()?;
    let root = dir.path().join("JavaVersionManager/jdks");
    for name in [
        ".id.previous",
        ".id.removed",
        ".stage-test",
        ".history-test",
    ] {
        runtime(&root, name)?;
    }
    let active = runtime(&root, "active")?;
    for explicit in [true, false] {
        let mut command = Command::new(CLI);
        command
            .args(["list", "--json"])
            .env("LOCALAPPDATA", dir.path());
        if explicit {
            command.arg("--root").arg(&root);
        }
        let result = command.output()?;
        let report: Value = serde_json::from_slice(&result.stdout)?;
        let homes: Vec<_> = report
            .get("installations")
            .and_then(Value::as_array)
            .ok_or("missing list")?
            .iter()
            .filter_map(|v| v.get("home")?.as_str())
            .map(PathBuf::from)
            .filter(|p| p.starts_with(&root))
            .collect();
        assert_eq!(homes, std::slice::from_ref(&active));
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn jre_cannot_fall_back_to_unrelated_compiler() -> Result {
    let dir = tempdir()?;
    let home = runtime(dir.path(), "jre")?;
    fs::copy(CLI, dir.path().join("javac.exe"))?;
    let result = Command::new(CLI)
        .arg("run")
        .arg(home)
        .args(["--", "javac", "--version"])
        .env("PATH", dir.path())
        .output()?;
    assert_eq!(result.status.code(), Some(3), "{result:?}");
    Ok(())
}

#[test]
fn project_rejects_relative_executables() -> Result {
    let dir = tempdir()?;
    runtime(dir.path(), "jdk")?;
    fs::write(dir.path().join(".java-version"), "./jdk")?;
    let output = Command::new(CLI)
        .arg("resolve")
        .current_dir(dir.path())
        .output()?;
    assert_eq!(output.status.code(), Some(3));
    Ok(())
}
