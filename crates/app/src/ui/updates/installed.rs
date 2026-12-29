use crate::ui::settings::Choice;
use java_manager_core::{Environment, Inventory, i18n::text};
use java_manager_packages::{
    ExternalJava, ExternalStatus, ManagedJava, Selection, UpdatePlan, managed_java,
};
use std::{
    collections::{HashMap, HashSet},
    io,
    path::PathBuf,
};

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Java {
    Managed(Box<ManagedJava>),
    External(ExternalJava),
}

pub(super) enum Outcome {
    Managed(Option<Box<UpdatePlan>>),
    External { version: String, newer: bool },
    Missing,
}

pub(super) type Cache = HashMap<Selection, io::Result<Option<String>>>;

impl Java {
    pub(super) fn managed(&self) -> Option<&ManagedJava> {
        match self {
            Self::Managed(java) => Some(java),
            Self::External(_) => None,
        }
    }
    pub(super) fn path(&self) -> PathBuf {
        match self {
            Self::Managed(java) => java.path(),
            Self::External(java) => java.home.clone(),
        }
    }
    pub(super) fn version(&self) -> &str {
        match self {
            Self::Managed(java) => java.version(),
            Self::External(java) if java.version.is_empty() => text::unknown_release(),
            Self::External(java) => &java.version,
        }
    }
    pub(super) fn label(&self) -> String {
        match self {
            Self::Managed(java) => java.label(),
            Self::External(java) => java.label.clone(),
        }
    }
    pub(super) fn offline(&self) -> Option<&'static str> {
        match self {
            Self::Managed(java) => (!java.online()).then(text::local_build),
            Self::External(java) => match java.status {
                ExternalStatus::Supported(_) => None,
                ExternalStatus::Unknown => Some(text::updates_unknown()),
                ExternalStatus::Platform => Some(text::updates_platform()),
                ExternalStatus::Unsupported => Some(text::updates_unsupported()),
            },
        }
    }
    pub(super) fn backup(&self) -> Option<(&str, &str)> {
        self.managed()?.backup()
    }
    pub(super) fn check(&self, cache: &mut Cache) -> io::Result<Outcome> {
        let java = match self {
            Self::Managed(managed) => {
                return managed
                    .check()
                    .map(|plan| Outcome::Managed(plan.map(Box::new)));
            }
            Self::External(java) => java,
        };
        let ExternalStatus::Supported(selection) = &java.status else {
            return Ok(Outcome::Missing);
        };
        let result = cache
            .entry(selection.clone())
            .or_insert_with(|| selection.latest_version());
        match result {
            Err(e) => Err(io::Error::new(e.kind(), e.to_string())),
            Ok(None) => Ok(Outcome::Missing),
            Ok(Some(version)) => Ok(Outcome::External {
                newer: java.newer(version)?,
                version: version.clone(),
            }),
        }
    }
}

pub(super) struct Package {
    pub(super) java: Java,
    pub(super) check: Option<io::Result<Outcome>>,
}
impl Package {
    pub(super) fn plan(&self) -> Option<&UpdatePlan> {
        match self.check.as_ref()? {
            Ok(Outcome::Managed(plan)) => plan.as_deref(),
            _ => None,
        }
    }
    pub(super) fn choice(&self) -> Option<Choice> {
        let Java::External(java) = &self.java else {
            return None;
        };
        if !matches!(self.check, Some(Ok(Outcome::External { newer: true, .. }))) {
            return None;
        }
        let (vendor, version, kind, fx) = java.choice()?;
        Some(Choice {
            vendor,
            version,
            kind,
            fx,
        })
    }
    pub(super) fn available(&self) -> bool {
        self.plan().is_some() || self.choice().is_some()
    }
}

pub(super) fn scan(folders: &[PathBuf]) -> Vec<io::Result<Java>> {
    let mut entries = managed_java()
        .unwrap_or_else(|e| vec![Err(e)])
        .into_iter()
        .map(|item| item.map(|java| Java::Managed(Box::new(java))))
        .collect::<Vec<_>>();
    match Environment::capture() {
        Ok(env) => append_external(&mut entries, Inventory::discover(&env, folders)),
        Err(error) => entries.push(Err(error)),
    }
    entries
}

fn append_external(entries: &mut Vec<io::Result<Java>>, inventory: Inventory) {
    let managed: HashSet<_> = entries
        .iter()
        .flatten()
        .filter_map(|java| java.path().canonicalize().ok())
        .collect();
    for item in inventory.installations {
        if item
            .home
            .canonicalize()
            .is_ok_and(|home| managed.contains(&home))
        {
            continue;
        }
        entries.push(
            ExternalJava::inspect(&item)
                .map(Java::External)
                .map_err(|e| io::Error::new(e.kind(), format!("{} · {e}", item.home.display()))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn external(home: &str, version: &str, selection: &Selection) -> Java {
        Java::External(ExternalJava {
            home: home.into(),
            version: version.into(),
            label: "Azul Zulu".into(),
            status: ExternalStatus::Supported(selection.clone()),
        })
    }

    #[test]
    fn one_catalog_response_compares_each_home_without_write_actions() -> io::Result<()> {
        let selection = Selection::windows("zulu", 8, "jre", true)?;
        let mut cache = Cache::from([(selection.clone(), Ok(Some("8.0.492".into())))]);
        for (home, version, available) in [("a", "1.8.0_482", true), ("b", "1.8.0_492", false)] {
            let java = external(home, version, &selection);
            let check = Some(java.check(&mut cache));
            let package = Package { java, check };
            assert_eq!(package.available(), available);
            assert_eq!(
                package.choice(),
                available.then_some(Choice {
                    vendor: "zulu",
                    version: 8,
                    kind: "jre",
                    fx: true
                })
            );
            assert!(package.plan().is_none());
            assert!(package.java.backup().is_none());
        }
        let java = external("a", "1.8.0_482", &selection);
        cache.insert(selection.clone(), Ok(None));
        assert!(matches!(java.check(&mut cache)?, Outcome::Missing));
        cache.insert(selection, Err(io::Error::other("offline")));
        assert!(java.check(&mut cache).is_err());
        assert_eq!(cache.len(), 1);
        Ok(())
    }

    #[test]
    fn refresh_retains_results_only_for_an_unchanged_home() -> io::Result<()> {
        let selection = Selection::windows("zulu", 8, "jre", true)?;
        let mut updates = super::super::Updates::default();
        let a = external("a", "1.8.0_482", &selection);
        let b = external("b", "1.8.0_492", &selection);
        updates.packages.push(Package {
            java: a.clone(),
            check: Some(Ok(Outcome::External {
                version: "8.0.492".into(),
                newer: true,
            })),
        });
        assert!(updates.receive(0, vec![Ok(b), Ok(a)]));
        assert_eq!(updates.selected, 0);
        assert!(updates.selected().is_some_and(Package::available));
        updates.preview(0, super::super::Preview::Update);
        assert!(!updates.previewing());
        assert!(updates.receive(0, vec![Ok(external("a", "1.8.0_492", &selection))]));
        assert!(updates.selected().is_some_and(|p| p.check.is_none()));
        Ok(())
    }

    #[test]
    fn rank_only_after_check_and_keep_selection_when_inventory_changes() -> io::Result<()> {
        use super::super::{Check, Updates};
        let selection = Selection::windows("zulu", 8, "jre", true)?;
        let mut updates = Updates::default();
        let a = external("a", "1.8.0_492", &selection);
        let b = external("b", "1.8.0_482", &selection);
        let mut unsupported = external("c", "1.8.0_482", &selection);
        if let Java::External(java) = &mut unsupported {
            java.status = ExternalStatus::Unsupported;
        }
        let order = |updates: &Updates| {
            updates
                .packages
                .iter()
                .map(|p| p.java.path())
                .collect::<Vec<_>>()
        };
        assert!(updates.receive(
            0,
            vec![Ok(unsupported.clone()), Ok(a.clone()), Ok(b.clone())]
        ));
        assert_eq!(order(&updates), ["a", "b", "c"].map(PathBuf::from));
        assert_eq!(updates.summary(), None);
        updates.check = Check::Running;
        updates.selected = 2;
        let mut cache = Cache::from([(selection.clone(), Ok(Some("8.0.492".into())))]);
        for entry in &mut updates.packages {
            if entry.java.offline().is_none() {
                entry.check = Some(entry.java.check(&mut cache));
            }
        }
        assert_eq!(updates.summary(), None);
        assert_eq!(order(&updates), ["a", "b", "c"].map(PathBuf::from));
        assert!(!updates.finish_check());
        assert_eq!(order(&updates), ["b", "a", "c"].map(PathBuf::from));
        assert_eq!(updates.selected, 0);
        assert_eq!(updates.summary(), Some(1));
        updates.selected = 1;
        let new_home = external("d", "1.8.0_492", &selection);
        assert!(updates.receive(0, vec![Ok(new_home), Ok(a.clone()), Ok(b.clone())]));
        assert_eq!(updates.selected, 2);
        assert!(updates.selected().is_some_and(|p| p.java == a));
        assert_eq!(updates.summary(), Some(1));
        updates.check = Check::Running;
        assert!(updates.receive(0, vec![Ok(a), Ok(b), Ok(unsupported)]));
        assert_eq!(order(&updates), ["b", "a", "c"].map(PathBuf::from));
        assert_eq!(updates.selected, 1);
        assert!(updates.packages.iter().all(|entry| entry.check.is_none()));
        assert_eq!(updates.summary(), None);
        Ok(())
    }

    #[test]
    fn zero_requires_a_completed_version_comparison() -> io::Result<()> {
        let mut updates = super::super::Updates::default();
        assert_eq!(updates.summary(), None);
        let selection = Selection::windows("zulu", 8, "jre", false)?;
        for (check, expected) in [
            (None, None),
            (Some(Err(io::Error::other("network"))), None),
            (Some(Ok(Outcome::Missing)), None),
            (
                Some(Ok(Outcome::External {
                    version: "8.0.492".into(),
                    newer: false,
                })),
                Some(0),
            ),
        ] {
            updates.packages = vec![Package {
                java: external("a", "1.8.0_492", &selection),
                check,
            }];
            assert_eq!(updates.summary(), expected);
        }
        Ok(())
    }
}
