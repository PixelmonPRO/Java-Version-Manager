use super::{
    Action, Installation, Manager,
    inventory::{kind_name, value, vendor},
    style::{column, row},
    vendor::Vendor,
};
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled,
    component::{scroll::ScrollableElement as _, tooltip::Tooltip},
    div,
    prelude::FluentBuilder as _,
    px, rgb,
};
use java_manager_core::i18n::text;
impl Manager {
    fn selected_link(&self, cx: &Context<'_, Self>) -> Stateful<Div> {
        let p = self.colors;
        row()
            .id("show-selection")
            .role(gpui_kit::Role::Button)
            .aria_label(text::reveal())
            .flex_shrink_0()
            .gap(px(5.))
            .h(px(24.))
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(rgb(p.accent))
            .rounded(px(4.))
            .hover(move |b| b.bg(rgb(p.hover)))
            .child(p.icon("locate-fixed").text_color(rgb(p.accent)))
            .child(text::show())
            .tooltip(|w, cx| Tooltip::new(text::reveal()).build(w, cx))
            .on_click(cx.listener(|this, _, window, cx| {
                this.reveal.reset();
                this.focus.focus(window, cx);
                cx.notify();
            }))
    }

    fn origin_label(&self, item: &Installation) -> &'static str {
        if self.managed(&item.home) {
            text::managed()
        } else {
            text::external()
        }
    }

    pub(super) fn compact(
        &self,
        item: &Installation,
        window: &gpui_kit::Window,
        cx: &Context<'_, Self>,
    ) -> Div {
        let p = self.colors;
        let path = item.home.display().to_string();
        let command = |action| self.control(action, true, cx).gap(px(5.));
        column()
            .flex_shrink_0()
            .gap(px(2.))
            .px(px(9.))
            .py(px(6.))
            .line_height(px(20.))
            .bg(rgb(p.panel))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(7.))
            .child(
                row()
                    .gap(px(8.))
                    .child(Vendor::installed(item).badge(p, 21.))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!(
                                "{} {}",
                                kind_name(&item.kind),
                                value(item.version.as_deref())
                            )),
                    )
                    .child(
                        p.caption(format!(
                            "{}  ·  {}",
                            vendor(item),
                            value(item.arch.as_deref())
                        ))
                        .flex_1()
                        .truncate(),
                    )
                    .child(p.caption(self.origin_label(item)).flex_shrink_0())
                    .child(self.selected_link(cx)),
            )
            .child(
                div()
                    .id("selection-path")
                    .truncate()
                    .child(super::inventory::compact_path(window, &item.home))
                    .tooltip(move |w, cx| Tooltip::new(path.clone()).build(w, cx)),
            )
            .child(
                row()
                    .gap(px(5.))
                    .text_size(px(13.))
                    .child(command(|| Action::Terminal))
                    .child(command(|| Action::Primary).bg(rgb(p.selected)))
                    .child(
                        if window.viewport_size().width >= px(556.) {
                            self.button(|| Action::PathOnly, cx).px(px(4.))
                        } else {
                            command(|| Action::PathOnly)
                        }
                        .bg(rgb(p.selected)),
                    )
                    .child(
                        self.button(Action::management(self.managed(&item.home)), cx)
                            .px(px(5.))
                            .gap(px(5.)),
                    )
                    .child(command(|| Action::More).w(px(34.)).justify_center()),
            )
            .child(p.caption(text::terminal_scope()))
    }

    fn detail_heading(&self, item: &Installation, short: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let fallback = text::unversioned();
        let version = item.version.as_deref().unwrap_or(fallback);
        let heading = format!("{} {version}", kind_name(&item.kind));
        let mark = Vendor::installed(item);
        if short {
            row()
                .gap(px(10.))
                .flex_shrink_0()
                .child(mark.badge(p, 24.))
                .child(self.selected_link(cx))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(17.))
                        .truncate()
                        .child(heading),
                )
        } else {
            row()
                .gap(px(12.))
                .flex_shrink_0()
                .child(mark.badge(p, 44.))
                .child(
                    column().child(self.selected_link(cx)).child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(21.))
                            .child(heading),
                    ),
                )
        }
    }

    fn inspector_home(&self, item: &Installation, short: bool, window: &gpui_kit::Window) -> Div {
        let p = self.colors;
        let path = item.home.display().to_string();
        column()
            .flex_shrink_0()
            .gap(px(6.))
            .child(p.caption(text::install_location(self.origin_label(item))))
            .child(
                div()
                    .id("inspector-home")
                    .when(short, |d| {
                        d.truncate()
                            .child(super::inventory::inspector_path(window, &item.home))
                    })
                    .when(!short, |d| d.child(super::storage::folder(p, &path)))
                    .tooltip(move |w, cx| Tooltip::new(path.clone()).build(w, cx)),
            )
    }

    fn detail_actions(&self, managed: bool, short: bool, cx: &Context<'_, Self>) -> Div {
        let command = |action| {
            self.button(action, cx)
                .h(px(if short { 26. } else { 32. }))
                .px(px(4.))
                .gap(px(5.))
        };
        let secondary = |left, right| {
            row()
                .gap(px(4.))
                .text_size(px(13.))
                .child(command(left).flex_1())
                .child(command(right).flex_1())
        };
        column()
            .flex_shrink_0()
            .text_color(rgb(self.colors.accent))
            .child(
                row()
                    .gap(px(5.))
                    .text_size(px(13.))
                    .child(
                        command(|| Action::Primary)
                            .flex_1()
                            .justify_center()
                            .bg(rgb(self.colors.selected)),
                    )
                    .child(
                        command(|| Action::PathOnly)
                            .justify_center()
                            .bg(rgb(self.colors.selected)),
                    )
                    .child(self.control(|| Action::More, true, cx)),
            )
            .child(secondary(|| Action::Copy, || Action::Folder))
            .child(secondary(
                || Action::Properties,
                Action::management(managed),
            ))
    }

    pub(super) fn details(
        &self,
        item: &Installation,
        short: bool,
        window: &gpui_kit::Window,
        cx: &Context<'_, Self>,
    ) -> Div {
        let p = self.colors;
        let pair = |key: &'static str, text: String| {
            row()
                .gap(px(6.))
                .min_h(px(if short { 23. } else { 26. }))
                .justify_between()
                .child(p.caption(key).flex_shrink_0())
                .child(div().truncate().child(text))
        };
        let fx = match item.has_fx {
            Some(true) => text::yes(),
            Some(false) => text::no(),
            None => text::unknown(),
        };
        let mut architecture = value(item.arch.as_deref());
        if short && item.has_fx == Some(true) {
            architecture.push_str("  ·  JavaFX");
        }
        column()
            .p(px(if short { 12. } else { 16. }))
            .gap(px(if short { 6. } else { 12. }))
            .bg(rgb(p.panel))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(7.))
            .child(
                column()
                    .id("details")
                    .pr(px(16.))
                    .flex_1()
                    .gap(px(if short { 6. } else { 10. }))
                    .child(self.detail_heading(item, short, cx))
                    .child(self.inspector_home(item, short, window))
                    .child(
                        column()
                            .flex_shrink_0()
                            .py(px(if short { 4. } else { 8. }))
                            .border_y_1()
                            .border_color(rgb(p.line))
                            .when_some(self.profile(&item.home).filter(|_| !short), |b, profile| {
                                b.children(
                                    [
                                        text::name(),
                                        text::alias(),
                                        text::group(),
                                        text::tags(),
                                        text::note(),
                                    ]
                                    .into_iter()
                                    .zip(profile.fields())
                                    .filter(|(_, text)| !text.is_empty())
                                    .map(|(label, text)| pair(label, text.to_owned())),
                                )
                            })
                            .child(pair(text::vendor(), vendor(item)))
                            .when(!short, |b| {
                                b.child(pair(text::supplier(), value(item.provider.as_deref())))
                            })
                            .child(pair(text::architecture(), architecture))
                            .when(!short, |b| b.child(pair("JavaFX", fx.into()))),
                    )
                    .overflow_y_scrollbar(),
            )
            .child(self.detail_actions(self.managed(&item.home), short, cx))
            .child(self.button(|| Action::Terminal, cx).justify_center())
            .child(p.caption(text::terminal_scope()).flex_shrink_0())
    }
}
