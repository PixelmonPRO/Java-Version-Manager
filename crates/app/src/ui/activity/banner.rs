use super::{Manager, STEPS, Transfer};
use crate::ui::{
    Action, Page,
    style::{column, row},
};
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, StatefulInteractiveElement,
    Styled, div, prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;

impl Manager {
    fn can_open_transfer(&self, target: Page) -> bool {
        self.page != target
            && self.editor.is_none()
            && !self.settings.confirm_reset
            && self.settings.pending_alias.is_none()
            && !self.updates.previewing()
            && !matches!(
                self.page,
                Page::Storage | Page::Environment | Page::About | Page::Properties
            )
    }

    pub(super) fn transfer_banner(
        &self,
        transfer: Transfer,
        more: usize,
        cx: &Context<'_, Self>,
    ) -> Div {
        let p = self.colors;
        let target = transfer.build.page;
        let (tab, key) = if target == Page::Catalog {
            (text::catalog(), "Ctrl+4")
        } else {
            (text::updates(), "Ctrl+5")
        };
        let (step, description) = transfer.details();
        let steps = if transfer.build.manager { 2 } else { STEPS };
        let percentage = transfer.percentage();
        let label = format!("{} · {description}", transfer.build.title);
        let heading = row()
            .gap(px(8.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(transfer.build.title),
            )
            .when_some(percentage, |r, value| {
                r.child(
                    div()
                        .flex_shrink_0()
                        .text_color(rgb(p.accent))
                        .child(format!("{value}%")),
                )
            })
            .when(more > 0, |r| {
                r.child(p.caption(format!("+{more}")).flex_shrink_0())
            });
        let details = row()
            .gap(px(8.))
            .child(
                p.caption(description)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(p.accent)),
            )
            .when(step > 0, |r| {
                let label = if transfer.build.manager {
                    text::manager_step(step, steps)
                } else {
                    format!("{step}/{steps}")
                };
                r.child(p.caption(label).flex_shrink_0())
            });
        let body = row()
            .id("transfer-banner")
            .h(px(52.))
            .gap(px(8.))
            .px(px(12.))
            .bg(rgb(p.selected))
            .when(transfer.build.manager, |r| {
                r.child(
                    gpui_kit::img(std::sync::Arc::clone(&crate::ui::shell::BRAND))
                        .size(px(28.))
                        .rounded(px(7.)),
                )
            })
            .when(!transfer.build.manager, |r| {
                r.child(transfer.build.vendor.badge(p, 28.))
            })
            .child(column().flex_1().child(heading).child(details))
            .when(self.can_open_transfer(target), |r| {
                r.role(gpui_kit::Role::Button)
                    .aria_label(format!("{tab} · {label}"))
                    .aria_keyshortcuts(key)
                    .cursor_pointer()
                    .hover(move |r| r.bg(rgb(p.hover)))
                    .child(
                        row()
                            .gap(px(4.))
                            .flex_shrink_0()
                            .child(p.caption(tab).text_color(rgb(p.accent)))
                            .child(p.icon("chevron-right").text_color(rgb(p.accent))),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.can_open_transfer(target) {
                            this.act(Action::Tab(target), window, cx);
                        }
                    }))
            });
        column()
            .h(px(56.))
            .flex_shrink_0()
            .child(body)
            .child(super::transfer::meter(
                "activity-progress",
                label,
                percentage,
                p,
                px(4.),
            ))
    }
}
