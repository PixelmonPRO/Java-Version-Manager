use super::{
    Action, Manager, Page,
    style::{column, row},
};
use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;

use gpui_kit::{Image, ImageFormat, component::tooltip::Tooltip, img};
use std::sync::{Arc, LazyLock};

pub(super) static BRAND: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../assets/java-manager.png").to_vec(),
    ))
});
fn path_warning(
    saved: Option<&std::path::Path>,
    active: Option<&std::path::Path>,
    narrow: bool,
) -> Option<&'static str> {
    match (saved, active) {
        (Some(saved), Some(active)) if saved == active => None,
        (Some(_), Some(_)) if !narrow => Some(text::path_differs()),
        _ => Some(text::process_review()),
    }
}

fn destinations() -> [(Page, &'static str, &'static str, &'static str, f32); 6] {
    [
        (
            Page::Inventory,
            text::installations(),
            "layers",
            "Ctrl+1",
            72.,
        ),
        (
            Page::Diagnostics,
            text::diagnostics(),
            "activity",
            "Ctrl+2",
            84.,
        ),
        (
            Page::Project,
            text::project(),
            "folder-git-2",
            "Ctrl+3",
            56.,
        ),
        (
            Page::Catalog,
            text::catalog(),
            "package-plus",
            "Ctrl+4",
            63.,
        ),
        (
            Page::Updates,
            text::updates(),
            "circle-arrow-up",
            "Ctrl+5",
            81.,
        ),
        (Page::Settings, text::settings(), "settings", "Ctrl+6", 75.),
    ]
}

impl Manager {
    pub(super) fn result_back_label(&self) -> String {
        let page = match self.page {
            Page::Inventory => return text::back().into(),
            Page::Environment => text::user_environment(),
            Page::Storage => text::storage(),
            Page::Properties => text::properties(),
            Page::About => text::about(),
            page => destinations()
                .into_iter()
                .find(|entry| entry.0 == page)
                .map_or_else(text::installations, |entry| entry.1),
        };
        format!("{}  ·  {page}", text::back())
    }

    fn about_logo(&self, compact: bool, cx: &Context<'_, Self>) -> gpui_kit::Stateful<Div> {
        let p = self.colors;
        row()
            .id("about-logo")
            .cursor_pointer()
            .rounded(px(5.))
            .hover(move |b| b.bg(rgb(p.hover)))
            .tooltip(|w, cx| Tooltip::new(text::about_key()).build(w, cx))
            .on_click(cx.listener(|this, _, window, cx| {
                this.act(Action::Tab(Page::About), window, cx);
            }))
            .child(
                img(Arc::clone(&BRAND))
                    .size(px(if compact { 28. } else { 36. }))
                    .rounded(px(if compact { 7. } else { 9. }))
                    .mr(px(if compact { 2. } else { 6. }))
                    .flex_shrink_0(),
            )
    }

    fn header(&self, width: gpui_kit::Pixels, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let compact = width < px(1000.);
        let compact_actions = width < px(1040.);
        let mut bar = row()
            .h(px(52.))
            .flex_shrink_0()
            .px(px(if compact { 4. } else { 10. }))
            .gap(px(if compact { 1. } else { 3. }))
            .bg(rgb(p.panel))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(self.about_logo(compact, cx));
        let destinations = destinations();
        let section = if self.page == Page::About {
            self.before_about
        } else {
            self.page
        };
        for (page, label, icon, key, tab_width) in destinations {
            let active = page == section
                || (page == Page::Inventory
                    && matches!(
                        section,
                        Page::Properties | Page::Environment | Page::Storage
                    ));
            let color = if active { p.accent } else { p.muted };
            let count = if page == Page::Updates {
                self.updates_available()
            } else {
                0
            };
            bar = bar.child(
                row()
                    .id(key)
                    .h(px(if compact { 44. } else { 34. }))
                    .flex_shrink_0()
                    .when(compact, |b| {
                        b.flex_col()
                            .justify_center()
                            .w(px(tab_width))
                            .text_size(px(12.))
                    })
                    .when(!compact, |b| b.px(px(9.)).gap(px(7.)))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_color(rgb(color))
                    .when(active, |b| {
                        b.bg(rgb(p.selected))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    })
                    .when(!active, |b| b.hover(move |b| b.bg(rgb(p.hover))))
                    .active(|b| b.opacity(0.75))
                    .child(
                        row()
                            .gap(px(4.))
                            .child(p.icon(icon).text_color(rgb(color)))
                            .when(count > 0, |b| {
                                b.child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(p.accent))
                                        .child(count.to_string()),
                                )
                            }),
                    )
                    .child(div().truncate().child(label))
                    .tooltip(move |w, cx| Tooltip::new(format!("{label}    {key}")).build(w, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.act(Action::Tab(page), window, cx);
                    })),
            );
        }
        bar.child(div().flex_1())
            .when(self.page != Page::Updates, |b| {
                b.child(self.control(|| Action::Refresh, compact_actions, cx))
            })
            .child(self.control(|| Action::Theme, compact_actions, cx))
    }
    fn status(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let count = self.snapshot().map_or(0, |s| {
            s.issues.len().saturating_add(s.inventory.warnings.len())
        });
        let (symbol, label, color) = if self.scan.is_some() {
            ("refresh-cw", text::checking_java().to_owned(), p.muted)
        } else if self.snapshot().is_none() {
            ("triangle-alert", text::read_failed().to_owned(), p.warn)
        } else if let Some(label) = self
            .snapshot()
            .filter(|s| s.env.user_home.is_some())
            .and_then(|s| path_warning(s.saved.as_deref(), s.active.as_deref(), narrow))
        {
            ("triangle-alert", label.to_owned(), p.warn)
        } else if count == 0 && self.page == Page::Environment && self.environment.system_conflict()
        {
            ("activity", text::process_diagnostics().to_owned(), p.muted)
        } else if count == 0 {
            let label = if narrow {
                text::process_ok()
            } else {
                text::path_ok()
            };
            ("circle-check", label.to_owned(), p.accent)
        } else {
            ("triangle-alert", text::warning_count(count), p.warn)
        };
        let message = self.notice.clone().unwrap_or_else(|| match self.page {
            Page::Inventory => text::visible_count(
                self.visible(cx).len(),
                self.snapshot()
                    .map_or(0, |s| s.inventory.installations.len()),
            ),
            Page::About => text::back_escape().into(),
            Page::Properties => text::list_escape().into(),
            Page::Environment => text::user_environment().into(),
            Page::Storage if self.storage.shows_inline_result() => text::copy_report().into(),
            Page::Storage => text::storage().into(),
            Page::Project => text::local_choice().into(),
            Page::Catalog => "Windows x64".into(),
            Page::Diagnostics => text::windows_env().into(),
            Page::Updates if self.updates.previewing() => text::escape_cancel().into(),
            Page::Updates if self.updates.busy() => String::new(),
            Page::Updates => text::check_updates_key().into(),
            Page::Settings => text::tab_keys().into(),
        });
        let full_message = message.clone();
        row()
            .min_h(px(36.))
            .flex_wrap()
            .flex_shrink_0()
            .px(px(16.))
            .py(px(4.))
            .gap_x(px(12.))
            .line_height(px(18.))
            .bg(rgb(p.panel))
            .border_t_1()
            .border_color(rgb(p.line))
            .text_size(px(13.))
            .child(
                row()
                    .id("status")
                    .min_h(px(22.))
                    .flex_shrink_0()
                    .hover(move |b| b.bg(rgb(p.hover)))
                    .tooltip(|w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(text::open_diagnostics())
                            .build(w, cx)
                    })
                    .cursor_pointer()
                    .gap(px(7.))
                    .text_color(rgb(color))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.act(Action::Tab(Page::Diagnostics), window, cx);
                    }))
                    .child(p.icon(symbol).text_color(rgb(color)))
                    .child(label)
                    .child(p.icon("chevron-right").text_color(rgb(color)).size(px(14.))),
            )
            .child(
                div()
                    .flex_grow_1()
                    .max_w_full()
                    .line_clamp(2)
                    .text_right()
                    .id("status-message")
                    .tooltip(move |w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(full_message.clone())
                            .build(w, cx)
                    })
                    .text_color(rgb(p.muted))
                    .child(message),
            )
    }
}

impl Render for Manager {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let p = self.colors;
        if self.updates.restarting() {
            return column()
                .id("manager")
                .size_full()
                .items_center()
                .justify_center()
                .bg(rgb(p.bg))
                .text_color(rgb(p.fg))
                .gap(px(14.))
                .child(img(Arc::clone(&BRAND)).size(px(56.)).rounded(px(14.)))
                .child("Java Version Manager")
                .child(
                    row()
                        .gap(px(8.))
                        .text_color(rgb(p.accent))
                        .child(
                            gpui_kit::component::spinner::Spinner::new()
                                .color(rgb(p.accent).into()),
                        )
                        .child(text::replacing()),
                );
        }
        let narrow = window.viewport_size().width < px(880.);
        let report = match (self.page, &self.data) {
            (Page::Inventory, Some(Ok(_))) => None,
            _ => self.result_panel(cx),
        };
        let visible_page = report.is_none().then_some(self.page);
        let content = if let Some(panel) = report {
            column()
                .flex_1()
                .p(px(12.))
                .gap(px(8.))
                .child(
                    row()
                        .flex_shrink_0()
                        .gap(px(7.))
                        .child(p.icon("layers").text_color(rgb(p.accent)))
                        .child(if self.catalog.transfer().is_some() {
                            text::previous_operation()
                        } else {
                            text::storage_result()
                        }),
                )
                .child(panel.flex_1())
        } else {
            match self.page {
                Page::Environment => self.environment_page(narrow, cx),
                Page::Storage => self.storage_page(narrow, cx),
                Page::About => self.about_page(narrow, cx),
                Page::Properties => self.properties_page(cx),
                Page::Settings => self.settings_page(narrow, cx),
                Page::Updates => self.updates_page(narrow, cx),
                Page::Project => self.project(cx),
                Page::Catalog => self.catalog_page(cx),
                Page::Inventory | Page::Diagnostics => match &self.data {
                    Some(Ok(_)) if self.page == Page::Inventory => self.inventory(window, cx),
                    None => column()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .child(text::scanning()),
                    Some(Err(e)) => column()
                        .p(px(24.))
                        .flex_1()
                        .gap(px(10.))
                        .child(text::read_environment())
                        .child(e.to_string())
                        .child(text::retry_five()),
                    Some(Ok(snapshot)) => self.diagnostics(snapshot, narrow, cx),
                },
            }
        };
        column()
            .id("manager")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key))
            .size_full()
            .bg(rgb(p.bg))
            .text_color(rgb(p.fg))
            .font_family("Segoe UI")
            .text_size(px(14.))
            .child(self.header(window.viewport_size().width, cx))
            .child(self.activity_bar(visible_page, cx))
            .children(self.storage_banner(cx))
            .child(content)
            .child(self.status(narrow, cx))
            .when_some(self.menu.as_ref(), |root, menu| {
                root.child(self.popup(menu, cx))
            })
    }
}

#[test]
fn path_warning_requires_two_known_installations_to_report_a_difference() {
    use std::path::Path;

    let saved = Some(Path::new("jdk-21"));
    let other = Some(Path::new("jdk-8"));
    for narrow in [false, true] {
        assert_eq!(path_warning(saved, saved, narrow), None);
        for (user, process) in [(None, None), (saved, None), (None, other)] {
            assert_eq!(
                path_warning(user, process, narrow),
                Some(text::process_review())
            );
        }
    }
    assert_eq!(
        path_warning(saved, other, false),
        Some(text::path_differs())
    );
    assert_eq!(
        path_warning(saved, other, true),
        Some(text::process_review())
    );
}
