use super::{Manager, Priority, Report, column, row};
use crate::ui::Action;
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, StatefulInteractiveElement,
    Styled, component::tooltip::Tooltip, div, prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;
use std::path::PathBuf;

impl Manager {
    pub(super) fn environment_priority(&self, report: &Report, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let describe = |file: &std::path::Path| {
            let home = self
                .snapshot()
                .and_then(|s| s.diagnostic_targets.executable(file))
                .map(PathBuf::as_path)
                .or_else(|| file.parent()?.parent());
            home.and_then(|h| self.installation_name(h))
                .unwrap_or_else(|| {
                    file.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                })
        };
        let (message, name, detail, warn) = match &report.priority {
            Priority::SystemConflict(file) => (
                text::env_system_conflict().to_owned(),
                Some(describe(file)),
                Some(file.display().to_string()),
                true,
            ),
            Priority::First(file, other) => (
                text::env_first_java(describe(file)),
                None,
                Some(file.display().to_string()),
                *other,
            ),
            Priority::Unknown(message) => (message.clone(), None, None, true),
        };
        let conflict = matches!(report.priority, Priority::SystemConflict(_))
            && self.environment.home.is_some();
        let color = if warn { p.warn } else { p.accent };
        row()
            .flex_shrink_0()
            .gap(px(8.))
            .bg(rgb(p.panel))
            .border_l_2()
            .border_color(rgb(color))
            .px(px(10.))
            .py(px(6.))
            .line_height(px(18.))
            .child(
                p.icon(if warn {
                    "triangle-alert"
                } else {
                    "circle-check"
                })
                .text_color(rgb(color)),
            )
            .child(
                column()
                    .flex_1()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if warn { p.warn } else { p.fg }))
                            .child(message),
                    )
                    .when_some(name, |b, name| {
                        b.child(
                            div()
                                .id("priority-java")
                                .truncate()
                                .child(name.clone())
                                .tooltip(move |w, cx| Tooltip::new(name.clone()).build(w, cx)),
                        )
                    })
                    .when_some(detail, |b, path| {
                        b.child(
                            div()
                                .id("priority-path")
                                .text_size(px(13.))
                                .truncate()
                                .text_ellipsis_middle()
                                .child(path.clone())
                                .tooltip(move |w, cx| Tooltip::new(path.clone()).build(w, cx)),
                        )
                    }),
            )
            .when(conflict, |b| {
                b.child(
                    self.button(|| Action::WindowsEnvironment, cx)
                        .h(px(34.))
                        .px(px(7.))
                        .gap(px(5.))
                        .text_size(px(13.))
                        .bg(rgb(p.selected))
                        .text_color(rgb(p.accent)),
                )
            })
    }

    fn environment_values(&self, report: &Report, narrow: bool) -> Div {
        let p = self.colors;
        let changes = report.preview.changed_variables();
        let mut rows = report.preview.rows();
        rows.sort_by_key(|(key, _, _)| !changes.contains(key));
        let (from, to) = if report.saved {
            (text::previous(), text::saved())
        } else {
            (text::now(), text::future())
        };
        let mut values = column()
            .flex_shrink_0()
            .px(px(12.))
            .rounded(px(5.))
            .bg(rgb(p.panel))
            .border_1()
            .border_color(rgb(p.line));
        for (index, (key, before, after)) in rows.into_iter().enumerate() {
            let name = if key == "PATH" {
                text::path_start()
            } else {
                key
            };
            let group = column()
                .flex_shrink_0()
                .gap(px(if narrow { 3. } else { 1. }))
                .py(px(if narrow { 8. } else { 4. }))
                .when(index > 0, |b| b.border_t_1().border_color(rgb(p.line)));
            if !changes.contains(&key) {
                values = values.child(group.child(p.caption(text::unchanged(name))).child(before));
                continue;
            }
            let field = |caption, value: String| {
                if narrow {
                    row()
                        .items_start()
                        .gap(px(8.))
                        .child(p.caption(caption).w(px(84.)).flex_shrink_0())
                        .child(div().min_w_0().flex_1().child(value))
                } else {
                    column().flex_1().child(p.caption(caption)).child(value)
                }
            };
            let fields = if narrow {
                column()
            } else {
                row().items_start()
            };
            values = values.child(
                group
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                    .child(
                        fields
                            .flex_shrink_0()
                            .gap(px(if narrow { 3. } else { 16. }))
                            .child(field(from, before))
                            .child(field(to, after).text_color(rgb(p.accent))),
                    ),
            );
        }
        values
    }

    pub(super) fn environment_details(&self, report: &Report, narrow: bool) -> Div {
        let p = self.colors;
        let current = self
            .snapshot()
            .and_then(|s| s.env.java.first())
            .map_or_else(
                || text::undetermined().to_owned(),
                |file| file.display().to_string(),
            );
        column()
            .flex_shrink_0()
            .gap(px(if narrow { 10. } else { 3. }))
            .when(report.saved, |b| {
                b.child(div().text_color(rgb(p.accent)).child(text::sign_in()))
            })
            .when(!report.preview.changes(), |b| {
                let options = self.environment.options;
                b.child(
                    if !options.java_home
                        && !options.path
                        && (!options.jdk_home || report.preview.is_jre())
                    {
                        text::env_no_selection()
                    } else {
                        text::already_saved()
                    },
                )
            })
            .child(self.environment_values(report, narrow))
            .when(
                self.environment.home.is_some() && !report.saved && self.environment.options.path,
                |b| b.child(p.caption(text::env_path_hint())),
            )
            .when(
                matches!(report.priority, Priority::SystemConflict(_))
                    && self.environment.home.is_some(),
                |b| b.child(p.caption(text::env_conflict_help())),
            )
            .when(report.preview.is_jre(), |b| {
                b.child(p.caption(text::jre_warning()))
            })
            .child(p.caption(text::manager_path(current)))
            .child(p.caption(text::stale_processes()))
    }
}
