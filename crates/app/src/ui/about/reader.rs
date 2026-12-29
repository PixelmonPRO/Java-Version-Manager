use super::{Manager, column, row};
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, Role, ScrollHandle, Stateful,
    StatefulInteractiveElement, Styled, Toggled, Window,
    component::{scroll::ScrollableElement as _, tooltip::Tooltip},
    div,
    prelude::FluentBuilder as _,
    px, rgb,
};
use java_manager_core::i18n::text;
use java_manager_core::legal::{LICENCE_TEXT, TERMS_TEXT};
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LegalText {
    Licence,
    Terms,
}

impl LegalText {
    const fn text(self) -> &'static str {
        match self {
            Self::Licence => LICENCE_TEXT,
            Self::Terms => TERMS_TEXT,
        }
    }

    fn blocks(self) -> &'static [Block] {
        static LICENCE: LazyLock<Vec<Block>> = LazyLock::new(|| paragraphs(LICENCE_TEXT));
        static TERMS: LazyLock<Vec<Block>> = LazyLock::new(|| paragraphs(TERMS_TEXT));
        match self {
            Self::Licence => &LICENCE,
            Self::Terms => &TERMS,
        }
    }
}

struct Block {
    text: String,
    heading: bool,
    inset: bool,
}

fn paragraphs(source: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut separate = true;
    for line in source.lines() {
        let text = line.trim();
        if text.is_empty() {
            separate = true;
            continue;
        }
        // These boundaries occur without a blank line in the distributed texts.
        if !separate
            && ![
                "Version 3,",
                "Everyone is permitted",
                "(b) ",
                "https://",
                "Copyright (C) <year>",
            ]
            .iter()
            .any(|prefix| text.starts_with(prefix))
            && let Some(block) = blocks.last_mut()
        {
            block.text.push(' ');
            block.text.push_str(text);
            continue;
        }
        let heading = blocks.is_empty()
            || matches!(
                text,
                "Preamble"
                    | "TERMS AND CONDITIONS"
                    | "END OF TERMS AND CONDITIONS"
                    | "How to Apply These Terms to Your New Programs"
                    | "Nothing else"
            )
            || text.starts_with("Term ")
            || text
                .split_once(". ")
                .is_some_and(|(number, _)| number.parse::<u8>().is_ok());
        blocks.push(Block {
            text: text.to_owned(),
            heading,
            inset: !heading
                && (line.starts_with("    ") && !text.starts_with("Version 3,")
                    || text.starts_with("(a) ")
                    || text.starts_with("(b) ")),
        });
        separate = false;
    }
    blocks
}

#[derive(Default)]
pub(super) struct Reader {
    pub(super) current: Option<LegalText>,
    original: bool,
    licence: ScrollHandle,
    terms: ScrollHandle,
    licence_source: ScrollHandle,
    terms_source: ScrollHandle,
}

impl Reader {
    pub(super) const fn open(&mut self, document: LegalText) {
        if self.current.is_none() {
            self.original = false;
        }
        self.current = Some(document);
    }

    const fn scroll(&self, document: LegalText) -> &ScrollHandle {
        match (document, self.original) {
            (LegalText::Licence, false) => &self.licence,
            (LegalText::Terms, false) => &self.terms,
            (LegalText::Licence, true) => &self.licence_source,
            (LegalText::Terms, true) => &self.terms_source,
        }
    }

    fn key(&mut self, name: &str) -> bool {
        let Some(document) = self.current else {
            return false;
        };
        match name {
            "escape" => self.current = None,
            "left" => self.open(LegalText::Licence),
            "right" => self.open(LegalText::Terms),
            _ => return crate::ui::style::page_text(self.scroll(document), name),
        }
        true
    }
}

impl Manager {
    pub(in crate::ui) fn about_key(
        &mut self,
        name: &str,
        ctrl: bool,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if ctrl || !self.about.reader.key(name) {
            return false;
        }
        cx.notify();
        true
    }

    fn reader_toggle(&self, label: &'static str, icon: &str, selected: bool) -> Stateful<Div> {
        let p = self.colors;
        let color = if selected { p.bg } else { p.accent };
        row()
            .id(label)
            .role(Role::Button)
            .aria_label(label)
            .aria_toggled(if selected {
                Toggled::True
            } else {
                Toggled::False
            })
            .flex_shrink_0()
            .h(px(32.))
            .px(px(10.))
            .gap(px(6.))
            .rounded(px(5.))
            .cursor_pointer()
            .bg(rgb(if selected { p.accent } else { p.selected }))
            .text_color(rgb(color))
            .hover(move |s| {
                if selected {
                    s.opacity(0.9)
                } else {
                    s.bg(rgb(p.hover))
                }
            })
            .active(|s| s.opacity(0.8))
            .child(
                p.icon(if selected { "check" } else { icon })
                    .text_color(rgb(color)),
            )
            .child(label)
    }

    fn reader_toolbar(&self, document: LegalText, cx: &Context<'_, Self>) -> Div {
        let reader = &self.about.reader;
        let tabs = [
            (LegalText::Licence, "AGPL v3", text::licence_left()),
            (LegalText::Terms, text::terms(), text::terms_right()),
        ]
        .map(|(target, label, tip)| {
            let active = target == document;
            self.reader_toggle(label, "file-search", active)
                .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.about.reader.open(target);
                    cx.notify();
                }))
        });
        row()
            .flex_shrink_0()
            .flex_wrap()
            .gap(px(8.))
            .px(px(16.))
            .py(px(10.))
            .child(
                self.about_button("reader-back", "arrow-left", cx)
                    .label(text::overview())
                    .tooltip(text::licence_back())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.about.reader.current = None;
                        cx.notify();
                    })),
            )
            .children(tabs)
            .child(div().flex_1())
            .child(
                self.reader_toggle(text::original(), "eye", reader.original)
                    .tooltip({
                        let tip = if reader.original {
                            text::return_to_reader()
                        } else {
                            text::original_format()
                        };
                        move |w, cx| Tooltip::new(tip).build(w, cx)
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.about.reader.original = !this.about.reader.original;
                        cx.notify();
                    })),
            )
    }

    pub(super) fn reader_page(&self, document: LegalText, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let reader = &self.about.reader;
        let scroll = reader.scroll(document);
        let body = column()
            .w_full()
            .max_w(px(720.))
            .flex_shrink_0()
            .py(px(20.));
        let body = if reader.original {
            body.font_family("Consolas")
                .text_size(px(15.))
                .line_height(px(22.))
                .child(div().w_full().flex_shrink_0().child(document.text()))
        } else {
            body.gap(px(12.))
                .text_size(px(16.))
                .line_height(px(24.))
                .children(document.blocks().iter().enumerate().map(|(index, block)| {
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .when(block.inset, |d| d.pl(px(16.)))
                        .when(block.heading, |d| {
                            d.font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(if index == 0 { 20. } else { 18. }))
                                .line_height(px(26.))
                                .when(index != 0, |d| d.mt(px(8.)).text_color(rgb(p.accent)))
                        })
                        .child(block.text.clone())
                }))
        };
        let content = column()
            .id("about-legal-text")
            .role(Role::Group)
            .aria_label(match document {
                LegalText::Licence => text::licence_text(),
                LegalText::Terms => text::additional_terms(),
            })
            .flex_1()
            .items_center()
            .px(px(24.))
            .overflow_y_scroll()
            .track_scroll(scroll)
            .child(body);
        column()
            .flex_1()
            .text_color(rgb(p.fg))
            .child(self.reader_toolbar(document, cx))
            .child(
                column()
                    .relative()
                    .flex_1()
                    .bg(rgb(p.panel))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(content)
                    .vertical_scrollbar(scroll),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::point;
    use java_manager_core::legal::{ATTRIBUTION, PROJECT};

    #[test]
    fn reading_preserves_every_token_in_order_and_rejoins_wrapped_prose() {
        for document in [LegalText::Licence, LegalText::Terms] {
            let blocks = document.blocks();
            assert!(
                blocks
                    .iter()
                    .flat_map(|b| b.text.split_whitespace())
                    .eq(document.text().split_whitespace())
            );
            assert!(blocks.iter().all(|b| !b.text.contains(['\r', '\n'])));
            assert!(blocks.iter().any(|b| b.text.len() > 180));
        }
    }

    #[test]
    fn headings_lists_and_attribution_keep_their_boundaries() {
        let licence = LegalText::Licence.blocks();
        for section in 0..=17 {
            let prefix = format!("{section}. ");
            assert!(
                licence
                    .iter()
                    .any(|b| b.heading && b.text.starts_with(&prefix))
            );
        }
        for line in LICENCE_TEXT
            .lines()
            .filter(|l| l.starts_with("    ") && l.trim().chars().nth(1) == Some(')'))
        {
            assert!(
                licence
                    .iter()
                    .any(|b| b.inset && b.text.starts_with(line.trim()))
            );
        }
        let terms = LegalText::Terms.blocks();
        for heading in ["Term 1 -", "Term 2 -", "Nothing else"] {
            assert!(
                terms
                    .iter()
                    .any(|b| b.heading && b.text.starts_with(heading))
            );
        }
        let mut inset = terms.iter().filter(|b| b.inset).map(|b| b.text.as_str());
        assert_eq!(inset.next(), Some(ATTRIBUTION));
        assert_eq!(inset.next(), Some(PROJECT));
        assert!(inset.next().is_some_and(|s| s.starts_with("(a) ")));
        assert!(inset.next().is_some_and(|s| s.starts_with("(b) ")));
    }

    #[test]
    fn switching_documents_and_original_keeps_positions_until_explicit_return() {
        let mut reader = Reader::default();
        assert!(!reader.key("escape"));
        reader.open(LegalText::Licence);
        reader
            .scroll(LegalText::Licence)
            .set_offset(point(px(0.), px(-300.)));
        assert!(reader.key("right"));
        assert!(reader.current == Some(LegalText::Terms));
        assert_eq!(reader.scroll(LegalText::Terms).offset().y, px(0.));
        assert!(reader.key("right"));
        assert!(reader.current == Some(LegalText::Terms));
        assert!(reader.key("left"));
        reader.original = true;
        assert_eq!(reader.scroll(LegalText::Licence).offset().y, px(0.));
        reader.original = false;
        assert_eq!(reader.scroll(LegalText::Licence).offset().y, px(-300.));
        assert!(reader.key("home"));
        assert_eq!(reader.scroll(LegalText::Licence).offset().y, px(0.));
        assert!(reader.key("escape"));
        assert!(reader.current.is_none());
        assert!(!reader.key("pagedown"));
    }
}
