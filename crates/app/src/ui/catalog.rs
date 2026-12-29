mod view;

use super::{Action, Manager, activity::Transfer, settings::Choice};
use gpui_kit::{AppContext as _, Context, Task};
use java_manager_packages::{InstallPlan, InstallProgress, Selection};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

impl Choice {
    fn preview(self) -> io::Result<InstallPlan> {
        let selection = Selection::windows(self.vendor, self.version, self.kind, self.fx)?;
        let suffix = if self.fx { "-fx" } else { "" };
        selection.preview_install(format!(
            "{}-{}-{}{suffix}",
            self.vendor, self.kind, self.version
        ))
    }
}

#[derive(Default)]
pub(super) struct Catalog {
    choice: Choice,
    status: Status,
    lookup: Option<Task<()>>,
}

#[derive(Default)]
enum Status {
    #[default]
    Idle,
    Busy(Option<InstallProgress>),
    Preview(Box<InstallPlan>),
    Installed {
        path: PathBuf,
        key: Option<PathBuf>,
    },
    Error(io::Error),
}

// A scan can recover the full destination even when the first canonicalization failed.
// Only the Windows verbatim prefix may differ. Never trust the displayed path alone.
fn same_destination(path: &Path, actual: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::path::{
            Component::Prefix,
            Prefix::{Disk, UNC, VerbatimDisk, VerbatimUNC},
        };
        let mut expected = path.components();
        let mut scanned = actual.components();
        if let (Some(Prefix(a)), Some(Prefix(b))) = (expected.next(), scanned.next()) {
            return match (a.kind(), b.kind()) {
                (Disk(x), VerbatimDisk(y)) => x == y,
                (UNC(host, share), VerbatimUNC(h, s)) => host == h && share == s,
                _ => a == b,
            } && expected.eq(scanned);
        }
    }
    path == actual
}

impl Status {
    fn installed(path: PathBuf) -> Self {
        let key = path.canonicalize().ok();
        Self::Installed { path, key }
    }

    fn target<'a>(
        &self,
        scanning: bool,
        keys: Option<&'a HashMap<PathBuf, PathBuf>>,
    ) -> Option<&'a PathBuf> {
        let Self::Installed { path, key } = self else {
            return None;
        };
        if scanning {
            return None;
        }
        let keys = keys?;
        let matches = |actual: &Path| {
            key.as_deref().map_or_else(
                || same_destination(path, actual),
                |expected| actual == expected,
            )
        };
        if let Some((home, actual)) = keys.get_key_value(path) {
            return matches(actual).then_some(home);
        }
        keys.iter()
            .find_map(|(home, actual)| matches(actual).then_some(home))
    }
}

impl Manager {
    pub(super) fn installed_home(&self) -> Option<&PathBuf> {
        self.catalog.status.target(
            self.scan.is_some(),
            self.snapshot().map(|snapshot| &snapshot.keys),
        )
    }

    pub(super) fn catalog_key(&self, ctrl: bool, key: &str) -> Option<Action> {
        match (ctrl, key, &self.catalog.status) {
            (false, "escape", Status::Busy(None) | Status::Preview(_)) => {
                Some(Action::CancelPreview)
            }
            (_, _, Status::Busy(_)) => None,
            (true, "enter", Status::Preview(_)) => Some(Action::Install),
            (false, "enter", Status::Installed { .. }) => {
                self.installed_home().map(|_| Action::ShowInstalled)
            }
            (false, "enter", Status::Idle | Status::Error(_)) => Some(Action::Preview),
            (false, "left" | "right" | "up" | "down" | "j" | "о" | "x" | "ч", _) => {
                Some(Action::CatalogKey(key.to_owned()))
            }
            _ => None,
        }
    }

    pub(super) fn package_action(&mut self, install: bool, cx: &Context<'_, Self>) {
        if matches!(self.catalog.status, Status::Busy(_))
            || install != matches!(self.catalog.status, Status::Preview(_))
        {
            return;
        }
        let choice = self.catalog.choice;
        let job = if install {
            let Status::Preview(plan) = std::mem::take(&mut self.catalog.status) else {
                return;
            };
            let progress = InstallProgress::default();
            self.catalog.status = Status::Busy(Some(progress.clone()));
            cx.background_spawn(async move {
                plan.install_with_progress(progress).map(Status::installed)
            })
        } else {
            self.catalog.status = Status::Busy(None);
            cx.background_spawn(async move { choice.preview().map(Box::new).map(Status::Preview) })
        };
        let ticker = install.then(|| super::activity::refresh_progress(cx));
        let completion = cx.spawn(async move |this, cx| {
            let result = job.await;
            drop(ticker);
            if let Some(this) = this.upgrade() {
                this.update(cx, |state, cx| {
                    state.catalog.status = result.unwrap_or_else(Status::Error);
                    if matches!(state.catalog.status, Status::Installed { .. }) {
                        state.refresh_after_write(cx);
                    }
                    cx.notify();
                });
            }
        });
        if install {
            completion.detach();
        } else {
            self.catalog.lookup = Some(completion);
        }
    }
}

impl Catalog {
    pub(super) fn background_transfer(
        &self,
        visible_page: Option<super::Page>,
    ) -> Option<Transfer> {
        if visible_page == Some(super::Page::Catalog) {
            None
        } else {
            self.transfer()
        }
    }

    pub(super) fn transfer(&self) -> Option<Transfer> {
        match &self.status {
            Status::Busy(progress) => Some(Transfer::catalog(
                self.choice,
                progress.as_ref().map(InstallProgress::stage),
            )),
            Status::Idle | Status::Preview(_) | Status::Installed { .. } | Status::Error(_) => None,
        }
    }
    pub(super) const fn new(choice: Choice) -> Self {
        Self {
            choice,
            status: Status::Idle,
            lookup: None,
        }
    }

    pub(super) fn cancel_lookup(&mut self) {
        if matches!(self.status, Status::Busy(None) | Status::Preview(_)) {
            self.lookup = None;
            self.status = Status::Idle;
        }
    }

    pub(super) const fn has_plan(&self) -> bool {
        matches!(self.status, Status::Busy(_) | Status::Preview(_))
    }

    pub(super) fn active_title(&self) -> Option<String> {
        self.has_plan()
            .then(|| Transfer::catalog_title(self.choice))
    }

    pub(super) fn apply_defaults(&mut self, choice: Choice) {
        if !self.has_plan() {
            *self = Self::new(choice);
        }
    }

    fn choose(&mut self, choice: Choice) {
        if !matches!(self.status, Status::Busy(_)) {
            *self = Self::new(choice);
        }
    }

    pub(super) fn change(&mut self, key: &str) {
        if let Some(choice) = self.choice.changed(key) {
            self.choose(choice);
        }
    }
}

#[cfg(test)]
mod tests;

#[test]
fn catalog_progress_moves_to_the_banner_when_a_report_covers_the_page() {
    use super::Page;
    let mut catalog = Catalog::default();
    assert!(catalog.background_transfer(None).is_none());
    catalog.status = Status::Busy(Some(InstallProgress::default()));
    assert!(catalog.background_transfer(Some(Page::Catalog)).is_none());
    assert!(catalog.background_transfer(None).is_some());
    assert!(catalog.background_transfer(Some(Page::Inventory)).is_some());
}

#[test]
fn catalog_defaults_do_not_replace_work_in_progress() {
    let mut catalog = Catalog::default();
    let custom = Choice {
        vendor: "zulu",
        version: 25,
        kind: "jre",
        fx: true,
    };
    catalog.apply_defaults(custom);
    assert_eq!(catalog.choice, custom);
    catalog.status = Status::Busy(None);
    catalog.apply_defaults(Choice::default());
    assert_eq!(catalog.choice, custom);
    assert!(matches!(catalog.status, Status::Busy(_)));
}
