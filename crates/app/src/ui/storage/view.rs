use super::{
    Manager, StorageAction, StoragePlan,
    presentation::{folder, labeled_folder},
};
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

#[derive(Clone, Copy)]
enum Button {
    Back,
    Retry,
    Trash,
    Restore(usize),
    Purge(usize),
    Confirm(StorageAction),
}

impl Manager {
    fn storage_button(&self, action: Button, cx: &Context<'_, Self>) -> Stateful<Div> {
        let p = self.colors;
        let label = match action {
            Button::Back => text::back_key(),
            Button::Retry => text::retry_key(),
            Button::Trash => text::trash_key(),
            Button::Restore(_) => text::restore(),
            Button::Purge(_) => text::purge_open(),
            Button::Confirm(StorageAction::Purge) => text::purge_confirm(),
            Button::Confirm(StorageAction::Import) => text::copy_key(),
            Button::Confirm(StorageAction::Remove) => text::trash_confirm(),
            Button::Confirm(StorageAction::Restore) => text::restore_key(),
        };
        let primary = matches!(action, Button::Confirm(_));
        let danger = matches!(
            action,
            Button::Purge(_) | Button::Confirm(StorageAction::Purge)
        );
        let color = if danger { p.warn } else { p.accent };
        let index = if let Button::Restore(i) | Button::Purge(i) = action {
            i
        } else {
            0
        };
        row()
            .id((label, index))
            .role(gpui_kit::Role::Button)
            .aria_label(label)
            .flex_shrink_0()
            .h(px(34.))
            .px(px(12.))
            .rounded(px(5.))
            .bg(rgb(if primary {
                color
            } else if danger {
                p.panel
            } else {
                p.selected
            }))
            .when(!primary, |button| {
                button.border_1().border_color(rgb(p.line))
            })
            .text_color(rgb(if primary { p.bg } else { color }))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|b| b.opacity(0.85))
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus.focus(window, cx);
                match action {
                    Button::Back if this.storage.purging() => this.open_storage(None, cx),
                    Button::Back => this.act(Action::Back, window, cx),
                    Button::Retry => this.refresh_storage(cx),
                    Button::Trash => this.open_storage(None, cx),
                    Button::Purge(index) => this.preview_purge(index, cx),
                    Button::Restore(index) => this.storage.restore_preview(index),
                    Button::Confirm(_) => this.confirm_storage(cx),
                }
                cx.notify();
            }))
    }

    fn storage_preview(&self, plan: &StoragePlan, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let (title, hint) = match plan.action() {
            StorageAction::Import => (text::import_title(), text::import_info()),
            StorageAction::Remove => (text::trash_title(), text::trash_info()),
            StorageAction::Restore => (text::restore_java(), text::restore_info()),
            StorageAction::Purge => (text::purge_title(), text::purge_warning()),
        };
        let digest = plan.digest();
        let checksum = if narrow {
            let (a, b) = digest.split_at(32);
            format!("{a}\n{b}")
        } else {
            digest.into()
        };
        let details = column()
            .gap(px(8.))
            .p(px(16.))
            .rounded(px(5.))
            .bg(rgb(p.panel))
            .flex_shrink_0()
            .when(plan.action() == StorageAction::Purge, |d| {
                let (files, bytes) = plan.purge_size();
                d.child(
                    row()
                        .items_start()
                        .gap(px(8.))
                        .child(p.icon("triangle-alert").text_color(rgb(p.warn)))
                        .child(
                            column()
                                .flex_1()
                                .gap(px(4.))
                                .child(div().text_color(rgb(p.warn)).child(hint))
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(
                                    text::purge_size(files, crate::ui::activity::amount(bytes)),
                                )),
                        ),
                )
                .child(div().h(px(1.)).bg(rgb(p.line)))
            })
            .child(labeled_folder(
                p,
                text::source_folder(),
                &plan.source().to_string_lossy(),
            ))
            .when(plan.action() != StorageAction::Purge, |d| {
                d.child(labeled_folder(
                    p,
                    text::target_folder(),
                    &plan.destination().to_string_lossy(),
                ))
            })
            .child(
                column()
                    .gap(px(2.))
                    .child(p.caption(text::folder_hash()))
                    .child(div().font_family("Consolas").child(checksum)),
            )
            .when(plan.action() != StorageAction::Purge, |d| {
                d.child(p.caption(hint))
            });
        column()
            .flex_1()
            .gap(px(12.))
            .p(px(16.))
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{title}  {}", plan.version().unwrap_or_default())),
            )
            .child(
                column()
                    .h_auto()
                    .when(
                        narrow || plan.action() != StorageAction::Purge,
                        Styled::flex_1,
                    )
                    .child(details)
                    .overflow_y_scrollbar(),
            )
            .child(
                row()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .flex_wrap()
                    .child(self.storage_button(Button::Confirm(plan.action()), cx))
                    .child(self.storage_button(Button::Back, cx)),
            )
    }

    fn storage_error_target(&self, home: &std::path::Path) -> Div {
        let version = self
            .snapshot()
            .and_then(|snapshot| {
                snapshot
                    .inventory
                    .installations
                    .iter()
                    .find(|i| i.home == home)
            })
            .and_then(|i| i.version.as_deref());
        let fallback = text::unknown_release();
        column()
            .flex_shrink_0()
            .gap(px(4.))
            .child(format!("Java {}", version.unwrap_or(fallback)))
            .child(folder(self.colors, &home.to_string_lossy()))
    }

    fn trash_details(&self, plan: &StoragePlan, narrow: bool) -> Div {
        column()
            .gap(px(4.))
            .min_w_0()
            .when(!narrow, Styled::flex_1)
            .when(narrow, Styled::w_full)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("Java {}", plan.version().unwrap_or_default())),
            )
            .child(folder(self.colors, &plan.source().to_string_lossy()).text_size(px(13.)))
    }

    pub(in crate::ui) fn storage_page(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let s = &self.storage;
        if let Some(plan) = &s.preview {
            return self.storage_preview(plan, narrow, cx);
        }
        let busy = s.activity().is_some();
        let title = if s.request.is_some() || s.success.is_some() {
            text::storage()
        } else {
            text::trash_label()
        };
        let mut body = column().flex_1().gap(px(12.)).p(px(16.)).child(
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        );
        let mut list = column()
            .id("trash-list")
            .flex_1()
            .gap(px(8.))
            .overflow_y_scroll()
            .track_scroll(&s.scroll);
        if busy {
            list = list.child(if s.writing == Some(StorageAction::Purge) {
                text::purge_running()
            } else if s.writing() {
                text::working()
            } else {
                text::verifying()
            });
        } else if let Some(note) = s.notification.as_ref().filter(|_| s.showing_result) {
            list = list.child(note.inline_result(p));
        } else if let Some(message) = &s.success {
            list = list.child(div().text_color(rgb(p.accent)).child(message.clone()));
        } else {
            if s.errors.is_empty() && s.trash.is_empty() {
                list = list.child(text::empty_trash());
            }
            for (index, plan) in s.trash.iter().enumerate() {
                list = list.child(
                    row()
                        .gap(px(8.))
                        .p(px(12.))
                        .rounded(px(5.))
                        .flex_shrink_0()
                        .when(narrow, |r| r.flex_col().items_start())
                        .bg(rgb(if s.selected == index {
                            p.selected
                        } else {
                            p.panel
                        }))
                        .child(self.trash_details(plan, narrow))
                        .child(
                            row()
                                .gap(px(8.))
                                .flex_wrap()
                                .child(self.storage_button(Button::Restore(index), cx))
                                .child(self.storage_button(Button::Purge(index), cx)),
                        ),
                );
            }
            if !s.showing_result
                && !s.errors.is_empty()
                && let Some((home, _)) = &s.request
            {
                list = list.child(self.storage_error_target(home));
            }
            for error in &s.errors {
                list = list.child(div().text_color(rgb(p.warn)).child(error.clone()));
            }
        }
        body = body.child(
            column()
                .flex_1()
                .relative()
                .child(list)
                .vertical_scrollbar(&s.scroll),
        );
        if !busy && !s.trash.is_empty() {
            body = body.child(p.caption(text::purge_keys()));
        }
        body.child(
            row()
                .gap(px(8.))
                .flex_shrink_0()
                .when(!s.stale && !s.errors.is_empty(), |r| {
                    r.child(self.storage_button(Button::Retry, cx))
                })
                .when(s.success.is_some(), |r| {
                    r.child(self.storage_button(Button::Trash, cx))
                })
                .child(self.storage_button(Button::Back, cx)),
        )
    }
}
