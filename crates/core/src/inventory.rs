use std::collections::HashSet;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

mod release;
use crate::{Environment, executable, expand_path, read_json};
pub use release::{Installation, Kind};

/// Independently installed runtimes and non-fatal discovery problems.
#[derive(Debug, Default, Serialize)]
#[non_exhaustive]
pub struct Inventory {
    /// One entry per physical installation, sorted by home.
    pub installations: Vec<Installation>,
    /// Unreadable optional sources and invalid metadata.
    pub warnings: Vec<String>,
}

#[derive(Deserialize)]
struct Config {
    #[serde(rename = "javaInstallPath")]
    install_path: String,
}

fn configured_root(file: &Path) -> io::Result<PathBuf> {
    let config: Config = read_json(file)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", file.display())))?;
    let root = expand_path(&config.install_path);
    if !root.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: javaInstallPath must be absolute", file.display()),
        ));
    }
    Ok(root)
}

#[derive(Default)]
struct Scanner {
    seen: HashSet<PathBuf>,
    result: Inventory,
}

impl Scanner {
    fn consider(&mut self, home: &Path) {
        if !executable(home, "java.exe").is_file() {
            return;
        }
        match home.canonicalize() {
            Ok(key) => {
                if self.seen.insert(key) {
                    let item = release::inspect(home, &mut self.result.warnings);
                    self.result.installations.push(item);
                }
            }
            Err(e) => self
                .result
                .warnings
                .push(format!("{}: {e}", home.display())),
        }
    }

    fn root(&mut self, root: &Path) -> io::Result<()> {
        if executable(root, "java.exe").is_file() {
            self.consider(root);
            return Ok(());
        }
        let entries = fs::read_dir(root)
            .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", root.display())))?;
        for entry in entries {
            match entry {
                Ok(dir)
                    if !dir.file_name().to_string_lossy().starts_with('.')
                        && dir.path().is_dir() =>
                {
                    self.consider(&dir.path());
                }
                Ok(_) => {}
                Err(e) => self
                    .result
                    .warnings
                    .push(format!("{}: {e}", root.display())),
            }
        }
        Ok(())
    }

    fn optional_root(&mut self, root: &Path) {
        if let Err(e) = self.root(root)
            && e.kind() != io::ErrorKind::NotFound
        {
            self.result.warnings.push(e.to_string());
        }
    }

    fn finish(mut self) -> Inventory {
        self.result
            .installations
            .sort_by(|a, b| a.home.cmp(&b.home));
        self.result
    }
}

/// Scan only explicit directories and the optional v1 configuration. Each directory
/// is either a Java home or the direct parent of Java homes.
///
/// # Errors
/// An explicit root must be readable and the config must specify an absolute path.
pub fn scan(roots: &[PathBuf], config: Option<&Path>) -> io::Result<Inventory> {
    let mut scanner = Scanner::default();
    for root in roots {
        scanner.root(root)?;
    }
    if let Some(path) = config {
        scanner.root(&configured_root(path)?)?;
    }
    Ok(scanner.finish())
}

/// Find installed Java runtimes using the process, Windows defaults, and common locations.
#[must_use]
pub fn default_inventory(environment: &Environment) -> Inventory {
    Inventory::discover(environment, &[])
}

impl Inventory {
    /// Search the default sources and additional Java homes or their parent folders.
    /// Missing explicit directories are reported without discarding other results.
    #[must_use]
    pub fn discover(environment: &Environment, additional: &[PathBuf]) -> Self {
        let mut scanner = Scanner::default();
        for home in [
            &environment.process_home,
            &environment.user_home,
            &environment.machine_home,
        ]
        .into_iter()
        .flatten()
        {
            scanner.consider(home);
        }

        for tool in environment.java.iter().chain(&environment.javac) {
            if let Some(bin) = tool.parent()
                && bin
                    .file_name()
                    .is_some_and(|s| s.eq_ignore_ascii_case("bin"))
                && let Some(home) = bin.parent()
            {
                scanner.consider(home);
            }
        }

        if let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            scanner.optional_root(&local.join("JavaVersionManager").join("jdks"));
        }

        if let Some(profile) = env::var_os("USERPROFILE").map(PathBuf::from) {
            scanner.optional_root(&profile.join(".jdks"));
            scanner.optional_root(&profile.join(".gradle/jdks"));
        }

        for base in ["ProgramFiles", "ProgramFiles(x86)"]
            .into_iter()
            .filter_map(env::var_os)
        {
            let base = PathBuf::from(base);
            let config = base.join("Java/scripts/config.json");
            if config.is_file() {
                match configured_root(&config) {
                    Ok(root) => scanner.optional_root(&root),
                    Err(e) => scanner.result.warnings.push(e.to_string()),
                }
            }
            for folder in [
                "Java",
                "Zulu",
                "Eclipse Adoptium",
                "Amazon Corretto",
                "BellSoft",
                "Microsoft",
            ] {
                scanner.optional_root(&base.join(folder));
            }
        }
        for root in additional {
            if let Err(error) = scanner.root(root) {
                scanner.result.warnings.push(error.to_string());
            }
        }
        scanner.finish()
    }
}

#[test]
fn extra_roots_extend_default_sources_and_keep_only_one_copy_per_home() -> io::Result<()> {
    let fixture = tempfile::tempdir()?;
    let initial = fixture.path().join("initial");
    let extra = fixture.path().join("extra");
    let missing = fixture.path().join("missing");
    for home in [&initial, &extra] {
        fs::create_dir_all(home.join("bin"))?;
        fs::write(home.join("bin/java.exe"), [])?;
    }
    let environment = Environment {
        process_home: Some(initial.clone()),
        user_home: None,
        machine_home: None,
        java: Vec::new(),
        javac: Vec::new(),
    };

    let inventory = Inventory::discover(
        &environment,
        &[missing.clone(), fixture.path().to_owned(), extra.clone()],
    );
    let local: Vec<_> = inventory
        .installations
        .iter()
        .filter(|item| item.home.starts_with(fixture.path()))
        .map(|item| &item.home)
        .collect();
    assert_eq!(local, [&extra, &initial]);
    assert!(
        inventory
            .warnings
            .iter()
            .any(|message| message.contains(&missing.display().to_string()))
    );
    Ok(())
}
