use super::{Manager, ResultKey, StorageAction, StorageView};
use crate::ui::style::{column, row};
use gpui_kit::{
    ClipboardItem, Context, Div, FontWeight, InteractiveElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, component::scroll::ScrollableElement as _, div, px,
    rgb,
};
use java_manager_core::i18n::text;
use std::{io, path::Path};

pub(super) struct Notification {
    pub(super) title: &'static str,
    pub(super) name: String,
    pub(super) summary: String,
    pub(super) source: String,
    pub(super) destination: Option<String>,
    pub(super) reason: Option<String>,
    pub(super) failed: bool,
    pub(super) expanded: bool,
}

impl Notification {
    pub(super) fn new(
        action: StorageAction,
        source: &Path,
        destination: &Path,
        result: &io::Result<()>,
    ) -> Self {
        let failed = result.is_err();
        let title = match (action, failed) {
            (StorageAction::Import, false) => text::imported(),
            (StorageAction::Remove, false) => text::trashed(),
            (StorageAction::Restore, false) => text::restored(),
            (StorageAction::Import, true) => text::import_failed(),
            (StorageAction::Remove, true) => text::trash_failed(),
            (StorageAction::Restore, true) => text::restore_failed(),
            (StorageAction::Purge, false) => text::purge_done(),
            (StorageAction::Purge, true) => text::purge_failed(),
        };
        let home = if action == StorageAction::Restore {
            destination
        } else {
            source
        };
        let name = home
            .file_name()
            .unwrap_or(home.as_os_str())
            .to_string_lossy();
        let mut summary = format!("{title} · {name}");
        let reason = result.as_ref().err().map(|error| {
            let message = error.to_string();
            summary = if matches!(error.raw_os_error(), Some(32 | 33)) {
                format!("{} · {name}", text::file_in_use())
            } else {
                let reason = message.lines().next().unwrap_or(title);
                if let Some((end, _)) = reason.char_indices().nth(24) {
                    format!("{}… · {name}", &reason[..end])
                } else {
                    format!("{reason} · {name}")
                }
            };
            message
        });
        Self {
            title,
            name: name.into_owned(),
            summary,
            source: source.display().to_string(),
            destination: (action != StorageAction::Purge)
                .then(|| destination.display().to_string()),
            reason,
            failed,
            expanded: false,
        }
    }

    pub(super) fn report(&self) -> String {
        let paths = self.destination.as_ref().map_or_else(
            || self.source.clone(),
            |destination| text::transfer_paths(&self.source, destination),
        );
        let details = match &self.reason {
            Some(reason) => format!("{reason}\n{paths}"),
            None => paths,
        };
        format!("{}\n{}\n{details}", self.title, self.name)
    }
}

impl StorageView {
    pub(in crate::ui) const fn collapse_result(&mut self) {
        if let Some(note) = &mut self.notification {
            note.expanded = false;
        }
    }
}

impl Manager {
    fn toggle_result(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(note) = &mut self.storage.notification {
            note.expanded = !note.expanded;
            self.storage
                .result_scroll
                .set_offset(gpui_kit::point(px(0.), px(0.)));
            self.menu = None;
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn copy_result(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(note) = &self.storage.notification {
            cx.write_to_clipboard(ClipboardItem::new_string(note.report()));
            self.notice = Some(text::report_copied().into());
            cx.notify();
        }
    }

    pub(in crate::ui) fn result_key(
        &mut self,
        key: &gpui_kit::Keystroke,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        match self
            .storage
            .result_key(self.page, &key.key.to_lowercase(), key.modifiers.control)
        {
            ResultKey::Toggle => self.toggle_result(window, cx),
            ResultKey::Copy => self.copy_result(cx),
            ResultKey::Consume => {
                if !key.modifiers.control
                    && crate::ui::style::page_text(
                        &self.storage.result_scroll,
                        &key.key.to_lowercase(),
                    )
                {
                    cx.notify();
                }
            }
            ResultKey::Pass => return false,
        }
        true
    }

    pub(in crate::ui) fn storage_banner(&self, cx: &Context<'_, Self>) -> Option<Div> {
        let note = self.storage.banner(self.page)?;
        let p = self.colors;
        let (icon, color) = if note.failed {
            ("triangle-alert", p.warn)
        } else {
            ("circle-check", p.accent)
        };
        let button = |id: &'static str, label: &'static str| {
            row()
                .id(id)
                .role(gpui_kit::Role::Button)
                .aria_label(label)
                .flex_shrink_0()
                .h(px(28.))
                .px(px(7.))
                .rounded(px(4.))
                .cursor_pointer()
                .hover(move |b| b.bg(rgb(p.hover)))
                .text_color(rgb(p.accent))
                .child(label)
        };
        let bar = row()
            .h(px(34.))
            .gap(px(6.))
            .flex_shrink_0()
            .child(p.icon(icon).text_color(rgb(color)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(color))
                    .child(note.summary.clone()),
            )
            .child(
                button(
                    "storage-details",
                    if note.expanded {
                        text::collapse()
                    } else {
                        text::details()
                    },
                )
                .aria_keyshortcuts("F3")
                .gap(px(5.))
                .child(p.caption("F3"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.toggle_result(window, cx);
                })),
            )
            .child(
                button("storage-dismiss", text::close()).on_click(cx.listener(
                    |this, _, window, cx| {
                        this.focus.focus(window, cx);
                        this.storage.notification = None;
                        cx.notify();
                    },
                )),
            );
        Some(
            column()
                .flex_shrink_0()
                .px(px(12.))
                .bg(rgb(p.panel))
                .text_size(px(13.))
                .border_b_1()
                .border_color(rgb(p.line))
                .child(bar),
        )
    }

    pub(in crate::ui) fn result_panel(&self, cx: &Context<'_, Self>) -> Option<Div> {
        self.inventory_result_panel(false, cx)
    }

    pub(in crate::ui) fn inventory_result_panel(
        &self,
        tight: bool,
        cx: &Context<'_, Self>,
    ) -> Option<Div> {
        let note = self
            .storage
            .banner(self.page)
            .filter(|note| note.expanded)?;
        let p = self.colors;
        let color = if note.failed { p.warn } else { p.accent };
        let scroll = &self.storage.result_scroll;
        let heading = format!("{}  ·  {}", note.title, note.name);
        let back = self.result_back_label();
        let title = div()
            .id("storage-result-title")
            .flex_shrink_0()
            .line_clamp(2)
            .text_size(px(13.))
            .line_height(px(18.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(color))
            .child(heading.clone())
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(heading.clone()).build(window, cx)
            });
        let body = note
            .result_body(p, tight)
            .text_size(px(13.))
            .line_height(px(17.))
            .pr(px(12.));
        Some(
            column()
                .px(px(10.))
                .py(px(6.))
                .gap(px(4.))
                .bg(rgb(p.panel))
                .border_1()
                .border_color(rgb(p.line))
                .rounded(px(7.))
                .child(title)
                .child(
                    column()
                        .relative()
                        .flex_1()
                        .child(
                            column()
                                .id("storage-details-text")
                                .flex_1()
                                .overflow_y_scroll()
                                .track_scroll(scroll)
                                .child(body),
                        )
                        .vertical_scrollbar(scroll),
                )
                .child(
                    row()
                        .gap(px(8.))
                        .flex_shrink_0()
                        .justify_between()
                        .child(
                            row()
                                .id("storage-copy")
                                .role(gpui_kit::Role::Button)
                                .aria_label(text::copy_report())
                                .aria_keyshortcuts("Ctrl+C")
                                .h(px(24.))
                                .px(px(7.))
                                .rounded(px(4.))
                                .bg(rgb(p.selected))
                                .cursor_pointer()
                                .hover(move |b| b.bg(rgb(p.hover)))
                                .text_color(rgb(p.accent))
                                .text_size(px(13.))
                                .child(text::copy_report())
                                .on_click(cx.listener(|this, _, _, cx| this.copy_result(cx))),
                        )
                        .child(
                            row()
                                .id("storage-return")
                                .role(gpui_kit::Role::Button)
                                .aria_label(back.clone())
                                .aria_keyshortcuts("Escape")
                                .cursor_pointer()
                                .px(px(6.))
                                .gap(px(6.))
                                .h(px(24.))
                                .rounded(px(4.))
                                .hover(move |b| b.bg(rgb(p.hover)))
                                .child(p.caption(back))
                                .child(p.caption("Esc").text_color(rgb(p.accent)))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_result(window, cx);
                                })),
                        ),
                ),
        )
    }
}
