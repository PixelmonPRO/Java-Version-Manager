use super::{Manager, Package, Preview};
use crate::ui::{
    Action, Page,
    style::{column, row},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, component::scroll::ScrollableElement as _, div, px, rgb,
};
use java_manager_core::i18n::text;

#[derive(Clone, Copy)]
pub(super) enum Button {
    Check,
    Catalog,
    Separate(usize),
    Github,
    Download,
    Restart,
    Plan(usize, Preview),
    Cancel,
    Confirm(Preview),
}

impl Manager {
    pub(super) fn update_button(&self, action: Button, cx: &Context<'_, Self>) -> Stateful<Div> {
        let p = self.colors;
        let generation = self.updates.generation;
        let (label, icon, primary) = match action {
            Button::Check => (
                text::check_key(),
                "refresh-cw",
                self.updates_available() == 0,
            ),
            Button::Separate(i) => (
                text::updates_separate(),
                "package-plus",
                i == self.updates.selected,
            ),
            Button::Catalog if self.catalog.has_plan() => {
                (text::return_to_build(), "arrow-right", false)
            }
            Button::Catalog => (text::open_catalog(), "package-plus", false),
            Button::Github => (text::github_key(), "external-link", false),
            Button::Download
                if self.updates.reverted.is_some() || self.updates.download_error.is_some() =>
            {
                (text::manager_retry(), "refresh-cw", true)
            }
            Button::Download => (text::manager_download(), "download", true),
            Button::Restart => (text::manager_restart(), "refresh-cw", true),
            Button::Plan(_, Preview::Update) => (text::update(), "download", true),
            Button::Plan(_, Preview::Rollback) => (text::rollback(), "rotate-ccw", false),
            Button::Cancel => (text::cancel_key(), "x", false),
            Button::Confirm(Preview::Update) => (text::install_key(), "download", true),
            Button::Confirm(Preview::Rollback) => (text::rollback_key(), "rotate-ccw", true),
        };
        let (index, key) = match action {
            Button::Separate(i) | Button::Plan(i, Preview::Update) => (i, Some("Enter")),
            Button::Plan(i, Preview::Rollback) => (i, Some("R")),
            _ => (0, None),
        };
        let fg = if primary { p.bg } else { p.accent };
        row()
            .id((label, index))
            .role(gpui_kit::Role::Button)
            .aria_label(label)
            .flex_shrink_0()
            .h(px(34.))
            .gap(px(7.))
            .px(px(12.))
            .rounded(px(5.))
            .bg(rgb(if primary { p.accent } else { p.selected }))
            .text_color(rgb(fg))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|b| b.opacity(0.85))
            .child(p.icon(icon).text_color(rgb(fg)))
            .child(label)
            .when_some(
                key.filter(|_| index == self.updates.selected),
                |button, key| {
                    button
                        .aria_keyshortcuts(key)
                        .child(div().text_size(px(12.)).child(key))
                },
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                if generation != this.updates.generation {
                    return;
                }
                this.focus.focus(window, cx);
                match action {
                    Button::Check => this.check_updates(cx),
                    Button::Download => this.download_manager(cx),
                    Button::Restart => this.restart_manager(cx),
                    Button::Separate(i) => this.open_update(i),
                    Button::Catalog => this.act(Action::Tab(Page::Catalog), window, cx),
                    Button::Github => {
                        this.updates_key("g", false, cx);
                    }
                    Button::Plan(i, kind) => this.updates.preview(i, kind),
                    Button::Cancel => this.updates.cancel_preview(),
                    Button::Confirm(_) => this.confirm_update(cx),
                }
                cx.notify();
            }))
    }

    fn open_update(&mut self, index: usize) {
        if self.updates.busy() {
            return;
        }
        let Some(item) = self.updates.packages.get(index) else {
            return;
        };
        if let Some(choice) = item.choice() {
            if self.catalog.has_plan() {
                return;
            }
            self.updates.selected = index;
            self.catalog.apply_defaults(choice);
            self.navigate(Page::Catalog);
        } else {
            self.updates.preview(index, Preview::Update);
        }
    }

    pub(in crate::ui) fn updates_key(
        &mut self,
        key: &str,
        ctrl: bool,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let u = &mut self.updates;
        match (ctrl, key) {
            (false, "f5") => self.check_updates(cx),
            (false, "escape") => u.cancel_preview(),
            (true, "enter") => self.confirm_update(cx),
            (false, "enter" | "r" | "к")
                if u.preview.is_none()
                    && u.selected().is_some()
                    && !(u.scroll.top_item()..=u.scroll.bottom_item()).contains(&u.selected) =>
            {
                u.scroll.scroll_to_item(u.selected);
            }
            (false, "enter") if u.preview.is_none() => {
                let index = u.selected;
                self.open_update(index);
            }
            (false, "r" | "к") if u.preview.is_none() => u.preview(u.selected, Preview::Rollback),
            (false, "up" | "down") if u.preview.is_none() => {
                u.selected = if key == "up" {
                    u.selected.saturating_sub(1)
                } else {
                    u.selected
                        .saturating_add(1)
                        .min(u.packages.len().saturating_sub(1))
                };
                u.scroll.scroll_to_item(u.selected);
            }
            (false, "g" | "п") => {
                if let Some(Ok(Some(release))) = &u.manager {
                    cx.open_url(&release.url());
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(super) fn update_preview(
        &self,
        (item, action): (&Package, Preview),
        narrow: bool,
        cx: &Context<'_, Self>,
    ) -> Div {
        let p = self.colors;
        let java = &item.java;
        let (title, target, source, hash) = match action {
            Preview::Update => {
                let Some(plan) = item.plan() else {
                    return column();
                };
                (
                    text::java_update(),
                    plan.version(),
                    plan.url(),
                    plan.checksum(),
                )
            }
            Preview::Rollback => {
                let Some((version, hash)) = java.backup() else {
                    return column();
                };
                (text::java_rollback(), version, text::local_backup(), hash)
            }
        };
        let details = column()
            .gap(px(7.))
            .p(px(14.))
            .bg(rgb(p.panel))
            .flex_shrink_0()
            .rounded(px(6.))
            .child(
                div()
                    .text_size(px(18.))
                    .text_color(rgb(p.accent))
                    .child(format!("{}  →  {target}", java.version())),
            )
            .child(p.caption(text::install_dir()))
            .child(java.path().display().to_string())
            .child(p.caption(text::source()))
            .child(source.to_owned())
            .child(p.caption(text::archive_hash()))
            .child(div().font_family("Consolas").child(if narrow {
                format!(
                    "{}\n{}",
                    hash.get(..32).unwrap_or_default(),
                    hash.get(32..).unwrap_or_default()
                )
            } else {
                hash.to_owned()
            }));
        let content = column().h_auto().child(details);
        column()
            .flex_1()
            .gap(px(12.))
            .p(px(16.))
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{title}  ·  {}", java.label())),
            )
            .child(content.overflow_y_scrollbar())
            .child(p.caption(text::update_info()))
            .child(
                row()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(self.update_button(Button::Confirm(action), cx))
                    .child(self.update_button(Button::Cancel, cx)),
            )
    }
}
