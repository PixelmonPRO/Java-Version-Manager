use super::{Action, Choice, Manager, Status};
use crate::ui::{
    settings::{Change, SUPPLIERS, VERSIONS},
    style::{column, row},
    vendor::Vendor,
};
use gpui_kit::{
    Animation, AnimationExt as _, Context, Div, FontWeight, InteractiveElement, ParentElement,
    StatefulInteractiveElement, Styled, component::scroll::ScrollableElement as _, div,
    prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;

impl Manager {
    fn choices(
        &self,
        defaults: bool,
        options: impl IntoIterator<Item = (String, bool, Choice, Option<Vendor>)>,
        cx: &Context<'_, Self>,
    ) -> Div {
        let p = self.colors;
        let busy = !defaults && matches!(self.catalog.status, Status::Busy(_));
        row()
            .gap(px(6.))
            .flex_wrap()
            .flex_shrink_0()
            .children(options.into_iter().map(|(label, active, choice, mark)| {
                let (background, foreground) = match (active, busy) {
                    (true, true) => (p.selected, p.accent),
                    (true, false) => (p.accent, p.bg),
                    (false, true) => (p.panel, p.muted),
                    (false, false) => (p.panel, p.fg),
                };
                row()
                    .id(gpui_kit::SharedString::from(label.clone()))
                    .h(px(32.))
                    .px(px(10.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(if active { p.accent } else { p.line }))
                    .bg(rgb(background))
                    .text_color(rgb(foreground))
                    .gap(px(4.))
                    .child(
                        p.icon("check")
                            .text_color(rgb(foreground))
                            .when(!active, |i| i.opacity(0.)),
                    )
                    .when_some(mark, |b, vendor| b.child(vendor.badge(p, 22.)))
                    .child(label)
                    .when(!busy, |b| {
                        b.cursor_pointer()
                            .hover(move |b| {
                                if active {
                                    b.opacity(0.9)
                                } else {
                                    b.bg(rgb(p.hover))
                                }
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if defaults {
                                    this.act(Action::Settings(Change::Catalog(choice)), window, cx);
                                    return;
                                }
                                this.catalog.choose(choice);
                                cx.notify();
                            }))
                    })
            }))
    }

    pub(in crate::ui) fn catalog_options(&self, defaults: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let c = if defaults {
            self.settings.catalog()
        } else {
            self.catalog.choice
        };

        let vendors = self.choices(
            defaults,
            SUPPLIERS.map(|(title, vendor)| {
                (
                    title.into(),
                    c.vendor == vendor,
                    Choice { vendor, ..c },
                    Some(Vendor::named(vendor)),
                )
            }),
            cx,
        );
        let versions = self.choices(
            defaults,
            versions_for(c.version).into_iter().map(|version| {
                (
                    version.to_string(),
                    c.version == version,
                    Choice { version, ..c },
                    None,
                )
            }),
            cx,
        );
        let options = self.choices(
            defaults,
            [
                (
                    "JDK".into(),
                    c.kind == "jdk",
                    Choice { kind: "jdk", ..c },
                    None,
                ),
                (
                    "JRE".into(),
                    c.kind == "jre",
                    Choice { kind: "jre", ..c },
                    None,
                ),
                ("JavaFX".into(), c.fx, Choice { fx: !c.fx, ..c }, None),
            ],
            cx,
        );
        column()
            .flex_shrink_0()
            .gap(px(7.))
            .child(p.caption(text::supplier()))
            .child(vendors)
            .child(p.caption(text::java_version()))
            .child(versions)
            .child(p.caption(text::components()))
            .child(options)
    }

    fn install_result(&self, path: &std::path::Path, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let result = column()
            .flex_shrink_0()
            .gap(px(6.))
            .p(px(12.))
            .rounded(px(7.))
            .bg(rgb(p.selected))
            .child(
                row()
                    .gap(px(8.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.accent))
                    .child(
                        p.icon("circle-check")
                            .text_color(rgb(p.accent))
                            .with_animation(
                                "installed-confirmation",
                                Animation::new(std::time::Duration::from_millis(300)),
                                |icon, t| {
                                    icon.opacity(0.65f32.mul_add(t, 0.35))
                                        .size(px(4.0f32.mul_add(t, 15.)))
                                },
                            ),
                    )
                    .child(text::installed()),
            )
            .child(path.display().to_string());
        if self.installed_home().is_some() {
            result.child(row().child(self.button(|| Action::ShowInstalled, cx)))
        } else if self.scan.is_some() {
            result.child(p.caption(text::refreshing()))
        } else {
            result.child(p.caption(text::installed_missing()))
        }
    }

    pub(in crate::ui) fn catalog_page(&self, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let mut body = column()
            .flex_1()
            .p(px(16.))
            .gap(px(7.))
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text::catalog_title()),
            )
            .when_some(self.catalog.transfer(), |body, transfer| {
                body.child(self.transfer_card(transfer))
            })
            .child(self.catalog_options(false, cx))
            .child(div().h(px(1.)).flex_shrink_0().my(px(4.)).bg(rgb(p.line)));
        body = match &self.catalog.status {
            Status::Busy(None) => body.child(
                row().child(
                    self.button(|| Action::CancelPreview, cx)
                        .aria_keyshortcuts("Escape"),
                ),
            ),
            Status::Busy(Some(_)) => body,
            Status::Preview(plan) => {
                let preview = column()
                    .flex_shrink_0()
                    .gap(px(4.))
                    .p(px(12.))
                    .bg(rgb(p.panel))
                    .rounded(px(7.))
                    .child(p.caption(text::install_dir()))
                    .child(plan.destination().display().to_string())
                    .child(p.caption(text::archive_url()))
                    .child(plan.url().to_owned())
                    .child(p.caption("SHA-256"))
                    .child(plan.checksum().to_owned());
                body.child(preview).child(
                    row()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(
                            self.button(|| Action::Install, cx)
                                .aria_keyshortcuts("Ctrl+Enter"),
                        )
                        .child(
                            self.button(|| Action::CancelPreview, cx)
                                .aria_keyshortcuts("Escape"),
                        ),
                )
            }
            Status::Installed { path, .. } => body
                .child(self.install_result(path, cx))
                .child(p.caption(text::choose_new_build())),
            status => {
                let message = match status {
                    Status::Error(e) => div().text_color(rgb(p.warn)).child(text::error(e)),
                    _ => p.caption(text::before_install()),
                };
                body.child(
                    row().child(
                        self.button(|| Action::Preview, cx)
                            .aria_keyshortcuts(Action::Preview.shortcut())
                            .child(Action::Preview.shortcut()),
                    ),
                )
                .child(message)
            }
        };
        if !matches!(self.catalog.status, Status::Idle) {
            return column().flex_1().child(body.overflow_y_scrollbar());
        }
        let body = body.child(
            row()
                .flex_shrink_0()
                .mt(px(3.))
                .pt(px(7.))
                .gap(px(8.))
                .border_t_1()
                .border_color(rgb(p.line))
                .child(p.icon("keyboard").text_color(rgb(p.muted)))
                .child(p.caption(text::catalog_keys())),
        );
        column().flex_1().child(body.overflow_y_scrollbar())
    }
}

fn versions_for(current: u16) -> Vec<u16> {
    let mut versions = VERSIONS.to_vec();
    if !versions.contains(&current) {
        versions.push(current);
        versions.sort_unstable();
    }
    versions
}

fn cycle<T: PartialEq + Copy>(values: &[T], current: T, forward: bool) -> T {
    let mut items = values
        .iter()
        .cycle()
        .take(values.len().saturating_mul(2))
        .skip_while(|v| **v != current);
    items
        .nth(if forward {
            1
        } else {
            values.len().saturating_sub(1)
        })
        .copied()
        .unwrap_or(current)
}

impl Choice {
    pub(in crate::ui) fn changed(mut self, key: &str) -> Option<Self> {
        let c = &mut self;
        match key {
            "left" | "right" => {
                c.vendor = cycle(&SUPPLIERS.map(|(_, v)| v), c.vendor, key == "right");
            }
            "up" | "down" => c.version = cycle(&versions_for(c.version), c.version, key == "down"),
            "j" | "о" => c.kind = if c.kind == "jdk" { "jre" } else { "jdk" },
            "x" | "ч" => c.fx = !c.fx,
            _ => return None,
        }
        Some(self)
    }
}

#[test]
fn non_default_catalog_major_is_visible_and_keyboard_selectable() {
    let choice = Choice {
        version: 23,
        ..Choice::default()
    };
    assert!(versions_for(choice.version).contains(&23));
    assert_eq!(choice.changed("up").map(|c| c.version), Some(21));
    assert_eq!(choice.changed("down").map(|c| c.version), Some(25));
    assert_eq!(versions_for(21), VERSIONS);
}
