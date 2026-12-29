mod appearance;
mod data;

use super::{Change, Manager, Motion, Section};
use crate::ui::{
    Action,
    style::{column, row},
};
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, component::scroll::ScrollableElement as _, div,
    prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;

fn settings_group(narrow: bool, wide_gap: f32) -> Div {
    column()
        .flex_shrink_0()
        .gap(px(if narrow { 1. } else { wide_gap }))
}

impl Manager {
    fn setting_button(
        &self,
        change: Change,
        label: &'static str,
        icon: &str,
        selected: bool,
        cx: &Context<'_, Self>,
    ) -> Stateful<Div> {
        let p = self.colors;
        let color = if selected { p.bg } else { p.fg };
        row()
            .id(if let Change::Motion(mode) = &change {
                match mode {
                    Motion::System => "motion-system",
                    Motion::On => "motion-on",
                    Motion::Off => "motion-off",
                }
            } else if matches!(change, Change::Section(Section::Catalog)) {
                "catalog-defaults"
            } else {
                label
            })
            .flex_shrink_0()
            .h(px(32.))
            .px(px(10.))
            .gap(px(6.))
            .rounded(px(5.))
            .cursor_pointer()
            .text_color(rgb(color))
            .when(selected, |s| s.bg(rgb(p.accent)))
            .hover(move |s| {
                if selected {
                    s.opacity(0.9)
                } else {
                    s.bg(rgb(p.hover))
                }
            })
            .active(|s| s.opacity(0.72))
            .child(
                p.icon(if selected { "check" } else { icon })
                    .text_color(rgb(color)),
            )
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.act(Action::Settings(change.clone()), window, cx);
            }))
    }

    fn reset_settings(&self, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let actions = row().gap(px(8.)).flex_shrink_0();
        if let Some((path, alias)) = &self.settings.pending_alias {
            let home = path.display().to_string();
            return column()
                .gap(px(4.))
                .flex_shrink_0()
                .child(
                    div()
                        .text_color(rgb(p.warn))
                        .child(text::release_alias(alias)),
                )
                .child(
                    p.caption(home.clone())
                        .truncate()
                        .id("release-home")
                        .tooltip(move |w, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(home.clone()).build(w, cx)
                        }),
                )
                .child(
                    actions
                        .child(self.setting_button(
                            Change::Cancel,
                            text::cancel_key(),
                            "x",
                            false,
                            cx,
                        ))
                        .child(self.setting_button(
                            Change::ConfirmAlias,
                            text::release_alias_key(),
                            "check",
                            true,
                            cx,
                        )),
                );
        }
        if self.settings.confirm_reset {
            return column()
                .gap(px(6.))
                .flex_shrink_0()
                .child(div().text_color(rgb(p.warn)).child(text::reset_confirm()))
                .child(
                    actions
                        .child(self.setting_button(
                            Change::Cancel,
                            text::cancel_key(),
                            "x",
                            false,
                            cx,
                        ))
                        .child(self.setting_button(
                            Change::ConfirmReset,
                            text::reset_key(),
                            "rotate-ccw",
                            true,
                            cx,
                        )),
                );
        }
        actions.child(self.setting_button(
            Change::AskReset,
            text::reset_settings(),
            "rotate-ccw",
            false,
            cx,
        ))
    }

    fn settings_tabs(&self, cx: &Context<'_, Self>) -> Div {
        row().flex_shrink_0().gap(px(4.)).children(
            [
                (Section::General, text::general(), "settings"),
                (Section::Catalog, text::catalog(), "package-plus"),
                (Section::Folders, text::folders(), "folder"),
                (Section::Data, text::data(), "archive"),
            ]
            .into_iter()
            .map(|(section, label, icon)| {
                self.setting_button(
                    Change::Section(section),
                    label,
                    icon,
                    self.settings.section == section,
                    cx,
                )
            }),
        )
    }

    fn settings_content(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let body = column().flex_shrink_0().gap(px(6.));
        match self.settings.section {
            Section::General => settings_group(narrow, 6.)
                .child(self.language_options(cx))
                .child(self.appearance_options(narrow, cx))
                .child(self.inventory_options(narrow, cx))
                .child(self.launch_options(narrow, cx)),
            Section::Catalog => body
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text::catalog_defaults()),
                )
                .when(self.catalog.has_plan(), |b| {
                    b.child(
                        div()
                            .text_color(rgb(p.warn))
                            .child(text::pending_defaults()),
                    )
                })
                .child(self.catalog_options(true, cx))
                .child(p.caption(text::default_keys()))
                .child(p.caption(text::manual_catalog())),
            Section::Folders => body
                .child(self.search_folders(cx))
                .child(self.folder_hint()),
            Section::Data => body
                .items_start()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text::recovery()),
                )
                .child(p.caption(text::restore_env()))
                .child(self.button(|| Action::Restore, cx))
                .child(p.caption(text::restore_trash()))
                .child(self.button(|| Action::Trash, cx))
                .child(p.caption(text::hidden_hint()))
                .child(self.button(|| Action::Collection(crate::ui::Collection::Hidden), cx))
                .child(self.saved_aliases(cx)),
        }
    }

    pub(in crate::ui) fn settings_page(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let header = column()
            .flex_shrink_0()
            .gap(px(if narrow { 4. } else { 8. }))
            .px(px(16.))
            .pt(px(if narrow { 6. } else { 12. }))
            .child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text::settings()),
                    )
                    .when(!narrow, |b| b.child(p.caption(text::section_keys())))
                    .child(self.button(|| Action::Tab(crate::ui::Page::About), cx)),
            )
            .child(self.settings_tabs(cx));
        let content = column()
            .gap(px(8.))
            .flex_1()
            .px(px(16.))
            .py(px(if narrow { 6. } else { 10. }))
            .when(!narrow, |body| body.max_w(px(1120.)))
            .when_some(self.settings.warning(), |body, message| {
                body.child(div().flex_shrink_0().text_color(rgb(p.warn)).child(message))
            })
            .child(self.settings_content(narrow, cx));
        column()
            .flex_1()
            .child(header)
            .child(content.overflow_y_scrollbar())
            .child(
                self.reset_settings(cx)
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .px(px(16.))
                    .py(px(if narrow { 4. } else { 8. })),
            )
    }
}
