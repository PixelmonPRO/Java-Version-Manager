use clap::Args;
use java_manager_core::{Installation, Inventory};
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
};

#[derive(Args)]
pub(super) struct Search {
    #[arg(long, value_name = "DIR", help = "Искать только в этих каталогах")]
    root: Vec<PathBuf>,
    #[arg(
        long,
        value_name = "FILE",
        help = "Использовать config.json v1 вместо автопоиска"
    )]
    config: Option<PathBuf>,
}

impl Search {
    pub(super) fn inventory(&self) -> io::Result<Inventory> {
        java_manager_core::discover(&self.root, self.config.as_deref())
    }

    pub(super) fn select(&self, selector: &str) -> io::Result<Installation> {
        let settings = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map(|p| p.join("JavaVersionManager/settings.json"));
        self.select_with_aliases(selector, settings.as_deref())
    }

    fn select_with_aliases(
        &self,
        selector: &str,
        settings: Option<&Path>,
    ) -> io::Result<Installation> {
        let select =
            |name: &str| java_manager_core::select(name, &self.root, self.config.as_deref());
        let explicit = selector.strip_prefix('@');
        let alias = explicit.unwrap_or(selector);
        let valid = alias.chars().count() <= 64
            && alias.chars().any(char::is_alphabetic)
            && alias
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'));
        let missing = if explicit.is_some() {
            if !valid {
                return Err(io::Error::other("Некорректный псевдоним Java"));
            }
            io::Error::new(io::ErrorKind::NotFound, "Псевдоним Java не найден")
        } else {
            match select(selector) {
                Err(e) if valid && e.kind() == io::ErrorKind::NotFound => e,
                result => return result,
            }
        };
        let Some(file) = settings else {
            return Err(missing);
        };
        let Some(home) = alias_home(file, alias)? else {
            return Err(missing);
        };
        let mut item = select(&home)?;
        #[cfg(windows)]
        if let Some(path) = item
            .home
            .to_str()
            .and_then(|path| path.strip_prefix(r"\\?\"))
            .map(Path::new)
            && path.is_absolute()
            && matches!(path.components().next(), Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(), std::path::Prefix::Disk(_)))
            && path
                .canonicalize()
                .is_ok_and(|resolved| resolved == item.home)
        {
            item.home = path.to_owned();
        }
        Ok(item)
    }

    pub(super) fn resolve(&self, project: &Path) -> io::Result<Installation> {
        java_manager_core::resolve(project, &self.root, self.config.as_deref())
    }
}

#[derive(serde::Deserialize)]
struct Preferences {
    version: u32,
    #[serde(default)]
    profiles: std::collections::BTreeMap<String, Profile>,
}

#[derive(serde::Deserialize)]
struct Profile {
    #[serde(default)]
    alias: String,
}

fn alias_home(path: &Path, alias: &str) -> io::Result<Option<String>> {
    const LIMIT: u64 = 64 * 1024;
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut bytes = Vec::new();
    let size = file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if u64::try_from(size).map_err(io::Error::other)? > LIMIT {
        return Err(io::Error::other("Размер settings.json превышает 64 КиБ"));
    }
    let prefs: Preferences = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    if prefs.version != 1 {
        return Err(io::Error::other("Неизвестная версия settings.json"));
    }
    let name = alias.to_lowercase();
    let mut matches = prefs
        .profiles
        .into_iter()
        .filter(|(_, p)| p.alias.to_lowercase() == name);
    let Some((home, _)) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Err(io::Error::other(
            "Псевдоним относится к нескольким установкам",
        ));
    }
    if !Path::new(&home).is_absolute() || home.contains(char::is_control) || home.contains(';') {
        return Err(io::Error::other("Недопустимый путь псевдонима"));
    }
    Ok(Some(home))
}

#[test]
fn aliases_preserve_precedence_scope_and_reject_ambiguous_or_stale_profiles() -> io::Result<()> {
    use std::fs;
    let dir = tempfile::tempdir()?;
    let named = dir.path().join("build");
    let aliased = dir.path().join("other");
    for home in [&named, &aliased] {
        fs::create_dir_all(home.join("bin"))?;
        fs::write(home.join("bin/java.exe"), [])?;
    }
    let file = dir.path().join("settings.json");
    let search = Search {
        root: vec![dir.path().into()],
        config: None,
    };
    let select = |name| search.select_with_aliases(name, Some(&file));
    let save = |first: &str, second: &str| {
        fs::write(
            &file,
            serde_json::json!({
                "version": 1, "profiles": {
                    (named.to_string_lossy()): {"alias": first},
                    (aliased.to_string_lossy()): {"alias": second}
                }
            })
            .to_string(),
        )
    };
    save("test", "build")?;
    assert_eq!(select("build")?.home, named);
    assert_eq!(select("@BUILD")?.home, aliased);
    assert_eq!(select("TEST")?.home, named);
    let canonical = aliased.canonicalize()?;
    fs::write(
        &file,
        serde_json::json!({
            "version": 1, "profiles": { (canonical.to_string_lossy()): {"alias": "build25"} }
        })
        .to_string(),
    )?;
    let unrestricted = Search {
        root: Vec::new(),
        config: None,
    };
    let resolved = unrestricted
        .select_with_aliases("@build25", Some(&file))?
        .home;
    assert_eq!(resolved.canonicalize()?, canonical);
    #[cfg(windows)]
    assert!(!resolved.to_string_lossy().starts_with(r"\\?\"));
    save("test", "build")?;
    let restricted = Search {
        root: vec![named.clone()],
        config: None,
    };
    assert!(
        restricted
            .select_with_aliases("@build", Some(&file))
            .is_err()
    );
    save("Build", "build")?;
    assert!(select("@build").is_err());
    save("test", "build")?;
    fs::remove_file(aliased.join("bin/java.exe"))?;
    assert!(select("@build").is_err());
    fs::write(&file, vec![b' '; 65537])?;
    assert!(select("@test").is_err_and(|e| e.to_string().contains("64 КиБ")));
    assert_eq!(select("build")?.home, named);
    Ok(())
}
