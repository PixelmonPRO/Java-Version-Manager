use java_manager_core::i18n::text;
mod controls;
mod installed;
mod view;
use super::{
    Manager,
    activity::{Activity, Build, Transfer},
};
use gpui_kit::{AppContext as _, Context, ScrollHandle};
use installed::{Java, Outcome, Package};
use java_manager_packages::{InstallProgress, ManagerRelease, ManagerUpdate, manager_update};
use std::{io, path::Path};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Preview {
    Update,
    Rollback,
}
enum Write {
    Restart,
    Manager {
        progress: InstallProgress,
        build: Build,
    },
    Update {
        progress: InstallProgress,
        build: Build,
    },
    Rollback,
}
#[derive(Default)]
enum Check {
    #[default]
    Idle,
    Running,
    RefreshQueued,
}

#[derive(Default)]
pub(super) struct Updates {
    packages: Vec<Package>,
    errors: Vec<String>,
    manager: Option<io::Result<Option<ManagerRelease>>>,
    ready: Option<ManagerUpdate>,
    pub(super) reverted: Option<&'static str>,
    download_error: Option<String>,
    selected: usize,
    preview: Option<Preview>,
    scroll: ScrollHandle,
    generation: u64,
    check: Check,
    reading: bool,
    writing: Option<Write>,
    result: Option<io::Result<String>>,
}

impl Updates {
    pub(super) fn activity(&self) -> Option<Activity> {
        if let Some(action) = &self.writing {
            return Some(match action {
                Write::Restart => Activity::message(text::replacing()),
                Write::Rollback => Activity::message(text::rolling_back()),
                Write::Manager { progress, build } | Write::Update { progress, build } => {
                    Activity::Transfer(Transfer {
                        build: build.clone(),
                        stage: Some(progress.stage()),
                    })
                }
            });
        }
        if self.reading {
            return Some(Activity::message(text::reading_installs()));
        }
        if !self.checking() {
            return None;
        }
        let online = self
            .packages
            .iter()
            .filter(|item| item.java.offline().is_none());
        let total = online.clone().count().saturating_add(1);
        let done = online
            .filter(|item| item.check.is_some())
            .count()
            .saturating_add(usize::from(self.manager.is_some()));
        Some(Activity::Checks { done, total })
    }
    pub(super) const fn previewing(&self) -> bool {
        self.preview.is_some()
    }
    pub(super) const fn cancel_preview(&mut self) {
        self.preview = None;
    }
    fn selected(&self) -> Option<&Package> {
        self.packages.get(self.selected)
    }
    pub(super) const fn restarting(&self) -> bool {
        matches!(self.writing, Some(Write::Restart))
    }
    pub(super) const fn busy(&self) -> bool {
        self.writing.is_some() || self.reading || self.checking()
    }
    const fn checking(&self) -> bool {
        !matches!(self.check, Check::Idle)
    }
    fn receive(&mut self, generation: u64, items: Vec<io::Result<Java>>) -> bool {
        if self.generation != generation {
            return false;
        }
        self.reading = false;
        self.errors.clear();
        let selected = self.selected().map(|i| i.java.path());
        let mut previous: std::collections::HashMap<_, _> = std::mem::take(&mut self.packages)
            .into_iter()
            .enumerate()
            .map(|(index, p)| (p.java.path(), (index, p)))
            .collect();
        for item in items {
            match item {
                Ok(java) => {
                    let check = if self.checking() {
                        None
                    } else {
                        previous
                            .remove(&java.path())
                            .filter(|(_, p)| p.java == java)
                            .and_then(|(_, p)| p.check)
                    };
                    self.packages.push(Package { java, check });
                }
                Err(e) => self.errors.push(e.to_string()),
            }
        }
        if self.checking() && !previous.is_empty() {
            // Keep the prior order until every response has been assigned.
            self.packages.sort_by_cached_key(|p| {
                previous.get(&p.java.path()).map_or(usize::MAX, |(i, _)| *i)
            });
        } else {
            self.sort_packages();
        }
        self.restore_selection(selected.as_deref());
        true
    }

    fn sort_packages(&mut self) {
        self.packages.sort_by_key(|p| {
            (
                !p.available(),
                p.java.managed().is_none(),
                p.java.offline().is_some(),
            )
        });
    }

    fn restore_selection(&mut self, home: Option<&Path>) {
        let selected = home
            .and_then(|path| self.packages.iter().position(|p| p.java.path() == path))
            .unwrap_or_default();
        if self.selected != selected {
            self.scroll.scroll_to_item(selected);
        }
        self.selected = selected;
    }

    fn finish_check(&mut self) -> bool {
        let queued = matches!(std::mem::take(&mut self.check), Check::RefreshQueued);
        let selected = self.selected().map(|item| item.java.path());
        self.sort_packages();
        if self.packages.first().is_some_and(Package::available) {
            self.selected = 0;
            self.scroll.scroll_to_item(0);
            self.scroll
                .set_offset(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(0.)));
        } else {
            self.restore_selection(selected.as_deref());
        }
        queued
    }

    fn available_count(&self) -> usize {
        self.packages.iter().filter(|p| p.available()).count()
    }

    fn summary(&self) -> Option<usize> {
        if self.busy() {
            return None;
        }
        let count = self.available_count();
        if count > 0 {
            return Some(count);
        }
        let mut online = self
            .packages
            .iter()
            .filter(|p| p.java.offline().is_none())
            .peekable();
        (online.peek().is_some()
            && self.errors.is_empty()
            && online.all(|p| {
                matches!(
                    p.check,
                    Some(Ok(
                        Outcome::Managed(None) | Outcome::External { newer: false, .. }
                    ))
                )
            }))
        .then_some(0)
    }

    fn preview(&mut self, index: usize, action: Preview) {
        if self.busy() {
            return;
        }
        let Some(item) = self.packages.get(index) else {
            return;
        };
        let available = match action {
            Preview::Update => item.plan().is_some(),
            Preview::Rollback => item.java.backup().is_some(),
        };
        if available {
            self.selected = index;
            self.preview = Some(action);
        }
    }
}

impl Manager {
    pub(super) fn updates_available(&self) -> usize {
        self.updates
            .available_count()
            .saturating_add(usize::from(matches!(
                self.updates.manager,
                Some(Ok(Some(_)))
            )))
    }
    pub(super) fn refresh_updates(&mut self, cx: &mut Context<'_, Self>) {
        if self.updates.checking() {
            self.updates.check = Check::RefreshQueued;
        } else if self.updates.writing.is_none() {
            self.read_updates(false, cx);
        }
    }
    pub(super) fn check_updates(&mut self, cx: &mut Context<'_, Self>) {
        if self.updates.checking() || self.updates.writing.is_some() {
            return;
        }
        self.updates.result = None;
        self.updates.ready = None;
        self.updates.download_error = None;
        self.read_updates(true, cx);
    }
    fn download_manager(&mut self, cx: &mut Context<'_, Self>) {
        let u = &mut self.updates;
        if u.busy() || u.ready.is_some() || u.preview.is_some() {
            return;
        }
        let Some(Ok(Some(release))) = &u.manager else {
            return;
        };
        if !release.can_download() {
            return;
        }
        let release = release.clone();
        let progress = InstallProgress::default();
        u.writing = Some(Write::Manager {
            progress: progress.clone(),
            build: Build::manager(release.tag()),
        });
        u.result = None;
        u.download_error = None;
        u.reverted = None;
        let ticker = super::activity::refresh_progress(cx);
        let job = cx.background_spawn(async move { release.download(&progress) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            drop(ticker);
            if let Some(entity) = this.upgrade() {
                entity.update(cx, |state, cx| {
                    state.updates.writing = None;
                    match result {
                        Ok(update) => state.updates.ready = Some(update),
                        Err(e) => {
                            state.updates.download_error = Some(match e.kind() {
                                io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData => {
                                    e.to_string()
                                }
                                _ => text::manager_failed().into(),
                            });
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }
    fn restart_manager(&mut self, cx: &mut Context<'_, Self>) {
        if self.updates.busy() || self.updates.preview.is_some() {
            return;
        }
        if self.catalog.transfer().is_some()
            || self.storage.activity().is_some()
            || self.environment.activity().is_some()
            || self.project_busy
        {
            self.updates.download_error = Some(text::manager_wait().into());
            return;
        }
        if let Some(update) = self.updates.ready.take() {
            self.updates.writing = Some(Write::Restart);
            self.updates.generation = self.updates.generation.wrapping_add(1);
            let handoff = cx.background_spawn(async move { update.restart() });
            cx.spawn(async move |this, cx| {
                let result = handoff.await;
                if let Some(entity) = this.upgrade() {
                    entity.update(cx, |state, cx| {
                        state.updates.writing = None;
                        if result.is_ok() {
                            cx.quit();
                        } else {
                            state.updates.download_error = Some(text::manager_locked().into());
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
            cx.notify();
        }
    }
    fn read_updates(&mut self, online: bool, cx: &mut Context<'_, Self>) {
        let updates = &mut self.updates;
        updates.generation = updates.generation.wrapping_add(1);
        let generation = updates.generation;
        updates.reading = true;
        updates.check = if online { Check::Running } else { Check::Idle };
        updates.cancel_preview();
        if online {
            updates.manager = None;
        }
        let folders = self.settings.folders().to_vec();
        let scan = cx.background_spawn(async move { installed::scan(&folders) });
        let github = online.then(|| {
            let job = cx.background_spawn(async { manager_update() });
            cx.spawn(async move |this, cx| {
                let result = job.await;
                if let Some(entity) = this.upgrade() {
                    entity.update(cx, |state, cx| {
                        if state.updates.generation == generation {
                            state.updates.manager = Some(result);
                            cx.notify();
                        }
                    });
                }
            })
        });
        cx.spawn(async move |this, cx| {
            let items = scan.await;
            let Some(entity) = this.upgrade() else { return };
            let work = entity.update(cx, |state, cx| {
                let updates = &mut state.updates;
                if !updates.receive(generation, items) {
                    return None;
                }
                cx.notify();
                online.then(|| {
                    updates
                        .packages
                        .iter()
                        .enumerate()
                        .filter(|(_, item)| item.java.offline().is_none())
                        .map(|(i, item)| (i, item.java.clone()))
                        .collect::<Vec<_>>()
                })
            });
            drop(entity);
            let Some(work) = work else { return };
            let mut cache = installed::Cache::new();
            for (index, java) in work {
                let (result, returned) = cx
                    .background_spawn(async move {
                        let result = java.check(&mut cache);
                        (result, cache)
                    })
                    .await;
                cache = returned;
                let Some(entity) = this.upgrade() else { return };
                if !entity.update(cx, |state, cx| {
                    let updates = &mut state.updates;
                    if generation != updates.generation {
                        return false;
                    }
                    if let Some(item) = updates.packages.get_mut(index) {
                        item.check = Some(result);
                    }
                    cx.notify();
                    true
                }) {
                    return;
                }
            }
            if let Some(task) = github {
                task.await;
                if let Some(entity) = this.upgrade() {
                    entity.update(cx, |state, cx| {
                        if state.updates.generation == generation {
                            if state.updates.finish_check() {
                                state.refresh_updates(cx);
                            }
                            cx.notify();
                        }
                    });
                }
            }
        })
        .detach();
        cx.notify();
    }
    fn confirm_update(&mut self, cx: &mut Context<'_, Self>) {
        let u = &mut self.updates;
        if u.busy() {
            return;
        }
        let Some(action) = u.preview.take() else {
            return;
        };
        let Some(item) = u.packages.get_mut(u.selected) else {
            return;
        };
        let Some(java) = item.java.managed() else {
            return;
        };
        let label = java.label();
        let package = format!("{label} · {}", java.id());
        let job = match action {
            Preview::Update => {
                let Some(Ok(Outcome::Managed(Some(plan)))) = item.check.take() else {
                    return;
                };
                let message = text::updated(&label, plan.version());
                let progress = InstallProgress::default();
                u.writing = Some(Write::Update {
                    progress: progress.clone(),
                    build: Build::update(&label, plan.version()),
                });
                cx.background_spawn(async move {
                    plan.install_with_progress(progress).map(|()| message)
                })
            }
            Preview::Rollback => {
                let java = java.clone();
                let Some((version, _)) = java.backup() else {
                    return;
                };
                let message = text::version_restored(java.label(), version);
                u.writing = Some(Write::Rollback);
                cx.background_spawn(async move { java.rollback().map(|()| message) })
            }
        };
        let ticker = (action == Preview::Update).then(|| super::activity::refresh_progress(cx));
        u.result = None;
        cx.spawn(async move |this, cx| {
            let result = job
                .await
                .map_err(|error| io::Error::new(error.kind(), format!("{package} · {error}")));
            drop(ticker);
            if let Some(entity) = this.upgrade() {
                entity.update(cx, |state, cx| {
                    state.updates.writing = None;
                    state.updates.result = Some(result);
                    state.refresh_after_write(cx);
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }
}

#[test]
fn stale_scan_cannot_replace_current_results() {
    let mut state = Updates {
        generation: 2,
        reading: true,
        ..Updates::default()
    };
    assert!(state.receive(2, vec![Err(io::Error::other("current"))]));
    assert!(!state.receive(1, vec![Err(io::Error::other("obsolete"))]));
    assert_eq!(state.errors, ["current"]);
}

#[test]
fn moving_selection_does_not_relabel_an_update_in_progress() {
    let build = Build::update("Azul Zulu · JRE + JavaFX", "17.0.16");
    let mut state = Updates {
        writing: Some(Write::Update {
            progress: InstallProgress::default(),
            build: build.clone(),
        }),
        ..Updates::default()
    };
    state.selected = 1;
    let active = state.activity();
    assert!(matches!(
        active,
        Some(Activity::Transfer(Transfer { build: target, stage: Some(_) })) if target == build
    ));
}
