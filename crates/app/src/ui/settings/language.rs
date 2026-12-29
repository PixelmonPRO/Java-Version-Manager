use super::{Change, Manager};
use crate::ui::{
    Action,
    style::{column, row},
};
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, StatefulInteractiveElement,
    Styled, div, prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::{self, Language, text};

impl Manager {
    pub(super) fn language_options(&self, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let selected = self.settings.prefs.language;
        let [ru, en, de, es, fr, pt, zh] = Language::ALL.map(Some);
        let groups = [[None, ru, en, de], [es, fr, pt, zh]];
        let button = |choice: Option<Language>| {
            let label = choice.map_or_else(text::system_language, Language::name);
            let id = choice.map_or("system", Language::code);
            let active = choice == selected;
            let color = if active { p.bg } else { p.fg };
            let button = match choice {
                None | Some(Language::PtBr) => row().w(px(168.)).flex_shrink_0(),
                Some(_) => row().flex_1(),
            };
            button
                .id((
                    "language",
                    choice.map_or(0, |lang| usize::from(lang as u8).saturating_add(1)),
                ))
                .accessibility_id(format!("language-{id}"))
                .role(gpui_kit::Role::Button)
                .aria_label(format!("{} · {label}", text::language()))
                .aria_toggled(if active {
                    gpui_kit::Toggled::True
                } else {
                    gpui_kit::Toggled::False
                })
                .justify_center()
                .h(px(32.))
                .gap(px(5.))
                .rounded(px(5.))
                .bg(rgb(if active { p.accent } else { p.panel }))
                .text_color(rgb(color))
                .cursor_pointer()
                .hover(move |b| {
                    if active {
                        b.opacity(0.9)
                    } else {
                        b.bg(rgb(p.hover))
                    }
                })
                .when(active || choice.is_none(), |b| {
                    b.child(
                        p.icon(if active { "check" } else { "globe" })
                            .text_color(rgb(color)),
                    )
                })
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.act(Action::Settings(Change::Language(choice)), window, cx);
                }))
        };
        column()
            .flex_shrink_0()
            .gap(px(6.))
            .pb(px(5.))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                row()
                    .gap(px(7.))
                    .child(p.icon("languages"))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text::interface_language()),
                    )
                    .child(p.caption(i18n::current().name()))
                    .child(div().flex_1())
                    .child(p.caption("Ctrl+G")),
            )
            .child(row().flex_wrap().gap(px(4.)).children(groups.map(|group| {
                row()
                    .flex_1()
                    .min_w(px(480.))
                    .gap(px(4.))
                    .children(group.map(button))
            })))
    }
}
