//! Compatibility tests for the v1 entry points.

use std::{error::Error, fs, process::Command};
use tempfile::tempdir;

type Result = std::result::Result<(), Box<dyn Error>>;
const CLI: &str = env!("CARGO_BIN_EXE_set-java");

#[test]
fn switch_marker_is_limited_to_legacy_commands() -> Result {
    let dir = tempdir()?;
    let home = dir.path().join("portable java");
    fs::create_dir_all(home.join("bin"))?;
    fs::write(home.join("bin/java.exe"), "fixture")?;
    for flag in ["-Switch", "--switch", "switch", "use"] {
        let result = Command::new(CLI)
            .args([flag, "portable java", "--root"])
            .arg(dir.path())
            .output()?;
        assert!(result.status.success(), "{result:?}");
        let output = String::from_utf8(result.stdout)?;
        if flag.starts_with('-') {
            assert_eq!(
                output.trim_end(),
                format!("SELECTED_JDK_PATH={}", home.display())
            );
        } else {
            assert!(output.starts_with("$env:JAVA_HOME = "));
        }
    }
    Ok(())
}

#[test]
fn ambiguous_switch_does_not_emit_a_selection() -> Result {
    let dir = tempdir()?;
    for name in ["jdk-a", "jdk-b"] {
        let home = dir.path().join(name);
        fs::create_dir_all(home.join("bin"))?;
        fs::write(home.join("bin/java.exe"), "fixture")?;
        fs::write(home.join("release"), "JAVA_VERSION=\"21\"")?;
    }
    let result = Command::new(CLI)
        .args(["-Switch", "21", "--root"])
        .arg(dir.path())
        .output()?;
    assert_eq!(result.status.code(), Some(3));
    assert_eq!(result.stdout, b"");
    Ok(())
}

#[test]
fn legacy_install_refuses_mutating_flags() -> Result {
    let dir = tempdir()?;
    for flag in ["--apply", "--permanent", "--force", "-Permanent", "-Force"] {
        let result = Command::new(CLI)
            .args(["--install", "17", "--provider", "Azul Zulu", flag])
            .env("LOCALAPPDATA", dir.path())
            .output()?;
        assert_eq!(result.status.code(), Some(2), "{result:?}");
        assert_eq!(result.stdout, b"");
    }
    assert_eq!(fs::read_dir(dir.path())?.count(), 0);
    Ok(())
}
