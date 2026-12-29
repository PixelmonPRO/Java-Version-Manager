use super::{Asset, Release, replace, select};
use std::{
    fs,
    io::{self, Cursor, Write},
};
use zip::{ZipWriter, write::SimpleFileOptions};

fn package(files: &[&str]) -> io::Result<Vec<u8>> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for name in files {
        writer.start_file(*name, SimpleFileOptions::default())?;
        writer.write_all(b"new")?;
    }
    Ok(writer.finish()?.into_inner())
}

fn installation() -> io::Result<tempfile::TempDir> {
    let root = tempfile::tempdir()?;
    fs::create_dir(root.path().join("docs"))?;
    for file in replace::FILES {
        fs::write(root.path().join(file), "old")?;
    }
    fs::write(root.path().join("user.txt"), "keep")?;
    Ok(root)
}

#[test]
fn validation_requires_a_complete_known_layout() -> io::Result<()> {
    let root = installation()?;
    let mut files = replace::FILES.to_vec();
    files.pop();
    assert!(replace::inspect(&package(&files)?).is_err());
    files.push("../java-manager.exe");
    assert!(replace::inspect(&package(&files)?).is_err());
    files.push("other.exe");
    assert!(replace::inspect(&package(&files)?).is_err());
    fs::remove_file(root.path().join("LICENSE"))?;
    assert!(replace::layout(root.path()).is_err());
    Ok(())
}

#[test]
fn failed_start_restores_every_file_and_a_retry_can_succeed() -> io::Result<()> {
    let root = installation()?;
    let dir = root.path();
    let zip = package(replace::FILES)?;
    let result = replace::install(dir, &zip, || {
        assert_eq!(fs::read(dir.join("java-manager.exe"))?, b"new");
        Err(io::ErrorKind::TimedOut.into())
    });
    assert_eq!(
        result.err().map(|e| e.kind()),
        Some(io::ErrorKind::TimedOut)
    );
    for file in replace::FILES {
        assert_eq!(fs::read(dir.join(file))?, b"old");
    }
    replace::install(dir, &zip, || Ok(()))?;
    for file in replace::FILES {
        assert_eq!(fs::read(dir.join(file))?, b"new");
    }
    assert_eq!(fs::read(dir.join("user.txt"))?, b"keep");
    Ok(())
}

#[cfg(windows)]
#[test]
fn sharing_violation_rolls_back_partial_replacement() -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt as _;
    let root = installation()?;
    let dir = root.path();
    let lock = fs::File::options()
        .read(true)
        .share_mode(1)
        .open(dir.join("docs/IDE.md"))?;
    let zip = package(replace::FILES)?;
    assert!(replace::install(dir, &zip, || Ok(())).is_err());
    drop(lock);
    for file in replace::FILES {
        assert_eq!(fs::read(dir.join(file))?, b"old");
    }
    Ok(())
}

#[test]
fn no_automatic_download_without_uploaded_checksum_and_canonical_tag() {
    let asset = |name: &str| Asset {
        name: name.to_owned(),
        size: 96,
        state: "uploaded".into(),
    };
    let name = "Java-Version-Manager-2.0.1-windows-x64.zip";
    let available = |tag: &str, assets| {
        let release = Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets,
        };
        select(vec![release], "2.0.0").map(|r| r.can_download())
    };
    let pair = || vec![asset(name), asset(&format!("{name}.sha256"))];
    assert_eq!(available("2.0.1", pair()), Some(false));
    assert_eq!(available("v2.0.1", vec![asset(name)]), Some(false));
    assert_eq!(available("v2.0.1", pair()), Some(true));
}

#[cfg(windows)]
#[test]
fn locked_file_during_restore_reports_a_recoverable_backup() -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt as _;
    let root = installation()?;
    let dir = root.path();
    let mut lock = None;
    let error = replace::install(dir, &package(replace::FILES)?, || {
        lock = Some(
            fs::File::options()
                .read(true)
                .share_mode(1)
                .open(dir.join("jav.cmd"))?,
        );
        Err(io::ErrorKind::TimedOut.into())
    })
    .err()
    .ok_or(io::ErrorKind::InvalidData)?;
    drop(lock);
    let failure = error
        .get_ref()
        .and_then(|e| e.downcast_ref::<replace::IncompleteRestore>())
        .ok_or(io::ErrorKind::InvalidData)?;
    assert!(
        error
            .to_string()
            .contains(&failure.backup.display().to_string())
    );
    assert_eq!(fs::read(failure.backup.join("jav.cmd"))?, b"old");
    assert_eq!(fs::read(dir.join("java-manager.exe"))?, b"old");
    Ok(())
}
