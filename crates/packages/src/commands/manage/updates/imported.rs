use super::{Version, present, version::runtime_from};
use crate::commands::{Selection, Vendor, archive};
use java_manager_core::i18n::text;
use std::{
    io::{self, Error},
    path::Path,
};

#[derive(serde::Deserialize)]
struct Legacy {
    #[serde(rename = "fullVersion")]
    version: Option<String>,
}

pub(in crate::commands::manage) fn inspect_import(
    home: &Path,
) -> io::Result<(String, String, Selection)> {
    let release = if present(&home.join("release"))? {
        archive::read_release(home)?
    } else {
        String::new()
    };
    let legacy = if present(&home.join(".jvm_meta.json"))? {
        let text = archive::read_metadata(home, ".jvm_meta.json")?;
        serde_json::from_str::<Legacy>(&text)?.version
    } else {
        None
    };
    let java = archive::release_version(&release)
        .or(legacy.as_deref())
        .ok_or_else(|| Error::other(text::no_release_version()))?;
    let runtime = runtime_from(&release, java)?;
    let actual = Version::read(&runtime)?;
    if let Some(raw) = legacy.as_deref() {
        let version = Version::read(raw)?;
        if !version.matches_archive(actual) && !actual.matches_archive(version) {
            return Err(Error::other(text::metadata_mismatch()));
        }
    }
    let selection = Selection {
        version: actual.major()?,
        kind: archive::launchers(home, &release)?,
        vendor: Vendor::Imported,
        fx: false,
    };
    Ok((java.to_owned(), runtime, selection))
}
