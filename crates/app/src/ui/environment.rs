mod controls;
mod preview;

use super::{
    Manager, Page,
    inventory::{kind_name, value, vendor},
    style::{column, row},
};
use gpui_kit::{
    AppContext as _, Context, Div, FontWeight, InteractiveElement, ParentElement,
    StatefulInteractiveElement, Styled, Task, component::tooltip::Tooltip, div,
    prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::defaults::{self, Preview, Variables};
use java_manager_core::i18n::text;
use std::{io, path::PathBuf};

#[derive(Default)]
pub(super) struct EnvironmentView {
    loading: Option<Task<()>>,
    report: Option<Report>,
    error: Option<String>,
    home: Option<PathBuf>,
    options: Variables,
}

struct Report {
    preview: Preview,
    priority: Priority,
    saved: bool,
}

enum Priority {
    SystemConflict(PathBuf),
    First(PathBuf, bool),
    Unknown(String),
}

impl Report {
    fn summary(&self) -> String {
        let names = self.preview.changed_variables();
        let verb = if names.len() == 1 {
            text::changes_one()
        } else {
            text::changes_many()
        };
        format!("{verb} {}", names.join(", "))
    }

    fn read(home: Option<&std::path::Path>, options: Variables) -> io::Result<Self> {
        let preview = defaults::preview_variables(home, options)?;
        let priority = match preview.machine_priority() {
            Ok(Some((file, true))) => Priority::SystemConflict(file),
            Ok(Some((file, false))) => Priority::First(file, false),
            Ok(None) => match preview.user_priority() {
                Ok(Some((file, other))) => Priority::First(file, other),
                Err(e) => Priority::Unknown(text::env_user_error(e)),
                Ok(None) => Priority::Unknown(text::env_missing_java().into()),
            },
            Err(e) => Priority::Unknown(text::read_path_error(e)),
        };
        Ok(Self {
            preview,
            priority,
            saved: false,
        })
    }
}

impl EnvironmentView {
    pub(super) fn activity(&self) -> Option<&'static str> {
        self.loading.is_some().then_some(text::checking_windows())
    }
    pub(super) fn cancel_preview(&mut self) {
        *self = Self::default();
    }

    fn title(&self) -> &'static str {
        if self.home.is_none() {
            text::restore_title()
        } else if self.options.java_home {
            text::default_java()
        } else if self.options.path
            && (!self.options.jdk_home || self.report.as_ref().is_some_and(|r| r.preview.is_jre()))
        {
            text::env_path_title()
        } else {
            text::env_variables_title()
        }
    }

    pub(super) fn system_conflict(&self) -> bool {
        self.report
            .as_ref()
            .is_some_and(|report| matches!(report.priority, Priority::SystemConflict(_)))
    }

    fn pending(&self) -> bool {
        self.report
            .as_ref()
            .is_some_and(|report| !report.saved && report.preview.changes())
    }
}

impl Manager {
    pub(super) fn open_environment(&mut self, home: Option<PathBuf>, cx: &mut Context<'_, Self>) {
        self.environment.cancel_preview();
        self.environment.home = home;
        self.load_environment(cx);
    }

    pub(super) fn open_path(&mut self, home: PathBuf, cx: &mut Context<'_, Self>) {
        self.environment = EnvironmentView {
            home: Some(home),
            options: Variables {
                java_home: false,
                path: true,
                jdk_home: false,
            },
            ..EnvironmentView::default()
        };
        self.load_environment(cx);
    }

    fn load_environment(&mut self, cx: &mut Context<'_, Self>) {
        let home = self.environment.home.clone();
        let options = self.environment.options;
        self.environment.report = None;
        self.environment.error = None;
        let job = cx.background_spawn(async move { Report::read(home.as_deref(), options) });
        self.environment.loading = Some(cx.spawn(async move |this, cx| {
            let result = job.await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |manager, cx| {
                    let view = &mut manager.environment;
                    view.loading = None;
                    match result {
                        Ok(report) => view.report = Some(report),
                        Err(e) => view.error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        }));
        cx.notify();
    }

    pub(super) fn environment_key(
        &mut self,
        key: &str,
        ctrl: bool,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        match (ctrl, key) {
            (false, "p" | "з" | "j" | "о" | "h" | "р") if self.environment.home.is_some() => {
                let view = &mut self.environment;
                if let Some(report) = &view.report
                    && !report.saved
                {
                    if matches!(key, "h" | "р") {
                        view.options.java_home = !view.options.java_home;
                    } else if matches!(key, "p" | "з") {
                        view.options.path = !view.options.path;
                    } else if !report.preview.is_jre() {
                        view.options.jdk_home = !view.options.jdk_home;
                    } else {
                        return true;
                    }
                    self.load_environment(cx);
                }
            }
            (false, "escape") => {
                self.navigate(Page::Inventory);
            }
            (true, "enter") => {
                if self.environment.pending()
                    && let Some(report) = &mut self.environment.report
                {
                    match report.preview.commit() {
                        Ok(_) => {
                            report.saved = true;
                            self.refresh_after_write(cx);
                        }
                        Err(e) => {
                            self.environment.error = Some(e.to_string());
                            self.environment.report = None;
                        }
                    }
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    fn installation_name(&self, home: &std::path::Path) -> Option<String> {
        let item = self
            .snapshot()?
            .inventory
            .installations
            .iter()
            .find(|i| i.home == home)?;
        let name = self
            .profile(home)
            .map(|p| p.name.as_str())
            .filter(|n| !n.is_empty());
        let mut label = format!(
            "{} {}  ·  {}",
            kind_name(&item.kind),
            value(item.version.as_deref()),
            vendor(item)
        );
        if let Some(name) = name {
            label.push_str("  ·  ");
            label.push_str(name);
        }
        Some(label)
    }

    fn environment_body(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let view = &self.environment;
        let restore = view.home.is_none();
        column()
            .px(px(12.))
            .py(px(6.))
            .pr(px(18.))
            .line_height(px(19.))
            .gap(px(4.))
            .child(
                div()
                    .flex_shrink_0()
                    .line_height(px(24.))
                    .text_size(px(if narrow { 18. } else { 20. }))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(view.title()),
            )
            .when_some(view.home.as_ref(), |b, home| {
                let path = home.display().to_string();
                b.child(
                    column()
                        .flex_shrink_0()
                        .when_some(self.installation_name(home), |b, name| {
                            b.child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.accent))
                                    .child(name),
                            )
                        })
                        .child(
                            div()
                                .id("environment-home")
                                .truncate()
                                .child(path.clone())
                                .tooltip(move |w, cx| Tooltip::new(path.clone()).build(w, cx)),
                        ),
                )
            })
            .child(p.caption(text::user_only()).flex_shrink_0())
            .when(view.loading.is_some(), |b| {
                b.child(text::checking_settings())
            })
            .when_some(view.error.as_ref(), |b, e| {
                b.child(div().text_color(rgb(p.warn)).child(e.clone()))
            })
            .when_some(view.report.as_ref(), |b, report| {
                b.when(!restore && !report.saved, |b| {
                    b.child(self.environment_options(report, cx))
                })
                .when(
                    !matches!(report.priority, Priority::SystemConflict(_)),
                    |b| b.child(self.environment_priority(report, cx)),
                )
                .child(self.environment_details(report, narrow))
            })
    }
}
