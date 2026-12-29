use super::{Environment, Inventory};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

pub(in crate::ui) struct Targets {
    homes: HashMap<PathBuf, PathBuf>,
    tools: HashMap<PathBuf, Option<PathBuf>>,
}

impl Targets {
    pub(in crate::ui) fn read(env: &Environment, inventory: &Inventory) -> Self {
        Self::resolve(
            inventory.installations.iter().map(|item| &item.home),
            env.process_home
                .iter()
                .chain(&env.user_home)
                .chain(&env.machine_home),
            env.java.iter().chain(&env.javac),
        )
    }

    fn resolve<'a>(
        homes: impl Iterator<Item = &'a PathBuf>,
        directories: impl Iterator<Item = &'a PathBuf>,
        tools: impl Iterator<Item = &'a PathBuf>,
    ) -> Self {
        let mut home_owners = HashMap::new();
        let mut tool_owners: HashMap<PathBuf, Vec<&PathBuf>> = HashMap::new();
        for home in homes {
            if let Ok(key) = home.canonicalize() {
                home_owners.insert(key, home);
            }
            for path in [home.join("bin/java.exe"), home.join("bin/javac.exe")] {
                if path.is_file()
                    && let Ok(key) = path.canonicalize()
                {
                    let owners = tool_owners.entry(key).or_default();
                    if !owners.contains(&home) {
                        owners.push(home);
                    }
                }
            }
        }
        Self {
            homes: directories
                .filter_map(|path| {
                    let key = path.canonicalize().ok()?;
                    Some((path.clone(), (*home_owners.get(&key)?).clone()))
                })
                .collect(),
            tools: tools
                .filter_map(|path| {
                    let key = path.canonicalize().ok()?;
                    let owners = tool_owners.get(&key)?;
                    let selected = Self::select_owner(path, owners, &home_owners);
                    Some((path.clone(), selected.cloned()))
                })
                .collect(),
        }
    }

    fn select_owner<'a>(
        file: &Path,
        owners: &[&'a PathBuf],
        homes: &HashMap<PathBuf, &'a PathBuf>,
    ) -> Option<&'a PathBuf> {
        if let Some(bin) = file.parent()
            && bin
                .file_name()
                .is_some_and(|part| part.eq_ignore_ascii_case("bin"))
            && let Some(root) = bin.parent()
        {
            if let Some(owner) = owners.iter().copied().find(|home| home.as_path() == root) {
                return Some(owner);
            }
            if let Ok(key) = root.canonicalize()
                && let Some(home) = homes.get(&key)
                && owners.contains(home)
            {
                return Some(*home);
            }
        }
        match owners {
            [only] => Some(*only),
            _ => None,
        }
    }

    pub(super) fn ambiguous(&self, file: &Path) -> bool {
        self.tools.get(file).is_some_and(Option::is_none)
    }
    pub(in crate::ui) fn home(&self, path: &Path) -> Option<&PathBuf> {
        self.homes.get(path)
    }

    pub(in crate::ui) fn executable(&self, path: &Path) -> Option<&PathBuf> {
        self.tools.get(path)?.as_ref()
    }
    pub(super) fn different_user(&self, process: Option<&PathBuf>, user: Option<&PathBuf>) -> bool {
        user.is_some_and(|persisted| {
            process.is_none_or(|active| {
                self.home(active).unwrap_or(active) != self.home(persisted).unwrap_or(persisted)
            })
        })
    }
}

#[test]
fn resolves_exact_tools_without_guessing_missing_or_neighboring_versions() -> std::io::Result<()> {
    let root = tempfile::tempdir()?;
    let homes = [root.path().join("jdk-21"), root.path().join("jdk-21-alt")];
    for home in &homes {
        std::fs::create_dir_all(home.join("bin"))?;
        std::fs::write(home.join("bin/java.exe"), [])?;
    }
    let compiler = homes[1].join("bin/javac.exe");
    std::fs::write(&compiler, [])?;
    let paths = [
        homes[1].join("bin/java.exe"),
        compiler,
        homes[0].join("bin/javac.exe"),
        homes[0].join("bin/.."),
        homes[0].clone(),
        homes[1].clone(),
    ];
    let targets = Targets::resolve(homes.iter(), paths.iter(), paths.iter());
    assert!(targets.home(&paths[0]).is_none());
    assert!(targets.executable(&homes[1]).is_none());
    assert_eq!(targets.executable(&paths[0]), Some(&homes[1]));
    assert_eq!(targets.executable(&paths[1]), Some(&homes[1]));
    assert!(targets.executable(&paths[2]).is_none());
    assert!(!targets.different_user(Some(&paths[3]), Some(&homes[0])));
    assert!(targets.different_user(Some(&homes[0]), Some(&homes[1])));
    assert!(targets.different_user(None, Some(&homes[0])));
    assert!(!targets.different_user(Some(&homes[0]), None));
    Ok(())
}

#[cfg(windows)]
#[test]
fn shared_bin_prefers_the_requested_home_and_blocks_ambiguous_aliases() -> std::io::Result<()> {
    let root = tempfile::tempdir()?;
    let a = root.path().join("jdk-a");
    let b = root.path().join("jdk-b");
    std::fs::create_dir_all(a.join("bin"))?;
    std::fs::create_dir_all(&b)?;
    std::fs::write(a.join("bin/java.exe"), [])?;
    for link in [r"jdk-b\bin", "alias"] {
        let result = std::process::Command::new("cmd.exe")
            .current_dir(root.path())
            .args(["/D", "/C", "mklink", "/J", link, r"jdk-a\bin"])
            .output()?;
        assert!(result.status.success(), "{result:?}");
    }
    let from_a = a.join("bin/java.exe");
    let from_b = b.join("bin/java.exe");
    let normalized = root.path().join("JDK-B/BIN/java.exe");
    let alias = root.path().join("alias/java.exe");
    let paths = [
        from_a.clone(),
        from_b.clone(),
        normalized.clone(),
        alias.clone(),
    ];
    for homes in [[&a, &b], [&b, &a]] {
        let targets = Targets::resolve(homes.into_iter(), [&b].into_iter(), paths.iter());
        assert_eq!(targets.executable(&from_b), Some(&b));
        assert_eq!(targets.executable(&from_a), Some(&a));
        assert_eq!(targets.executable(&normalized), Some(&b));
        assert_eq!(targets.home(&b), Some(&b));
        assert!(targets.executable(&alias).is_none());
        assert!(targets.ambiguous(&alias));
    }
    let unique = Targets::resolve([&a].into_iter(), std::iter::empty(), paths.iter());
    assert_eq!(unique.executable(&alias), Some(&a));
    Ok(())
}
