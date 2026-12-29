use super::Kind;
use java_manager_core::i18n::text;
use std::{
    fs::File,
    io::{self, Error, Read, Seek, SeekFrom},
    path::Path,
};

pub(super) fn validate(home: &Path, release: &str, kind: Kind) -> io::Result<()> {
    for line in release.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"').to_ascii_lowercase();
        let compatible = match key.trim() {
            "OS_ARCH" => matches!(value.as_str(), "amd64" | "x86_64" | "x64"),
            "OS_NAME" => value == "windows" || value.starts_with("windows "),
            _ => true,
        };
        if !compatible {
            return Err(Error::other(text::platform_required()));
        }
    }
    let bin = home.join("bin");
    check(&bin.join("java.exe"))?;
    if kind == Kind::Jdk {
        check(&bin.join("javac.exe"))?;
    }
    Ok(())
}

fn check(path: &Path) -> io::Result<()> {
    let mut file = File::open(path)?;
    if !executable(&mut file)? {
        return Err(Error::other(text::windows_x64(path.display())));
    }
    Ok(())
}

fn read<const N: usize>(file: &mut File) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn word(file: &mut File) -> io::Result<u16> {
    Ok(u16::from_le_bytes(read(file)?))
}
fn dword(file: &mut File) -> io::Result<u32> {
    Ok(u32::from_le_bytes(read(file)?))
}

fn executable(file: &mut File) -> io::Result<bool> {
    let length = file.metadata()?.len();
    if length < 64 || read::<2>(file)? != *b"MZ" {
        return Ok(false);
    }
    file.seek(SeekFrom::Start(60))?;
    let offset = u64::from(dword(file)?);
    if offset < 64 || offset.saturating_add(24) > length {
        return Ok(false);
    }
    file.seek(SeekFrom::Start(offset))?;
    if dword(file)? != 0x4550 || word(file)? != 0x8664 {
        return Ok(false);
    }
    let count = word(file)?;
    file.seek_relative(12)?;
    let optional = word(file)?;
    let flags = word(file)?;
    if !(1..=96).contains(&count) || flags & 0x2002 != 2 || optional < 112 {
        return Ok(false);
    }
    let table = file.stream_position()?.saturating_add(u64::from(optional));
    let end = table.saturating_add(u64::from(count).saturating_mul(40));
    if end > length || word(file)? != 0x20b {
        return Ok(false);
    }
    file.seek_relative(14)?;
    let entry = dword(file)?;
    file.seek_relative(36)?;
    let image = dword(file)?;
    let headers = dword(file)?;
    file.seek_relative(44)?;
    let directories = dword(file)?;
    if u64::from(headers) < end
        || u64::from(headers) > length
        || headers >= image
        || entry < headers
        || entry >= image
        || directories > u32::from(optional.saturating_sub(112)) / 8
    {
        return Ok(false);
    }
    file.seek(SeekFrom::Start(table))?;
    let mut has_code = false;
    for _ in 0..count {
        file.seek_relative(8)?;
        let virtual_size = dword(file)?;
        let address = dword(file)?;
        let size = dword(file)?;
        let start = dword(file)?;
        file.seek_relative(12)?;
        let characteristics = dword(file)?;
        if address < headers
            || u64::from(address).saturating_add(u64::from(virtual_size)) > u64::from(image)
            || (size > 0
                && (start < headers || u64::from(start).saturating_add(u64::from(size)) > length))
        {
            return Ok(false);
        }
        if characteristics & 0x2000_0000 != 0
            && entry
                .checked_sub(address)
                .is_some_and(|delta| delta < size && delta < virtual_size)
        {
            has_code = true;
        }
    }
    Ok(has_code)
}
