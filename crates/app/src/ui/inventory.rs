use super::{
    Action, Collection, Installation, Kind, Manager,
    style::{column, row},
};
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, component::input::Input,
    component::scroll::ScrollableElement as _, div, prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;

#[derive(Clone, Copy, PartialEq)]
struct ListPosition {
    viewport: gpui_kit::Size<gpui_kit::Pixels>,
    dense: bool,
    report_open: bool,
    index: usize,
    count: usize,
}

#[derive(Default)]
pub(super) struct Reveal(std::cell::Cell<Option<ListPosition>>);

impl Reveal {
    pub(super) fn reset(&self) {
        self.0.set(None);
    }

    fn target(&self, position: ListPosition) -> Option<usize> {
        // A redraw caused by scrolling must leave the user's offset alone.
        (self.0.replace(Some(position)) != Some(position)).then_some(position.index)
    }
}

pub(super) const fn kind_name(kind: &Kind) -> &'static str {
    match kind {
        Kind::Jdk => "JDK",
        Kind::Jre => "JRE",
    }
}
pub(super) fn value(field: Option<&str>) -> String {
    field.unwrap_or("—").to_owned()
}
pub(super) fn vendor(item: &Installation) -> String {
    match &item.vendor {
        Some(vendor) if !vendor.trim().is_empty() => vendor.clone(),
        _ => text::unknown_vendor().to_owned(),
    }
}
mod labels;
use super::vendor::Vendor;
use labels::{BADGE_SLOT, RowLayout};
pub(super) use labels::{compact_path, inspector_path};

fn cell(width: f32, label: impl Into<SharedString>) -> Div {
    div()
        .w(px(width))
        .flex_shrink_0()
        .truncate()
        .child(label.into())
}

impl Manager {
    fn regex_toggle(&self, narrow: bool, cx: &Context<'_, Self>) -> Stateful<Div> {
        let p = self.colors;
        let regex = self.query.regex();
        row()
            .id("toggle-regex")
            .accessibility_id("toggle-regex")
            .role(gpui_kit::Role::Button)
            .aria_label(text::regex())
            .aria_keyshortcuts("Alt+R")
            .aria_toggled(if regex {
                gpui_kit::Toggled::True
            } else {
                gpui_kit::Toggled::False
            })
            .h(px(32.))
            .w(px(if narrow { 32. } else { 64. }))
            .flex_shrink_0()
            .justify_center()
            .cursor_pointer()
            .rounded(px(5.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(if narrow { 17. } else { 13. }))
            .text_color(rgb(p.muted))
            .when(regex, |b| b.bg(rgb(p.selected)).text_color(rgb(p.accent)))
            .when(!regex, |b| b.hover(move |b| b.bg(rgb(p.hover))))
            .tooltip(|w, cx| {
                gpui_kit::component::tooltip::Tooltip::new(text::regex_key()).build(w, cx)
            })
            .on_click(cx.listener(|this, _, window, cx| {
                this.act(Action::ToggleRegex, window, cx);
            }))
            .child(if narrow { ".*" } else { "Regex" })
    }

    fn toolbar(&self, narrow: bool, tight: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let filters = [None, Some(Kind::Jdk), Some(Kind::Jre)]
            .into_iter()
            .map(|kind| {
                let selected = self.filter == kind;
                let label = kind.as_ref().map_or_else(text::all, kind_name);
                row()
                    .id(label)
                    .tooltip(move |w, cx| {
                        let key = match label {
                            "JDK" => "Ctrl+J",
                            "JRE" => "Ctrl+R",
                            _ => "Ctrl+0",
                        };
                        gpui_kit::component::tooltip::Tooltip::new(format!("{label}    {key}"))
                            .build(w, cx)
                    })
                    .px(px(12.))
                    .h(px(30.))
                    .rounded(px(4.))
                    .cursor_pointer()
                    .when(selected, |b| {
                        b.bg(rgb(p.selected))
                            .text_color(rgb(p.accent))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .hover(move |b| b.bg(rgb(p.hover)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let filter = kind.as_ref().map(|kind| match kind {
                            Kind::Jdk => Kind::Jdk,
                            Kind::Jre => Kind::Jre,
                        });
                        this.act(Action::Filter(filter), window, cx);
                    }))
            });
        row()
            .gap(px(6.))
            .flex_shrink_0()
            .pb(px(if tight { 4. } else { 10. }))
            .child(
                div().id("java-search").min_w_0().flex_1().child(
                    Input::new(&self.search)
                        .prefix(p.icon("search"))
                        .cleanable(true)
                        .when(self.search.read(cx).value().is_empty(), |field| {
                            field.suffix(p.caption("Ctrl+F").text_size(px(12.)))
                        }),
                ),
            )
            .child(self.regex_toggle(narrow, cx))
            .child(
                row()
                    .p(px(2.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .rounded(px(6.))
                    .bg(rgb(p.panel))
                    .children(filters)
                    .child(
                        self.control(|| Action::Collection(Collection::Favorites), true, cx)
                            .when(self.collection == Collection::Favorites, |b| {
                                b.bg(rgb(p.selected))
                            }),
                    )
                    .child(
                        self.control(|| Action::Collection(Collection::Hidden), true, cx)
                            .when(self.collection == Collection::Hidden, |b| {
                                b.bg(rgb(p.selected))
                            }),
                    ),
            )
            .when(
                self.filter.is_some() || self.collection != Collection::Main,
                |bar| bar.child(self.control(|| Action::Reset, true, cx)),
            )
    }

    fn process_status(&self, active: bool, home_set: bool) -> Div {
        let p = self.colors;
        row()
            .w(px(115.))
            .flex_shrink_0()
            .justify_end()
            .gap(px(6.))
            .text_size(px(12.))
            .when(active, |b| {
                b.child(
                    div()
                        .text_color(rgb(p.accent))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("PATH"),
                )
            })
            .when(home_set, |b| {
                b.child(
                    div()
                        .text_color(rgb(p.home))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("JAVA_HOME"),
                )
            })
    }

    fn inventory_summary(&self, s: &super::Snapshot, tight: bool) -> Div {
        let p = self.colors;
        let name = |home: Option<&std::path::Path>| {
            home.and_then(|h| s.inventory.installations.iter().find(|i| i.home == h))
                .and_then(|i| i.version.as_deref())
                .unwrap_or("—")
        };
        let saved = if s.env.user_home.is_none() {
            text::none_set()
        } else if s.saved.is_none() {
            text::unavailable()
        } else {
            name(s.saved.as_deref())
        };
        let color = if s.env.user_home.is_some() && (s.saved.is_none() || s.saved != s.active) {
            p.warn
        } else {
            p.home
        };
        row()
            .flex_shrink_0()
            .pb(px(if tight { 4. } else { 8. }))
            .gap(px(12.))
            .text_size(px(13.))
            .child(
                div()
                    .truncate()
                    .text_color(rgb(p.accent))
                    .child(text::path_version(name(s.active.as_deref()))),
            )
            .child(
                div()
                    .truncate()
                    .text_color(rgb(color))
                    .child(text::user_version(saved)),
            )
            .when(self.collection != Collection::Main, |b| {
                b.child(div().text_color(rgb(p.accent)).child(
                    if self.collection == Collection::Hidden {
                        text::hidden()
                    } else {
                        text::favorites()
                    },
                ))
            })
    }

    fn list_item(
        &self,
        item: &Installation,
        selected: bool,
        layout: &RowLayout<'_>,
        cx: &Context<'_, Self>,
    ) -> Stateful<Div> {
        let p = self.colors;
        let home = item.home.clone();
        let path = home.display().to_string();
        let active = self
            .snapshot()
            .is_some_and(|s| s.active.as_ref() == Some(&home));
        let home_set = self
            .snapshot()
            .is_some_and(|s| s.home.as_ref() == Some(&home));

        let profile = self.profile(&home);
        let label = if self.compact_rows() {
            layout.caption(&home)
        } else {
            profile
                .filter(|p| !p.name.is_empty())
                .map_or_else(|| vendor(item), |p| p.name.clone())
        };
        let context_home = home.clone();
        let dense = self.compact_rows();
        let version = item
            .version
            .clone()
            .unwrap_or_else(|| text::no_version().into());
        row()
            .id(SharedString::from(path.clone()))
            .cursor_pointer()
            .flex_shrink_0()
            .h(px(if dense {
                34.
            } else if layout.narrow {
                38.
            } else {
                48.
            }))
            .pl(px(12.))
            .pr(px(20.))
            .border_b_1()
            .border_color(rgb(p.line))
            .when(selected, |b| b.bg(rgb(p.selected)))
            .when(!selected, |b| b.hover(move |b| b.text_color(rgb(p.accent))))
            .child(
                row()
                    .w(px(122.))
                    .flex_shrink_0()
                    .gap(px(9.))
                    .child(div().size(px(17.)).flex_shrink_0().when(selected, |b| {
                        b.child(p.icon("check").text_color(rgb(p.accent)))
                    }))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(version),
                    ),
            )
            .child(cell(46., kind_name(&item.kind)))
            .child(
                row()
                    .w(px(BADGE_SLOT))
                    .flex_shrink_0()
                    .child(Vendor::installed(item).badge(p, if dense { 22. } else { 24. })),
            )
            .child(
                column()
                    .flex_1()
                    .pr(px(10.))
                    .when(layout.narrow, |b| b.line_height(px(18.)))
                    .child(
                        row()
                            .gap(px(4.))
                            .when(profile.is_some_and(|p| p.favorite), |b| {
                                b.child(p.icon("star").text_color(rgb(p.warn)))
                            })
                            .child(div().truncate().child(label)),
                    )
                    .when(!dense, |b| {
                        b.child(p.caption(layout.caption(&home)).truncate())
                    }),
            )
            .when(layout.arch, |b| {
                b.child(cell(62., value(item.arch.as_deref())))
            })
            .child(self.process_status(active, home_set))
            .on_mouse_down(
                gpui_kit::MouseButton::Right,
                cx.listener(move |this, event: &gpui_kit::MouseDownEvent, window, cx| {
                    this.storage.collapse_result();
                    this.open_row_menu(context_home.clone(), event.position, window, cx);
                }),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.act(Action::Select(home.clone()), window, cx);
            }))
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(path.clone()).build(window, cx)
            })
    }

    fn empty_inventory(&self, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        if let super::search::Query::Invalid { reason, regex } = &self.query {
            return column()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .flex_1()
                .child(
                    p.icon("triangle-alert")
                        .size(px(25.))
                        .text_color(rgb(p.warn)),
                )
                .child(*reason)
                .when(*regex, |b| b.child(p.caption(text::bad_pattern())))
                .child(self.button(|| Action::Reset, cx));
        }
        let empty = self
            .snapshot()
            .is_some_and(|s| s.inventory.installations.is_empty());
        column()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .flex_1()
            .child(p.icon("search").size(px(30.)))
            .child(if empty {
                text::no_java()
            } else {
                text::no_results()
            })
            .when(empty, |b| b.child(p.caption(text::check_path())))
            .when(
                !empty && matches!(self.query, super::search::Query::Words(_)),
                |b| b.child(p.caption(text::major_hint()).text_center().px(px(12.))),
            )
            .when(!empty, |b| b.child(self.button(|| Action::Reset, cx)))
    }

    fn inventory_header(&self, layout: &RowLayout<'_>, tight: bool) -> Div {
        let p = self.colors;
        row()
            .h(px(if tight { 28. } else { 32. }))
            .flex_shrink_0()
            .pl(px(12.))
            .pr(px(20.))
            .border_b_1()
            .border_color(rgb(p.line))
            .text_size(px(13.))
            .text_color(rgb(p.muted))
            .child(cell(122., text::version()))
            .child(cell(46., text::kind()))
            .child(div().flex_1().truncate().child(if self.compact_rows() {
                text::name_folder()
            } else {
                text::name_vendor()
            }))
            .when(layout.arch, |b| b.child(cell(62., text::arch())))
            .child(cell(115., text::process()).text_right())
    }

    pub(super) fn inventory(&self, window: &gpui_kit::Window, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let items = self.visible(cx);
        let size = window.viewport_size();
        let layout = RowLayout::new(window, &items, self);
        let narrow = layout.narrow;
        let short = size.height < px(630.);
        let tight = narrow && short;
        let report = self.inventory_result_panel(tight, cx);
        let page = column()
            .p(px(if narrow { 10. } else { 16. }))
            .when(tight, |page| page.py(px(6.)))
            .flex_1()
            .child(self.toolbar(narrow, tight, cx))
            .when_some(self.snapshot(), |body, s| {
                body.child(self.inventory_summary(s, tight))
            });
        let Some(current) = self.current(&items) else {
            self.reveal.reset();
            return page.child(report.map_or_else(|| self.empty_inventory(cx), Styled::flex_1));
        };
        if let Some(index) = items.iter().position(|item| item.home == current.home)
            && let Some(target) = self.reveal.target(ListPosition {
                viewport: size,
                dense: self.compact_rows(),
                report_open: report.is_some(),
                index,
                count: items.len(),
            })
        {
            self.scroll.scroll_to_item(target);
        }
        let rows = column()
            .id("installations")
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(
                items
                    .iter()
                    .map(|i| self.list_item(i, i.home == current.home, &layout, cx)),
            );
        let list = column()
            .flex_1()
            .bg(rgb(p.panel))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(7.))
            .overflow_hidden()
            .child(self.inventory_header(&layout, tight))
            .child(
                column()
                    .relative()
                    .flex_1()
                    .child(rows)
                    .vertical_scrollbar(&self.scroll),
            );
        page.child(
            column()
                .flex_1()
                .gap(px(if tight {
                    6.
                } else if narrow {
                    10.
                } else {
                    14.
                }))
                .when(!narrow, Styled::flex_row)
                .child(list)
                .child(
                    report
                        .map_or_else(
                            || {
                                if narrow {
                                    self.compact(current, window, cx)
                                } else {
                                    self.details(current, short, window, cx)
                                }
                            },
                            |panel| {
                                panel
                                    .flex_shrink_0()
                                    .when(narrow, |b| b.h(px(if short { 150. } else { 184. })))
                            },
                        )
                        .when(!narrow, |b| b.w(px(312.))),
                ),
        )
    }
}

#[test]
fn reveal_tracks_resize_density_and_reordering_without_hijacking_manual_scroll() {
    use gpui_kit::size;
    let reveal = Reveal::default();
    let mut position = ListPosition {
        viewport: size(px(1200.), px(820.)),
        dense: false,
        report_open: false,
        index: 22,
        count: 23,
    };
    for (w, h) in [(1200., 820.), (540., 820.), (540., 520.), (1100., 520.)] {
        position.viewport = size(px(w), px(h));
        assert_eq!(reveal.target(position), Some(22));
        assert_eq!(reveal.target(position), None);
    }
    position.report_open = true;
    assert_eq!(reveal.target(position), Some(22));
    assert_eq!(reveal.target(position), None);
    position.dense = true;
    assert_eq!(reveal.target(position), Some(22));
    position.index = 5;
    assert_eq!(reveal.target(position), Some(5));
    assert_eq!(reveal.target(position), None);
    reveal.reset();
    assert_eq!(reveal.target(position), Some(5));
}
