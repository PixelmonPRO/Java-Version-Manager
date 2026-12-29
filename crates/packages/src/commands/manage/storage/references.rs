use super::{Error, Path, PathBuf, io, tree};
use java_manager_core::Environment;
use java_manager_core::i18n::text;

pub(in crate::commands::manage) fn ensure_unused(home: &Path) -> io::Result<()> {
    let target = home.canonicalize()?;
    References::capture()?.check(|path| {
        path.starts_with(home) || path.canonicalize().is_ok_and(|p| p.starts_with(&target))
    })?;
    tree::available(home)
}

struct References {
    process_home: Option<PathBuf>,
    jdk_home: Option<PathBuf>,
    user_home: Option<PathBuf>,
    machine_home: Option<PathBuf>,
    process_paths: Vec<PathBuf>,
    persistent: io::Result<Vec<PathBuf>>,
}

impl References {
    fn capture() -> io::Result<Self> {
        let env = Environment::capture()?;
        let mut process_paths = env.java;
        process_paths.extend(env.javac);
        process_paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        Ok(Self {
            process_home: env.process_home,
            jdk_home: std::env::var_os("JDK_HOME").map(PathBuf::from),
            user_home: env.user_home,
            machine_home: env.machine_home,
            process_paths,
            #[cfg(windows)]
            persistent: java_manager_core::defaults::persistent_paths(),
            #[cfg(not(windows))]
            persistent: Ok(Vec::new()),
        })
    }

    fn check(self, contains: impl Fn(&Path) -> bool) -> io::Result<()> {
        for (path, label) in [
            (self.process_home, text::process_home()),
            (self.jdk_home, text::process_jdk()),
            (self.user_home, text::user_home()),
            (self.machine_home, text::system_home()),
        ] {
            if path.as_deref().is_some_and(&contains) {
                return Err(Error::other(text::removal_blocked(label)));
            }
        }
        if self.process_paths.iter().any(|path| contains(path)) {
            return Err(Error::other(text::active_path()));
        }
        if let Some(path) = self.persistent?.iter().find(|path| contains(path)) {
            return Err(Error::other(text::saved_reference(path.display())));
        }
        Ok(())
    }
}

#[test]
fn active_homes_and_shadowed_tool_block_removal() -> io::Result<()> {
    let home = Path::new("work");
    let contains = |path: &Path| path.starts_with(home);
    let unrelated = || References {
        process_home: None,
        jdk_home: None,
        user_home: None,
        machine_home: None,
        process_paths: vec!["work-old/bin/java.exe".into()],
        persistent: Ok(vec!["work-old/bin".into()]),
    };
    unrelated().check(contains)?;
    for refs in [
        References {
            process_home: Some(home.into()),
            ..unrelated()
        },
        References {
            jdk_home: Some(home.into()),
            ..unrelated()
        },
        References {
            user_home: Some(home.into()),
            ..unrelated()
        },
        References {
            machine_home: Some(home.into()),
            ..unrelated()
        },
        References {
            process_paths: vec!["other/bin/java.exe".into(), home.join("bin/java.exe")],
            ..unrelated()
        },
        References {
            persistent: Ok(vec![home.join("bin")]),
            ..unrelated()
        },
    ] {
        assert!(refs.check(contains).is_err());
    }
    let unresolved = References {
        persistent: Err(io::ErrorKind::InvalidData.into()),
        ..unrelated()
    };
    assert!(
        unresolved
            .check(contains)
            .is_err_and(|e| e.kind() == io::ErrorKind::InvalidData)
    );
    Ok(())
}
