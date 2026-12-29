use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
};
use tempfile::NamedTempFile;

const TABLE: &str = "jdk.table.xml";

pub(super) fn discover() -> io::Result<Vec<PathBuf>> {
    let base = env::var_os("APPDATA").ok_or_else(|| io::Error::other("APPDATA не задан"))?;
    let base = PathBuf::from(base).join("JetBrains");
    if !base.try_exists()? {
        return Ok(vec![]);
    }
    let mut files = Vec::new();
    for dir in fs::read_dir(base)? {
        let dir = dir?;
        if dir.file_type()?.is_dir() {
            let file = dir.path().join("options").join(TABLE);
            if file.try_exists()? {
                files.push(file);
            }
        }
    }
    files.sort();
    Ok(files)
}

pub(super) fn local(path: &Path) -> bool {
    path.is_absolute()
        && path.components().all(|part| match part {
            Component::Prefix(prefix) => matches!(prefix.kind(), std::path::Prefix::Disk(_)),
            Component::RootDir => true,
            Component::Normal(name) => !name.to_string_lossy().contains(':'),
            Component::ParentDir | Component::CurDir => false,
        })
}

fn read(path: &Path) -> io::Result<String> {
    if !local(path) {
        return Err(io::Error::other("Нужен абсолютный локальный путь"));
    }
    for part in path.ancestors() {
        let meta = part.symlink_metadata()?;
        #[cfg(windows)]
        let link = {
            use std::os::windows::fs::MetadataExt;
            meta.file_attributes() & 0x400 != 0
        };
        #[cfg(not(windows))]
        let link = meta.is_symlink();
        if link || (part == path && !meta.is_file()) {
            return Err(io::Error::other("Ссылки и специальные файлы запрещены"));
        }
    }
    fs::read_to_string(path)
}

pub(super) fn table(path: &Path) -> io::Result<String> {
    if path.file_name().and_then(|s| s.to_str()) != Some(TABLE) {
        return Err(io::Error::other("Выберите jdk.table.xml"));
    }
    read(path)
}

fn backup_prefix(before: &str, after: &str) -> String {
    format!(
        "{TABLE}.{}.{}.",
        hex::encode(Sha256::digest(before)),
        hex::encode(Sha256::digest(after))
    )
}

pub(super) fn restore(path: &Path, current: &str, backup: &Path) -> io::Result<String> {
    if backup.parent() != path.parent() {
        return Err(io::Error::other("Копия должна находиться рядом с таблицей"));
    }
    let original = read(backup)?;
    let name = backup
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if !name.starts_with(&backup_prefix(&original, current))
        || !backup
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("bak"))
    {
        return Err(io::Error::other("Таблица или резервная копия изменена"));
    }
    Ok(original)
}

pub(super) fn replace(path: &Path, before: &str, after: &str) -> io::Result<PathBuf> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("Нет каталога"))?;
    let _lock = tempfile::Builder::new()
        .prefix(".set-java-ide.lock")
        .rand_bytes(0)
        .tempfile_in(dir)?;
    let mut next = NamedTempFile::new_in(dir)?;
    next.write_all(after.as_bytes())?;
    next.as_file().sync_all()?;
    let mut copy = tempfile::Builder::new()
        .prefix(&backup_prefix(before, after))
        .suffix(".bak")
        .tempfile_in(dir)?;
    copy.write_all(before.as_bytes())?;
    copy.as_file().sync_all()?;
    if table(path)? != before {
        return Err(io::Error::other("Таблица изменилась во время операции"));
    }
    let (_, backup) = copy.keep()?;
    next.persist(path)?;
    Ok(backup)
}

#[test]
fn backup_prefix_keeps_the_existing_lowercase_hash_format() {
    assert_eq!(
        backup_prefix("", "abc"),
        concat!(
            "jdk.table.xml.",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855.",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad."
        )
    );
}
