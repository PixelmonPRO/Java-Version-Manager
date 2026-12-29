//! Exercise SDK table edits through the compiled CLI in a temporary profile.
#[derive(serde::Deserialize)]
struct Report {
    stale: Vec<PathBuf>,
    add: Vec<PathBuf>,
    changed: bool,
    backup: Option<PathBuf>,
    error: Option<String>,
    conflicts: Vec<String>,
}
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const EMPTY: &str = r#"<application><component name="ProjectJdkTable" /></application>"#;

fn jdk(root: &Path, name: &str) -> Result<PathBuf> {
    let home = root.join(name);
    fs::create_dir_all(home.join("bin"))?;
    fs::write(home.join("bin/java.exe"), b"runtime")?;
    fs::write(home.join("bin/javac.exe"), b"compiler")?;
    Ok(home)
}

fn cli(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_set-java"));
    cmd.env("APPDATA", root)
        .env("USERPROFILE", root)
        .args(["ide", "--json"]);
    cmd
}

fn run(cmd: &mut Command, code: i32) -> Result<Report> {
    let output = cmd.output()?;
    println!(
        "{cmd:?}\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(code));
    let data: Vec<Report> = serde_json::from_slice(&output.stdout)?;
    assert_eq!(data.len(), 1);
    data.into_iter()
        .next()
        .ok_or_else(|| "missing table".into())
}

#[test]
fn discover_apply_repeat_cleanup_restore() -> Result {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let folder = root.join("JetBrains/IntelliJIdea2025.3/options");
    fs::create_dir_all(&folder)?;
    let table = folder.join("jdk.table.xml");
    let home = jdk(root, "Мой JDK & 21")?;
    fs::create_dir_all(home.join("jmods"))?;
    fs::create_dir_all(home.join("lib"))?;
    fs::write(home.join("jmods/java.base.jmod"), b"")?;
    fs::write(home.join("lib/src.zip"), b"")?;
    let old = jdk(root, "jdk8")?;
    fs::create_dir_all(old.join("jre/lib"))?;
    fs::write(old.join("jre/lib/rt.jar"), b"")?;
    fs::write(old.join("src.zip"), b"")?;
    let other = jdk(root, "Уже есть")?;
    let existing = other.display().to_string().to_uppercase();
    let stale = root.join("missing");
    let keep = r#"<!-- keep --><jdk><name value="Python"/><type value="Python SDK"/><homePath value="Z:/missing"/></jdk><jdk><name value="macro"/><type value="JavaSDK"/><homePath value="$OTHER$/jdk"/></jdk>"#;
    let before = format!(
        "\u{feff}<application><component name=\"ProjectJdkTable\">{keep}<jdk><type value=\"JavaSDK\"/><name value=\"old\"/><homePath value=\"{}\"/></jdk><jdk><type value=\"JavaSDK\"/><name value=\"existing\"/><homePath value=\"{existing}/\"/></jdk></component><component name=\"other\"/></application>",
        stale.display()
    );
    fs::write(&table, &before)?;
    let mut cmd = cli(root);
    cmd.arg("--root").arg(root);
    let plan = run(&mut cmd, 0)?;
    assert_eq!(plan.stale, [stale]);
    assert_eq!(plan.add.len(), 2);
    assert_eq!(fs::read_to_string(&table)?, before);
    assert_eq!(fs::read_dir(&folder)?.count(), 1);
    let applied = run(cmd.arg("--table").arg(&table).arg("--apply"), 0)?;
    let backup = Path::new(applied.backup.as_deref().ok_or("no backup")?);
    assert_eq!(fs::read_to_string(backup)?, before);
    let after = fs::read_to_string(&table)?;
    println!("before={before}\nafter={after}");
    for fragment in [
        keep,
        "name=\"other\"",
        "value=\"old\"",
        "Мой JDK &amp; 21!/java.base",
        "lib/src.zip!/java.base",
        "jdk8/jre/lib/rt.jar!/",
        "jdk8/src.zip!/",
    ] {
        assert!(after.contains(fragment), "{fragment}");
    }
    assert!(!run(&mut cmd, 0)?.changed);
    assert_eq!(fs::read_dir(&folder)?.count(), 2);
    assert_eq!(fs::read_to_string(&table)?, after);
    let cleaned = run(cmd.arg("--cleanup"), 0)?;
    let clean = fs::read_to_string(&table)?;
    assert!(!clean.contains("value=\"old\""));
    assert!(clean.contains(keep));
    let mut restore = cli(root);
    restore
        .arg("--table")
        .arg(&table)
        .args(["--apply", "--restore"]);
    run(restore.arg(backup), 3)?;
    assert_eq!(fs::read_to_string(&table)?, clean);
    run(
        cli(root)
            .arg("--table")
            .arg(&table)
            .args(["--apply", "--restore"])
            .arg(cleaned.backup.as_deref().ok_or("missing cleanup backup")?),
        0,
    )?;
    assert_eq!(fs::read_to_string(&table)?, after);
    run(&mut restore, 0)?;
    assert_eq!(fs::read_to_string(&table)?, before);
    Ok(())
}

#[test]
fn malformed_conflict_wrong_target_and_concurrent_writer_are_preserved() -> Result {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    jdk(root, "jdk")?;
    let table = root.join("jdk.table.xml");
    let mut cmd = cli(root);
    cmd.arg("--root").arg(root).arg("--apply");
    assert_eq!(cmd.output()?.status.code(), Some(2));
    cmd.arg("--table");
    let foreign = root.join("other.xml");
    fs::write(&foreign, EMPTY)?;
    run(
        cli(root)
            .arg("--root")
            .arg(root)
            .args(["--apply", "--table"])
            .arg(&foreign),
        3,
    )?;
    assert_eq!(fs::read_to_string(foreign)?, EMPTY);
    cmd.arg(&table);
    for xml in [
        "<application>",
        "<application/>",
        r#"<application><component name="ProjectJdkTable"><jdk><name value="jdk"/><type value="Other"/></jdk></component></application>"#,
    ] {
        fs::write(&table, xml)?;
        let result = run(&mut cmd, 3)?;
        if xml.contains("Other") {
            assert_eq!(result.conflicts, ["jdk"]);
        } else {
            assert!(result.error.is_some());
        }
        assert_eq!(fs::read_to_string(&table)?, xml);
    }
    fs::write(&table, EMPTY)?;
    let lock = root.join(".set-java-ide.lock");
    fs::write(&lock, b"busy")?;
    run(&mut cmd, 3)?;
    assert_eq!(fs::read(&lock)?, b"busy");
    assert_eq!(fs::read_to_string(&table)?, EMPTY);
    fs::remove_file(lock)?;
    let report = run(&mut cmd, 0)?;
    let backup = Path::new(report.backup.as_deref().ok_or("no backup")?);
    let after = fs::read_to_string(&table)?;
    assert!(after.contains("value=\"jdk\""));
    fs::write(backup, format!("{EMPTY}\n"))?;
    run(
        cli(root)
            .arg("--table")
            .arg(&table)
            .args(["--apply", "--restore"])
            .arg(backup),
        3,
    )?;
    assert_eq!(fs::read_to_string(&table)?, after);
    Ok(())
}
