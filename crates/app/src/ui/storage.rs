use java_manager_core::i18n::text;
mod presentation;
pub(super) use presentation::folder;
#[cfg(test)]
mod tests;
mod view;

use super::Manager;
use gpui_kit::{AppContext as _, Context, ScrollHandle, Task};
pub(super) use java_manager_packages::is_managed_home;
use java_manager_packages::{StorageAction, StoragePlan, removed_java};
use std::{
    io::{self, Error},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct StorageView {
    request: Option<(PathBuf, StorageAction)>,
    reading: Option<Task<()>>,
    writing: Option<StorageAction>,
    preview: Option<StoragePlan>,
    trash: Vec<StoragePlan>,
    errors: Vec<String>,
    stale: bool,
    success: Option<String>,
    notification: Option<Notification>,
    result_scroll: ScrollHandle,
    showing_result: bool,
    selected: usize,
    scroll: ScrollHandle,
}

mod notification;
use notification::Notification;

#[derive(Debug, PartialEq, Eq)]
enum RefreshTarget {
    Inventory,
    Storage(Option<(PathBuf, StorageAction)>),
}

#[derive(Debug, PartialEq, Eq)]
enum ResultKey {
    Toggle,
    Copy,
    Consume,
    Pass,
}

impl StorageView {
    pub(super) const fn shows_inline_result(&self) -> bool {
        self.showing_result && self.notification.is_some()
    }

    fn result_key(&self, page: super::Page, key: &str, ctrl: bool) -> ResultKey {
        if page == super::Page::Storage && self.shows_inline_result() {
            return if ctrl && matches!(key, "c" | "с") {
                ResultKey::Copy
            } else {
                ResultKey::Pass
            };
        }
        let Some(note) = self.banner(page) else {
            return ResultKey::Pass;
        };
        match (ctrl, key) {
            (false, "f3") => ResultKey::Toggle,
            _ if !note.expanded => ResultKey::Pass,
            (false, "escape") => ResultKey::Toggle,
            (true, "c" | "с") => ResultKey::Copy,
            _ => ResultKey::Consume,
        }
    }

    fn finish_read(&mut self, result: io::Result<Vec<io::Result<StoragePlan>>>) {
        self.reading = None;
        self.stale = result
            .as_ref()
            .err()
            .and_then(Error::get_ref)
            .and_then(|error| error.downcast_ref::<StatusChanged>())
            .is_some();
        for item in result.unwrap_or_else(|e| vec![Err(e)]) {
            match item {
                Ok(plan) if self.request.is_some() => self.preview = Some(plan),
                Ok(plan) => self.trash.push(plan),
                Err(e) => self.errors.push(e.to_string()),
            }
        }
    }

    fn refresh_target(&self) -> RefreshTarget {
        if self.purging() {
            RefreshTarget::Storage(None)
        } else if self.stale {
            RefreshTarget::Inventory
        } else if self.success.is_some() {
            RefreshTarget::Storage(None)
        } else {
            RefreshTarget::Storage(self.request.clone())
        }
    }

    fn banner(&self, page: super::Page) -> Option<&Notification> {
        self.notification
            .as_ref()
            .filter(|_| page != super::Page::Storage || !self.showing_result)
    }

    fn complete(&mut self, notification: Notification) {
        self.writing = None;
        self.trash.clear();
        self.showing_result = true;
        if notification.failed {
            self.errors.push(notification.report());
        } else {
            self.success = Some(notification.report());
        }
        self.notification = Some(notification);
    }

    pub(super) const fn writing(&self) -> bool {
        self.writing.is_some()
    }
    pub(super) fn activity(&self) -> Option<&'static str> {
        match self.writing {
            Some(StorageAction::Import) => Some(text::importing()),
            Some(StorageAction::Remove) => Some(text::trashing()),
            Some(StorageAction::Restore) => Some(text::restoring()),
            Some(StorageAction::Purge) => Some(text::purge_running()),
            None => self.reading.is_some().then_some(text::checking_files()),
        }
    }

    pub(super) fn cancel_preview(&mut self) {
        if !self.writing() {
            *self = Self {
                notification: self.notification.take(),
                ..Self::default()
            };
        }
    }
    const fn purging(&self) -> bool {
        matches!(self.request, Some((_, StorageAction::Purge)))
    }

    fn restore_preview(&mut self, index: usize) {
        if index < self.trash.len() {
            self.preview = Some(self.trash.remove(index));
            self.trash.clear();
            self.errors.clear();
        }
    }
}

struct References {
    project: Option<PathBuf>,
    folders: Vec<PathBuf>,
}

impl References {
    fn check(&self, home: &Path) -> io::Result<()> {
        if let Some(project) = &self.project
            && project.join(".java-version").try_exists()?
        {
            let item = java_manager_core::resolve_with_folders(project, &self.folders)
                .map_err(|e| Error::other(text::check_project_error(e)))?;
            if item.home.canonicalize()?.starts_with(home.canonicalize()?) {
                return Err(Error::other(text::pinned_project(
                    project.join(".java-version").display(),
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
struct StatusChanged;

impl std::fmt::Display for StatusChanged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(text::stale_storage())
    }
}
impl std::error::Error for StatusChanged {}

fn verify_action(expected: StorageAction, actual: StorageAction) -> io::Result<()> {
    if expected == actual {
        Ok(())
    } else {
        Err(Error::other(StatusChanged))
    }
}

impl Manager {
    fn storage_references(&self) -> References {
        References {
            project: self.project_dir.clone(),
            folders: self.settings.folders().to_vec(),
        }
    }
    pub(super) fn open_storage(
        &mut self,
        request: Option<(PathBuf, StorageAction)>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.storage.writing()
            || (self.storage.reading.is_some() && self.storage.request == request)
        {
            return;
        }
        self.storage.cancel_preview();
        self.storage.request.clone_from(&request);
        let refs = self.storage_references();
        self.read_storage(
            move || {
                if let Some((home, expected)) = request {
                    let plan = StoragePlan::preview(&home)?;
                    verify_action(expected, plan.action())?;
                    if plan.action() == StorageAction::Remove {
                        refs.check(&home)?;
                    }
                    Ok(vec![Ok(plan)])
                } else {
                    removed_java()
                }
            },
            cx,
        );
    }

    fn preview_purge(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        if self.storage.activity().is_some() || index >= self.storage.trash.len() {
            return;
        }
        let plan = self.storage.trash.remove(index);
        self.storage.cancel_preview();
        self.storage.request = Some((plan.source().to_owned(), StorageAction::Purge));
        let refs = self.storage_references();
        self.read_storage(
            move || {
                plan.preview_purge(|home| refs.check(home))
                    .map(|plan| vec![Ok(plan)])
            },
            cx,
        );
    }

    fn read_storage(
        &mut self,
        scan: impl FnOnce() -> io::Result<Vec<io::Result<StoragePlan>>> + Send + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        let read = cx.background_spawn(async move { scan() });
        self.storage.reading = Some(cx.spawn(async move |this, cx| {
            let result = read.await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |state, cx| {
                    state.storage.finish_read(result);
                    cx.notify();
                });
            }
        }));
        cx.notify();
    }

    fn confirm_storage(&mut self, cx: &mut Context<'_, Self>) {
        let Some(plan) = self.storage.preview.take() else {
            return;
        };
        if self.project_busy
            && matches!(plan.action(), StorageAction::Remove | StorageAction::Purge)
        {
            self.storage.errors.push(text::wait_project().into());
            return;
        }
        self.storage.notification = None;
        self.storage.writing = Some(plan.action());
        let refs = self.storage_references();
        let job = cx.background_spawn(async move {
            let action = plan.action();
            let source = plan.source().to_owned();
            let destination = plan.destination().to_owned();
            let result = plan.apply(|home| refs.check(home));
            Notification::new(action, &source, &destination, &result)
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |state, cx| {
                    let succeeded = !result.failed;
                    let reload_trash = state.storage.writing == Some(StorageAction::Purge)
                        && state.page == super::Page::Storage;
                    state.storage.complete(result);
                    if reload_trash {
                        state.open_storage(None, cx);
                    }
                    state.reveal.reset();
                    if succeeded {
                        state.refresh_after_write(cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn refresh_storage(&mut self, cx: &mut Context<'_, Self>) {
        match self.storage.refresh_target() {
            RefreshTarget::Inventory => {
                self.navigate(super::Page::Inventory);
                self.refresh(cx);
            }
            RefreshTarget::Storage(request) => self.open_storage(request, cx),
        }
    }

    pub(super) fn storage_key(
        &mut self,
        key: &str,
        ctrl: bool,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let s = &mut self.storage;
        match (ctrl, key) {
            (false, _) if s.preview.is_none() && super::style::page_text(&s.scroll, key) => {}
            (true, "enter") => self.confirm_storage(cx),
            (false, "f5") => self.refresh_storage(cx),
            (false, "escape") if s.purging() => self.open_storage(None, cx),
            (false, "delete") if s.preview.is_none() => {
                let index = s.selected;
                self.preview_purge(index, cx);
            }
            (false, "enter") if s.preview.is_none() => s.restore_preview(s.selected),
            (false, "up" | "down") if s.preview.is_none() => {
                s.selected = if key == "up" {
                    s.selected.saturating_sub(1)
                } else {
                    s.selected
                        .saturating_add(1)
                        .min(s.trash.len().saturating_sub(1))
                };
                s.scroll.scroll_to_item(s.selected);
            }
            _ => return false,
        }
        cx.notify();
        true
    }
}
