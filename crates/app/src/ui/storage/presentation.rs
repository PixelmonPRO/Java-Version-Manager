use super::Notification;
use crate::ui::style::{Palette, column, row};
use gpui_kit::{
    Div, FontWeight, InteractiveElement, ParentElement, StatefulInteractiveElement, Styled, div,
    prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;

fn split_folder(path: &str) -> (&str, &str) {
    let separators = ['/', '\\'];
    let name = path.trim_end_matches(separators);
    let start = name.rfind(separators).map_or(0, |i| i.saturating_add(1));
    path.split_at(start)
}

pub(super) fn path_parts(path: &str) -> impl Iterator<Item = (&str, bool)> {
    let (prefix, leaf) = split_folder(path);
    prefix
        .split_inclusive(['/', '\\'])
        .map(|part| (part, false))
        .chain(std::iter::once((leaf, true)))
}

pub(in crate::ui) fn folder(p: Palette, path: &str) -> Div {
    row()
        .items_start()
        .flex_wrap()
        .min_w_0()
        .flex_shrink_0()
        .text_color(rgb(p.muted))
        .children(path_parts(path).map(|(part, leaf)| {
            div()
                .max_w_full()
                .min_w_0()
                .when(leaf, |d| {
                    d.text_color(rgb(p.fg)).font_weight(FontWeight::SEMIBOLD)
                })
                .child(part.to_owned())
        }))
}

pub(super) fn labeled_folder(p: Palette, label: &'static str, path: &str) -> Div {
    column()
        .flex_shrink_0()
        .gap(px(2.))
        .child(p.caption(label))
        .child(folder(p, path))
}

fn compact_folder(p: Palette, label: &str, path: &str) -> Div {
    let (prefix, leaf) = split_folder(path);
    let full = format!("{label}{path}");
    row()
        .flex_shrink_0()
        .gap(px(4.))
        .child(p.caption(label.trim_end().to_owned()).flex_shrink_0())
        .child(
            row()
                .id(format!("result-path-{label}"))
                .aria_label(full.clone())
                .min_w_0()
                .child(p.caption(prefix.to_owned()).min_w_0().truncate())
                .child(
                    div()
                        .flex_shrink_0()
                        .max_w(px(340.))
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(leaf.to_owned()),
                )
                .tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(full.clone()).build(window, cx)
                }),
        )
}

impl Notification {
    pub(super) fn result_body(&self, p: Palette, tight: bool) -> Div {
        let body = column()
            .flex_shrink_0()
            .gap(px(if tight { 3. } else { 8. }))
            .when_some(self.reason.as_ref(), |body, reason| {
                body.child(div().text_color(rgb(p.warn)).child(reason.clone()))
            });
        if tight
            && let Some(destination) = &self.destination
            && let Some((from, to)) = text::transfer_paths("", "").split_once('\n')
        {
            return body
                .child(compact_folder(p, from, &self.source))
                .child(compact_folder(p, to, destination));
        }
        body.child(labeled_folder(p, text::source_folder(), &self.source))
            .when_some(self.destination.as_deref(), |body, destination| {
                body.child(labeled_folder(p, text::target_folder(), destination))
            })
    }

    pub(super) fn inline_result(&self, p: Palette) -> Div {
        let (icon, color) = if self.failed {
            ("triangle-alert", p.warn)
        } else {
            ("circle-check", p.accent)
        };
        column()
            .flex_shrink_0()
            .p(px(16.))
            .gap(px(12.))
            .rounded(px(5.))
            .bg(rgb(p.panel))
            .child(
                row()
                    .gap(px(8.))
                    .child(p.icon(icon).text_color(rgb(color)))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(17.))
                            .child(format!("{}  ·  {}", self.title, self.name)),
                    ),
            )
            .child(self.result_body(p, false))
    }
}
