use super::{
    Action, Collection, Environment, Finding, Inventory, Manager, Page, Snapshot,
    style::{column, row},
};
use gpui_kit::{
    ClipboardItem, Context, Div, FontWeight, InteractiveElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, Window, component::scroll::ScrollableElement as _, div,
    prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;
use std::path::{Path, PathBuf};
mod targets;
pub(super) use targets::Targets;

fn summary(snapshot: &Snapshot) -> String {
    let env = &snapshot.env;
    let mut report = vec![diagnosis(snapshot).to_owned()];
    report.extend(
        snapshot
            .issues
            .iter()
            .map(|finding| issue(finding).to_owned()),
    );
    if snapshot
        .diagnostic_targets
        .different_user(env.process_home.as_ref(), env.user_home.as_ref())
    {
        report.push(text::user_differs().to_owned());
    }

    for (label, value) in [
        (text::process(), &env.process_home),
        (text::user(), &env.user_home),
        (text::system(), &env.machine_home),
    ] {
        report.push(format!(
            "JAVA_HOME · {label} = {}",
            value
                .as_deref()
                .map_or_else(|| text::unset().into(), |path| path.display().to_string())
        ));
    }
    for (name, paths) in [("java.exe", &env.java), ("javac.exe", &env.javac)] {
        if paths.is_empty() {
            report.push(text::process_path_missing(name));
        }
        for (index, file) in paths.iter().enumerate() {
            report.push(text::process_path_entry(
                name,
                index.saturating_add(1),
                file.display(),
            ));
        }
    }
    report.extend(snapshot.inventory.warnings.iter().cloned());
    report.join("\n")
}

fn diagnosis(snapshot: &Snapshot) -> &'static str {
    if snapshot.issues.is_empty() {
        text::process_ok()
    } else {
        text::process_review()
    }
}
fn issue(finding: &Finding) -> &'static str {
    match finding {
        Finding::HomeMissing => text::no_java_home(),
        Finding::HomeInvalid => text::no_home_java(),
        Finding::JavaMissing => text::no_path_java(),
        Finding::JavaMismatch => text::home_mismatch(),
        Finding::CompilerMismatch => text::compiler_mismatch(),
    }
}

impl Manager {
    fn diagnostic_section(&self, name: &'static str, color: u32) -> Div {
        let p = self.colors;
        column()
            .flex_shrink_0()
            .bg(rgb(p.panel))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(7.))
            .px(px(16.))
            .pb(px(10.))
            .child(
                div()
                    .py(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(17.))
                    .text_color(rgb(color))
                    .child(name),
            )
    }

    fn open_target(
        &mut self,
        home: PathBuf,
        preview: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.snapshot().is_some_and(|s| {
            s.inventory
                .installations
                .iter()
                .any(|item| item.home == home)
        }) {
            self.notice = Some(text::vanished().into());
            cx.notify();
            return;
        }
        if preview {
            self.act(Action::Tab(Page::Environment), window, cx);
            self.open_environment(Some(home), cx);
        } else {
            self.act(Action::Reset, window, cx);
            self.navigate(Page::Inventory);
            if self.profile(&home).is_some_and(|p| p.hidden) {
                self.collection = Collection::Hidden;
            }
            if let Some(index) = self.visible(cx).iter().position(|item| item.home == home) {
                self.scroll.scroll_to_item(index);
            }
            self.selected = Some(home);
        }
        cx.notify();
    }

    pub(super) fn diagnostic_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(snapshot) = self.snapshot() else {
            return false;
        };
        match key {
            "c" | "с" => {
                cx.write_to_clipboard(ClipboardItem::new_string(summary(snapshot)));
                self.notice = Some(text::report_copied().into());
                cx.notify();
            }
            "p" | "з" | "h" | "р" | "u" | "г" | "e" | "у" => {
                let home = match key {
                    "p" | "з" => snapshot.active.as_ref(),
                    "h" | "р" => snapshot.home.as_ref(),
                    "u" | "г" => snapshot.saved.as_ref(),
                    _ if snapshot
                        .env
                        .java
                        .first()
                        .is_some_and(|file| snapshot.diagnostic_targets.ambiguous(file)) =>
                    {
                        None
                    }
                    _ => snapshot.active.as_ref().or(snapshot.home.as_ref()),
                };
                if let Some(home) = home {
                    self.open_target(home.clone(), matches!(key, "e" | "у"), window, cx);
                } else {
                    self.notice = Some(text::not_found().into());
                    cx.notify();
                }
            }
            _ => return false,
        }
        true
    }

    fn diagnostic_button(
        &self,
        id: &'static str,
        index: usize,
        text: &'static str,
    ) -> Stateful<Div> {
        let p = self.colors;
        row()
            .id((id, index))
            .h(px(28.))
            .flex_shrink_0()
            .gap(px(5.))
            .px(px(8.))
            .rounded(px(5.))
            .text_size(px(13.))
            .text_color(rgb(p.accent))
            .cursor_pointer()
            .hover(move |b| b.bg(rgb(p.hover)))
            .child(text)
    }

    fn diagnostic_actions(
        &self,
        snapshot: &Snapshot,
        index: usize,
        file: &Path,
        is_home: bool,
        cx: &Context<'_, Self>,
    ) -> Div {
        let p = self.colors;
        let mut actions = row().gap(px(2.)).flex_shrink_0();
        let home = if is_home {
            snapshot.diagnostic_targets.home(file)
        } else {
            snapshot.diagnostic_targets.executable(file)
        };
        if let Some(home) = home {
            let target = home.clone();
            let preview = home.clone();
            actions = actions
                .child(
                    self.diagnostic_button("open-java", index, text::in_list())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_target(target.clone(), false, window, cx);
                        })),
                )
                .child(
                    self.diagnostic_button("preview-java", index, text::assign())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_target(preview.clone(), true, window, cx);
                        })),
                );
        } else {
            actions = actions.child(p.caption(
                if !is_home && snapshot.diagnostic_targets.ambiguous(file) {
                    text::undefined()
                } else {
                    text::outside_list()
                },
            ));
        }
        let copied = file.display().to_string();
        actions = actions.child(
            self.diagnostic_button("copy-path", index, text::copy())
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                    this.notice = Some(text::path_copied().into());
                    cx.notify();
                })),
        );
        actions
    }

    fn diagnostic_report(&self, snapshot: &Snapshot, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let env = &snapshot.env;
        let ok = snapshot.issues.is_empty();
        let color = rgb(if ok { p.accent } else { p.warn });
        let copy = self
            .diagnostic_button("summary", 0, text::copy_report())
            .bg(rgb(p.selected))
            .on_click(cx.listener(|this, _, window, cx| {
                this.diagnostic_key("c", window, cx);
            }));
        let repeat = self
            .diagnostic_button("repeat", 0, text::recheck())
            .when(self.scan.is_some(), |b| b.opacity(0.55).cursor_default())
            .when(self.scan.is_none(), |b| {
                b.on_click(cx.listener(|this, _, window, cx| {
                    this.act(Action::Refresh, window, cx);
                }))
            });
        let heading = row()
            .gap(px(8.))
            .text_color(color)
            .child(
                p.icon(if ok { "circle-check" } else { "triangle-alert" })
                    .text_color(color),
            )
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(diagnosis(snapshot)),
            );
        let differs = snapshot
            .diagnostic_targets
            .different_user(env.process_home.as_ref(), env.user_home.as_ref());
        let hint = text::assign_hint();
        column()
            .flex_shrink_0()
            .gap(px(5.))
            .child(heading)
            .children(snapshot.issues.iter().map(issue))
            .when(differs, |b| b.child(p.caption(text::user_differs())))
            .child(row().gap(px(8.)).child(copy).child(repeat))
            .child(p.caption(hint))
    }

    pub(super) fn diagnostics(
        &self,
        snapshot: &Snapshot,
        narrow: bool,
        cx: &Context<'_, Self>,
    ) -> Div {
        let p = self.colors;
        let env = &snapshot.env;
        let pair = |index: usize, label: String, value: Option<&PathBuf>, is_home: bool| {
            let missing = if is_home {
                text::not_set()
            } else {
                text::missing()
            };
            let mut line = row()
                .gap(px(6.))
                .border_t_1()
                .border_color(rgb(p.line))
                .py(px(4.))
                .child(p.caption(label).flex_shrink_0().w(px(126.)));
            let Some(file) = value else {
                return line.child(p.caption(missing)).py(px(8.));
            };
            let path = file.display().to_string();
            let actions = self.diagnostic_actions(snapshot, index, file, is_home, cx);
            if narrow {
                line = line.child(div().flex_1()).child(actions);
                column()
                    .flex_shrink_0()
                    .child(line)
                    .child(div().pb(px(6.)).child(path))
            } else {
                line.child(div().flex_1().min_w_0().child(path))
                    .child(actions)
            }
        };
        let mut home = self.diagnostic_section("JAVA_HOME", p.home);
        for (index, (label, path)) in [
            (text::process(), &env.process_home),
            (text::user(), &env.user_home),
            (text::system(), &env.machine_home),
        ]
        .into_iter()
        .enumerate()
        {
            home = home.child(pair(index, label.into(), path.as_ref(), true));
        }
        let mut path = self.diagnostic_section(text::process_path(), p.accent);
        let mut next = 3usize;
        for (tool, files) in [("java.exe", &env.java), ("javac.exe", &env.javac)] {
            if files.is_empty() {
                path = path.child(pair(next, tool.into(), None, false));
            }
            for (index, file) in files.iter().enumerate() {
                let label = if index == 0 {
                    text::first(tool)
                } else {
                    format!("{tool} · №{}", index.saturating_add(1))
                };
                path = path.child(pair(next, label, Some(file), false));
                next = next.saturating_add(1);
            }
        }
        column().flex_1().child(
            column()
                .id("diagnostics")
                .flex_1()
                .p(px(if narrow { 10. } else { 16. }))
                .gap(px(12.))
                .child(self.diagnostic_report(snapshot, cx))
                .child(home)
                .child(path)
                .when(!snapshot.inventory.warnings.is_empty(), |b| {
                    b.child(
                        self.diagnostic_section(text::search_warnings(), p.fg)
                            .children(
                                snapshot
                                    .inventory
                                    .warnings
                                    .iter()
                                    .map(|warning| div().py(px(6.)).child(warning.clone())),
                            ),
                    )
                })
                .overflow_y_scrollbar(),
        )
    }
}
