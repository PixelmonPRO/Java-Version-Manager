use java_manager_core::i18n::{Language, text};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAX_BYTES: usize = 64 * 1024;
const MAX_FOLDERS: usize = 32;

pub(in crate::ui) const SUPPLIERS: [(&str, &str); 6] = [
    ("Temurin", "temurin"),
    ("Zulu", "zulu"),
    ("Corretto", "corretto"),
    ("Liberica", "liberica"),
    ("GraalVM", "graalvm"),
    ("GraalVM CE", "graalvm-ce"),
];
pub(in crate::ui) const VERSIONS: [u16; 6] = [8, 11, 17, 21, 25, 26];

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub(in crate::ui) struct Choice {
    pub(in crate::ui) vendor: &'static str,
    pub(in crate::ui) version: u16,
    pub(in crate::ui) kind: &'static str,
    pub(in crate::ui) fx: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredChoice {
    vendor: String,
    version: u16,
    kind: String,
    fx: bool,
}

impl<'de> Deserialize<'de> for Choice {
    fn deserialize<D: serde::Deserializer<'de>>(source: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;
        let input = StoredChoice::deserialize(source)?;
        let vendor = SUPPLIERS
            .into_iter()
            .find_map(|(_, id)| (id == input.vendor).then_some(id))
            .ok_or_else(|| D::Error::custom(text::unknown_supplier()))?;
        let kind = match input.kind.as_str() {
            "jdk" => "jdk",
            "jre" => "jre",
            _ => return Err(D::Error::custom(text::kind_required())),
        };
        if !VERSIONS.contains(&input.version) {
            return Err(D::Error::custom(text::unknown_version()));
        }
        Ok(Self {
            vendor,
            version: input.version,
            kind,
            fx: input.fx,
        })
    }
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            vendor: "temurin",
            version: 21,
            kind: "jdk",
            fx: false,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub(in crate::ui) struct Profile {
    pub(in crate::ui) name: String,
    pub(in crate::ui) alias: String,
    pub(in crate::ui) group: String,
    pub(in crate::ui) tags: String,
    pub(in crate::ui) note: String,
    pub(in crate::ui) favorite: bool,
    pub(in crate::ui) hidden: bool,
}
impl Profile {
    pub(in crate::ui) fn fields(&self) -> [&str; 5] {
        [&self.name, &self.alias, &self.group, &self.tags, &self.note]
    }
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub(in crate::ui) enum Order {
    #[default]
    Active,
    Favorite,
    Vendor,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub(in crate::ui) enum Visibility {
    #[default]
    All,
    Jdk,
    Jre,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub(in crate::ui) enum Terminal {
    #[default]
    Cmd,
    PowerShell,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub(in crate::ui) enum Motion {
    #[default]
    System,
    On,
    Off,
}

fn read_language<'de, D: serde::Deserializer<'de>>(
    source: D,
) -> Result<Option<Language>, D::Error> {
    Ok(Option::<String>::deserialize(source)?
        .as_deref()
        .and_then(Language::from_tag))
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Preferences {
    version: u32,
    #[serde(
        default,
        deserialize_with = "read_language",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) language: Option<Language>,
    pub(super) light_theme: bool,
    pub(super) compact_rows: bool,
    #[serde(default)]
    pub(super) motion: Motion,
    pub(super) check_updates_on_startup: bool,
    pub(super) search_folders: Vec<PathBuf>,
    #[serde(default)]
    pub(super) profiles: std::collections::BTreeMap<PathBuf, Profile>,
    #[serde(default)]
    pub(super) order: Order,
    #[serde(default)]
    pub(super) visibility: Visibility,
    #[serde(default)]
    pub(super) terminal: Terminal,
    #[serde(default)]
    pub(super) catalog: Choice,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            version: 1,
            language: None,
            light_theme: false,
            compact_rows: false,
            motion: Motion::System,
            check_updates_on_startup: false,
            search_folders: Vec::new(),
            profiles: std::collections::BTreeMap::new(),
            order: Order::Active,
            visibility: Visibility::All,
            terminal: Terminal::Cmd,
            catalog: Choice::default(),
        }
    }
}

#[derive(Debug)]
enum SettingError {
    Invalid(fn() -> &'static str),
    Json(usize, usize),
}

impl std::fmt::Display for SettingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) => f.write_str(message()),
            Self::Json(line, column) => f.write_str(&text::bad_json(line, column)),
        }
    }
}

impl std::error::Error for SettingError {}

fn invalid(message: fn() -> &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, SettingError::Invalid(message))
}

impl Preferences {
    pub(super) fn alias_conflict(&self, target: &Path, alias: &str) -> Option<String> {
        if alias.is_empty() {
            return None;
        }
        let folded = alias.to_lowercase();
        let (owner, profile) = self
            .profiles
            .iter()
            .find(|(key, p)| key.as_path() != target && p.alias.to_lowercase() == folded)?;
        Some(text::alias_taken(
            &profile.alias,
            &profile.name,
            owner.display(),
        ))
    }

    pub(super) fn release_alias(&mut self, home: &Path, alias: &str) -> bool {
        let Some(profile) = self.profiles.get_mut(home) else {
            return false;
        };
        if alias.is_empty() || profile.alias != alias {
            return false;
        }
        profile.alias.clear();
        if *profile == Profile::default() {
            self.profiles.remove(home);
        }
        true
    }

    pub(super) fn validate(&self) -> io::Result<()> {
        if self.version != 1 {
            return Err(invalid(text::settings_version));
        }
        let mut aliases = std::collections::HashSet::new();
        for (home, profile) in &self.profiles {
            let alias = &profile.alias;
            if !alias.is_empty() {
                if alias.chars().count() > 64
                    || !alias.chars().any(char::is_alphabetic)
                    || !alias
                        .chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
                {
                    return Err(invalid(text::alias_format));
                }
                if !aliases.insert(alias.to_lowercase()) {
                    return Err(invalid(text::duplicate_alias));
                }
            }
            if !home.is_absolute() || home.to_str().is_none_or(|s| s.contains('\0')) {
                return Err(invalid(text::invalid_profile_path));
            }
            if profile
                .fields()
                .iter()
                .any(|field| field.chars().count() > 512 || field.contains(char::is_control))
            {
                return Err(invalid(text::field_limit));
            }
        }
        if self.search_folders.len() > MAX_FOLDERS {
            return Err(invalid(text::folder_limit));
        }
        for (i, path) in self.search_folders.iter().enumerate() {
            if !path.is_absolute() || path.to_str().is_none_or(|s| s.contains('\0')) {
                return Err(invalid(text::absolute_folder));
            }
            if self.search_folders.iter().take(i).any(|p| p == path) {
                return Err(invalid(text::duplicate_folder));
            }
        }
        Ok(())
    }
}

pub(super) struct Store {
    path: PathBuf,
    original: Option<Vec<u8>>,
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut bytes = Vec::new();
    file.take(u64::try_from(MAX_BYTES.saturating_add(1)).map_err(io::Error::other)?)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err(invalid(text::settings_too_large));
    }
    Ok(Some(bytes))
}

impl Store {
    pub(super) fn local() -> io::Result<(Self, Preferences)> {
        let root = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or_else(|| invalid(text::no_local_app_data))?;
        Self::open(root.join("JavaVersionManager").join("settings.json"))
    }

    fn open(path: PathBuf) -> io::Result<(Self, Preferences)> {
        let original = read(&path)?;
        let prefs: Preferences = match &original {
            None => Preferences::default(),
            Some(bytes) => serde_json::from_slice(bytes).map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    SettingError::Json(error.line(), error.column()),
                )
            })?,
        };
        prefs.validate()?;
        Ok((Self { path, original }, prefs))
    }

    pub(super) fn save(&mut self, prefs: &Preferences) -> io::Result<()> {
        prefs.validate()?;
        let bytes = serde_json::to_vec_pretty(prefs)?;
        if bytes.len() > MAX_BYTES {
            return Err(invalid(text::settings_too_large));
        }
        let dir = self
            .path
            .parent()
            .ok_or_else(|| invalid(text::no_settings_dir))?;
        fs::create_dir_all(dir)?;
        // Lock a stable sibling because replacing settings.json changes its file identity.
        let guard = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.path.with_extension("lock"))?;
        guard.try_lock().map_err(io::Error::other)?;
        if read(&self.path)? != self.original {
            return Err(invalid(text::settings_changed));
        }
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(&bytes)?;
        file.as_file().sync_all()?;
        file.persist(&self.path)?;
        self.original = Some(bytes);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
