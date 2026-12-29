use super::{Manager, Outcome, Package, Preview, Write, controls::Button};
use crate::ui::style::{column, row};
use crate::ui::vendor::Vendor;
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, component::scroll::ScrollableElement as _, div,
    prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;

impl Manager {
    fn manager_release(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let u = &self.updates;
        let (message, color) = match &u.manager {
            Some(Ok(Some(release))) if matches!(u.writing, Some(Write::Manager { .. })) => (
                format!("{}  →  {}", env!("CARGO_PKG_VERSION"), release.tag()),
                p.accent,
            ),
            Some(Ok(Some(release))) if u.ready.is_some() => {
                (text::manager_verified(release.tag()), p.accent)
            }
            Some(Ok(Some(release))) if release.can_download() => {
                (text::manager_available(release.tag()), p.accent)
            }
            None if u.checking() => (text::checking_github().into(), p.muted),
            None => (text::stable_releases().into(), p.muted),
            Some(Err(e)) => (text::github_error(e), p.warn),
            Some(Ok(None)) => (text::no_releases().into(), p.muted),
            Some(Ok(Some(release))) => (text::manual_update(release.tag()), p.accent),
        };
        let mut details = row()
            .gap(px(8.))
            .flex_1()
            .min_w_0()
            .child(
                p.icon("circle-arrow-up")
                    .size(px(24.))
                    .text_color(rgb(p.accent)),
            )
            .child(
                column()
                    .gap(px(1.))
                    .flex_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(concat!(
                        "Java Version Manager   ",
                        env!("CARGO_PKG_VERSION")
                    )))
                    .child(p.caption(message).text_color(rgb(color))),
            );
        let mut actions = row().flex_shrink_0().gap(px(8.)).flex_wrap();
        if let Some(Ok(Some(release))) = &u.manager {
            actions = actions.child(self.update_button(Button::Github, cx));
            if !u.busy() && release.can_download() {
                let button = if u.ready.is_some() {
                    Button::Restart
                } else {
                    Button::Download
                };
                actions = actions.child(self.update_button(button, cx));
            }
        }
        if narrow {
            details = details.flex_none();
        }
        column()
            .gap(px(8.))
            .px(px(10.))
            .py(px(6.))
            .flex_shrink_0()
            .rounded(px(6.))
            .bg(rgb(p.panel))
            .child(if narrow && matches!(u.manager, Some(Ok(Some(_)))) {
                column().gap(px(6.)).child(details).child(actions)
            } else {
                row().gap(px(8.)).child(details).child(actions)
            })
            .when_some(u.download_error.as_ref(), |card, error| {
                card.child(div().text_color(rgb(p.warn)).child(error.clone()))
            })
            .when(u.reverted, |card| {
                card.child(
                    row()
                        .gap(px(8.))
                        .text_color(rgb(p.warn))
                        .child(p.icon("triangle-alert").text_color(rgb(p.warn)))
                        .child(
                            div()
                                .flex_1()
                                .child(text::manager_reverted(env!("CARGO_PKG_VERSION"))),
                        ),
                )
            })
    }

    fn update_row(
        &self,
        (index, item): (usize, &Package),
        narrow: bool,
        cx: &Context<'_, Self>,
    ) -> Stateful<Div> {
        let p = self.colors;
        let u = &self.updates;
        let selected = u.selected == index;
        let border = if p.dark { p.panel } else { p.line };
        let home = item.java.path();
        let stacked = narrow && item.java.backup().is_some() && item.plan().is_some();
        let java = &item.java;
        let label = java.label();
        let (status, color) = match &item.check {
            None if java.offline().is_some() => {
                (java.offline().unwrap_or_default().into(), p.muted)
            }
            None if u.checking() => (text::checking().into(), p.muted),
            None => (text::unchecked().into(), p.muted),
            Some(Err(e)) => (text::check_failed(e), p.warn),
            Some(Ok(Outcome::Managed(None))) => (text::up_to_date().into(), p.muted),
            Some(Ok(Outcome::External {
                version,
                newer: false,
            })) => (text::updates_current(version), p.muted),
            Some(Ok(Outcome::External {
                version,
                newer: true,
            })) => (text::available(version), p.accent),
            Some(Ok(Outcome::Missing)) => (text::build_missing().into(), p.muted),
            Some(Ok(Outcome::Managed(Some(plan)))) => (text::available(plan.version()), p.accent),
        };
        let actions = row()
            .gap(px(8.))
            .when(java.backup().is_some(), |r| {
                r.child(self.update_button(Button::Plan(index, Preview::Rollback), cx))
            })
            .when(item.choice().is_some() && !self.catalog.has_plan(), |r| {
                r.child(self.update_button(Button::Separate(index), cx))
            })
            .when(item.plan().is_some(), |r| {
                r.child(self.update_button(Button::Plan(index, Preview::Update), cx))
            });
        row()
            .id(("update", index))
            .gap(px(8.))
            .flex_shrink_0()
            .px(px(10.))
            .py(px(if narrow { 5. } else { 8. }))
            .when(stacked, |r| r.flex_col().items_start())
            .bg(rgb(if selected { p.selected } else { p.panel }))
            .rounded(px(5.))
            .when(!p.dark, Styled::border_1)
            .border_l_2()
            .border_color(rgb(if selected { p.accent } else { border }))
            .cursor_pointer()
            .hover(move |r| r.bg(rgb(p.hover)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this
                    .updates
                    .packages
                    .get(index)
                    .is_none_or(|p| p.java.path() != home)
                {
                    return;
                }
                this.updates.selected = index;
                cx.notify();
            }))
            .child(
                column()
                    .gap(px(1.))
                    .min_w_0()
                    .when(stacked, Styled::w_full)
                    .when(!stacked, Styled::flex_1)
                    .child(
                        row()
                            .gap(px(7.))
                            .child(Vendor::named(&label).badge(p, 22.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .flex_1()
                                    .min_w_0()
                                    .child(format!("{label}   {}", java.version())),
                            ),
                    )
                    .child(
                        p.caption(format!(
                            "{}   ·   {status}",
                            if java.managed().is_some() {
                                text::managed()
                            } else {
                                text::external()
                            }
                        ))
                        .text_color(rgb(color)),
                    )
                    .child(p.caption(java.path().display().to_string()).truncate()),
            )
            .when(
                !u.busy() && (java.backup().is_some() || item.available()),
                |r| r.child(actions),
            )
    }

    fn empty_packages(&self, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let explanation = text::updates_external_info();
        column()
            .gap(px(10.))
            .p(px(16.))
            .rounded(px(6.))
            .bg(rgb(p.panel))
            .flex_shrink_0()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text::add_catalog()),
            )
            .child(p.caption(explanation))
            .child(row().child(self.update_button(Button::Catalog, cx)))
    }

    fn update_status(&self, result: &std::io::Result<String>) -> Div {
        let p = self.colors;
        match result {
            Ok(text) => row()
                .gap(px(8.))
                .text_color(rgb(p.accent))
                .child(p.icon("check").text_color(rgb(p.accent)))
                .child(text.clone()),
            Err(error) => row()
                .items_start()
                .flex_shrink_0()
                .gap(px(8.))
                .text_color(rgb(p.warn))
                .child(p.icon("triangle-alert").text_color(rgb(p.warn)))
                .child(
                    column()
                        .flex_1()
                        .gap(px(3.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(text::replace_failed()),
                        )
                        .child(div().text_color(rgb(p.fg)).child(error.to_string())),
                ),
        }
    }

    fn installed_summary(&self) -> Div {
        let p = self.colors;
        let u = &self.updates;
        row()
            .flex_shrink_0()
            .gap(px(8.))
            .child(p.icon("layers"))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(17.))
                    .child(text::updates_installed()),
            )
            .child(p.caption(u.packages.len().to_string()))
            .flex_wrap()
            .when_some(u.summary(), |r, count| {
                r.child(
                    p.caption(text::updates_count(count))
                        .text_color(rgb(if count > 0 { p.accent } else { p.muted }))
                        .font_weight(FontWeight::SEMIBOLD),
                )
            })
    }

    fn update_selection(&self, selected: &Package, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let u = &self.updates;
        let summary = format!("{}   {}", selected.java.label(), selected.java.version());
        row()
            .gap(px(8.))
            .flex_shrink_0()
            .when(u.packages.len() > 1, |r| {
                r.child(p.caption(text::arrow_select()))
                    .child(p.caption(format!(
                        "{}/{}",
                        u.selected.saturating_add(1),
                        u.packages.len()
                    )))
            })
            .child(p.caption(summary).flex_1().truncate())
            .child(
                row()
                    .id("reveal-update")
                    .gap(px(5.))
                    .h(px(24.))
                    .role(gpui_kit::Role::Button)
                    .aria_label(text::reveal())
                    .cursor_pointer()
                    .hover(move |b| b.bg(rgb(p.hover)))
                    .child(p.icon("locate-fixed").text_color(rgb(p.accent)))
                    .child(p.caption(text::show()).text_color(rgb(p.accent)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.updates.scroll.scroll_to_item(this.updates.selected);
                        cx.notify();
                    })),
            )
    }

    fn catalog_context(&self, cx: &Context<'_, Self>) -> Option<Div> {
        let p = self.colors;
        if let Some(title) = self.catalog.active_title() {
            return Some(
                row()
                    .flex_shrink_0()
                    .gap(px(8.))
                    .child(p.icon("package").text_color(rgb(p.accent)))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(self.update_button(Button::Catalog, cx)),
            );
        }
        self.updates
            .packages
            .iter()
            .any(|item| item.choice().is_some())
            .then(|| p.caption(text::updates_external_info()))
    }

    pub(in crate::ui) fn updates_page(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let u = &self.updates;
        if let Some(action) = u.preview
            && let Some(item) = u.selected()
        {
            return self.update_preview((item, action), narrow, cx);
        }
        let mut body = column()
            .flex_1()
            .px(px(if narrow { 10. } else { 16. }))
            .py(px(8.))
            .gap(px(if narrow { 5. } else { 8. }))
            .child(
                row()
                    .justify_between()
                    .flex_shrink_0()
                    .h(px(36.))
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text::updates()),
                    )
                    .child(if u.busy() {
                        p.caption(if let Some(Write::Manager { progress, .. }) = &u.writing {
                            if progress.stage() == java_manager_packages::InstallStage::Verify {
                                text::stage_verify()
                            } else {
                                text::manager_downloading()
                            }
                        } else if u.writing.is_some() {
                            text::replacing()
                        } else if u.checking() {
                            text::checking_versions()
                        } else {
                            text::reading_installs()
                        })
                    } else {
                        row().child(self.update_button(Button::Check, cx))
                    }),
            )
            .child(self.manager_release(narrow, cx));
        if let Some(result) = &u.result {
            body = body.child(self.update_status(result));
        }
        body = body
            .child(self.installed_summary())
            .children(self.catalog_context(cx));
        let mut list = column()
            .id("update-list")
            .pr(px(10.))
            .gap(px(if narrow { 4. } else { 6. }))
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&u.scroll)
            .children(
                u.packages
                    .iter()
                    .enumerate()
                    .map(|entry| self.update_row(entry, narrow, cx)),
            )
            .children(
                u.errors
                    .iter()
                    .map(|error| div().text_color(rgb(p.warn)).child(error.clone())),
            );
        if u.packages.is_empty() && !u.reading && !self.catalog.has_plan() {
            list = list.child(self.empty_packages(cx));
        }
        body.child(
            column()
                .flex_1()
                .relative()
                .child(list)
                .vertical_scrollbar(&u.scroll),
        )
        .when_some(u.selected(), |b, selected| {
            b.child(self.update_selection(selected, cx))
        })
    }
}
