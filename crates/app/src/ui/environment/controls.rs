use super::{Manager, Priority, Report, column, row};
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, StatefulInteractiveElement,
    Styled, component::scroll::ScrollableElement as _, div, prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;

impl Manager {
    pub(super) fn environment_options(&self, report: &Report, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let options = self.environment.options;
        let toggle = |name: &'static str, key: &'static str, checked: bool| {
            row()
                .id(name)
                .role(gpui_kit::Role::Button)
                .aria_label(name)
                .h(px(32.))
                .px(px(10.))
                .rounded(px(5.))
                .cursor_pointer()
                .border_1()
                .border_color(rgb(if checked { p.accent } else { p.line }))
                .bg(rgb(if checked { p.selected } else { p.panel }))
                .text_color(rgb(if checked { p.accent } else { p.fg }))
                .hover(|b| b.opacity(0.85))
                .gap(px(8.))
                .child(
                    div()
                        .size(px(17.))
                        .rounded(px(3.))
                        .bg(rgb(p.bg))
                        .when(checked, |b| {
                            b.child(p.icon("check").text_color(rgb(p.accent)))
                        })
                        .when(!checked, |b| b.border_1().border_color(rgb(p.muted))),
                )
                .child(name)
                .child(p.caption(key.to_ascii_uppercase()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.environment_key(key, false, cx);
                }))
        };
        row()
            .gap(px(8.))
            .flex_shrink_0()
            .child(toggle("JAVA_HOME", "h", options.java_home))
            .child(toggle("PATH", "p", options.path))
            .when(!report.preview.is_jre(), |b| {
                b.child(toggle("JDK_HOME", "j", options.jdk_home))
            })
    }

    fn pending_summary(&self, report: &Report, restore: bool) -> Div {
        let p = self.colors;
        let warning = if restore {
            text::restore_warning()
        } else {
            text::backup_warning()
        };
        row()
            .flex_shrink_0()
            .flex_wrap()
            .justify_between()
            .px(px(12.))
            .py(px(4.))
            .gap_x(px(12.))
            .line_height(px(18.))
            .child(
                p.caption(report.summary())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.accent)),
            )
            .child(
                row()
                    .gap(px(5.))
                    .child(p.icon("undo-2").size(px(14.)).text_color(rgb(p.muted)))
                    .child(p.caption(warning).text_color(rgb(p.fg))),
            )
    }

    pub(in crate::ui) fn environment_page(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let view = &self.environment;
        let restore = view.home.is_none();
        let button = |label: &'static str, primary: bool| {
            row()
                .id(label)
                .role(gpui_kit::Role::Button)
                .aria_label(label)
                .h(px(34.))
                .px(px(12.))
                .rounded(px(5.))
                .cursor_pointer()
                .flex_shrink_0()
                .bg(rgb(if primary { p.accent } else { p.selected }))
                .text_color(rgb(if primary { p.bg } else { p.accent }))
                .font_weight(FontWeight::SEMIBOLD)
                .hover(|b| b.opacity(0.85))
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.environment_key(if primary { "enter" } else { "escape" }, primary, cx);
                }))
        };
        column()
            .flex_1()
            .child(
                self.environment_body(narrow, cx)
                    .flex_1()
                    .overflow_y_scrollbar(),
            )
            .when_some(
                view.report
                    .as_ref()
                    .filter(|report| matches!(report.priority, Priority::SystemConflict(_))),
                |b, report| b.child(self.environment_priority(report, cx).mt(px(8.))),
            )
            .when_some(
                view.report.as_ref().filter(|_| view.pending()),
                |b, report| b.child(self.pending_summary(report, restore)),
            )
            .child(
                row()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(8.))
                    .gap(px(10.))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .when(view.pending(), |b| {
                        b.child(button(
                            if restore {
                                text::restore_key()
                            } else {
                                text::apply_key()
                            },
                            true,
                        ))
                    })
                    .child(button(
                        if view.pending() || view.loading.is_some() {
                            text::cancel_key()
                        } else {
                            text::inventory_key()
                        },
                        false,
                    )),
            )
    }
}
