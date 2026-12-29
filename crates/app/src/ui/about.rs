use java_manager_core::i18n::text;
mod author;
mod licence;
mod reader;

use self::{author::Preview, reader::Reader};
use super::{
    Action, Manager,
    shell::BRAND,
    style::{column, row},
};
use gpui_kit::{
    ClipboardItem, Context, Div, FontWeight, InteractiveElement, ParentElement, ScrollHandle,
    StatefulInteractiveElement, Styled,
    component::{
        Icon,
        button::{Button, ButtonCustomVariant, ButtonVariants as _},
        scroll::ScrollableElement as _,
    },
    div, img,
    prelude::FluentBuilder as _,
    px, rgb,
};
use java_manager_core::legal::{LICENCE, PROJECT, WALLETS, Wallet};
use std::sync::Arc;

const REPORT: &str = concat!(
    env!("CARGO_PKG_REPOSITORY"),
    "/issues/new?body=Java%20Version%20Manager%20",
    env!("CARGO_PKG_VERSION")
);
const VERSION: &str = concat!("Java Version Manager ", env!("CARGO_PKG_VERSION"));

#[derive(Default)]
pub(super) struct About {
    preview: Option<Preview>,
    scroll: ScrollHandle,
    reader: Reader,
    notices_error: Option<String>,
}

impl About {
    const LICENCES: usize = WALLETS.len().saturating_add(1);

    fn toggle(&mut self, wallet: Wallet, index: usize) -> Result<(), qrcodegen::DataTooLong> {
        if self
            .preview
            .as_ref()
            .is_some_and(|qr| qr.network == wallet.network)
        {
            self.preview = None;
        } else {
            self.preview = Some(Preview::new(wallet)?);
            // The introduction is the first child of the scrolling column.
            self.scroll.scroll_to_item(index.saturating_add(1));
        }
        Ok(())
    }
}

impl Manager {
    pub(super) fn about_page(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        if let Some(document) = self.about.reader.current {
            return self.reader_page(document, cx);
        }
        let scroll = &self.about.scroll;
        let content = column()
            .id("about-content")
            .flex_1()
            .items_center()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .px(px(if narrow { 16. } else { 24. }))
            .pb(px(20.))
            .child(self.introduction(cx))
            .children(
                WALLETS
                    .into_iter()
                    .enumerate()
                    .map(|(index, wallet)| self.wallet_row((index, wallet), narrow, cx)),
            )
            .child(self.licence_summary())
            .child(self.licence_controls(cx))
            .child(self.licence_footer(cx));
        column()
            .flex_1()
            .child(
                row()
                    .flex_shrink_0()
                    .px(px(16.))
                    .py(px(10.))
                    .gap(px(14.))
                    .child(self.button(|| Action::Back, cx))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text::about()),
                    )
                    .child(
                        self.about_button("about-licences", "file-search", cx)
                            .label(text::licences())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.about.scroll.scroll_to_top_of_item(About::LICENCES);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                column()
                    .relative()
                    .flex_1()
                    .child(content)
                    .vertical_scrollbar(scroll),
            )
            .text_color(rgb(p.fg))
    }

    fn about_button(
        &self,
        id: impl Into<gpui_kit::ElementId>,
        icon: &str,
        cx: &Context<'_, Self>,
    ) -> Button {
        let p = self.colors;
        Button::new(id)
            .icon(Icon::default().path(format!("icons/{icon}.svg")))
            .custom(
                ButtonCustomVariant::new(cx)
                    .foreground(rgb(p.accent).into())
                    .color(rgb(p.selected).into())
                    .hover(rgb(p.hover).into())
                    .active(rgb(p.selected).into()),
            )
            .rounded(px(5.))
            .h(px(32.))
    }

    fn project_header(&self, cx: &Context<'_, Self>) -> Div {
        let title = div()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(21.))
            .child("Java Version Manager");
        let version = self
            .colors
            .caption(text::version_licence(env!("CARGO_PKG_VERSION"), LICENCE));
        let copy = self
            .about_button("about-version", "copy", cx)
            .accessibility_label(text::copy_version())
            .tooltip(text::copy_version())
            .on_click(cx.listener(|this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(VERSION.into()));
                this.notice = Some(text::version_copied().into());
                cx.notify();
            }));
        row()
            .gap(px(12.))
            .child(img(Arc::clone(&BRAND)).size(px(54.)).flex_shrink_0())
            .child(column().flex_1().child(title).child(version))
            .child(copy)
    }

    fn introduction(&self, cx: &Context<'_, Self>) -> Div {
        let links = [
            ("star", text::star(), PROJECT),
            ("github", text::sources(), PROJECT),
            ("bug", text::report_bug(), REPORT),
        ]
        .map(|(icon, label, url)| {
            self.about_button(icon, icon, cx)
                .label(label)
                .tooltip(url)
                .on_click(move |_, _, cx| cx.open_url(url))
        });
        let support = div()
            .mt(px(6.))
            .text_size(px(17.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text::donate());
        let hint = self.colors.caption(text::donation_note());
        column()
            .w_full()
            .max_w(px(860.))
            .flex_shrink_0()
            .gap(px(10.))
            .pb(px(14.))
            .child(self.project_header(cx))
            .child(row().flex_wrap().gap(px(6.)).children(links))
            .child(self.author_card(cx))
            .child(support)
            .child(hint)
    }

    fn wallet_row(
        &self,
        (index, wallet): (usize, Wallet),
        narrow: bool,
        cx: &Context<'_, Self>,
    ) -> Div {
        let p = self.colors;
        let network = wallet.network;
        let preview = self
            .about
            .preview
            .as_ref()
            .filter(|qr| qr.network == network);
        let label = if preview.is_some() {
            text::hide_qr()
        } else {
            text::qr()
        };
        let info = column()
            .gap(px(4.))
            .when(!narrow, Styled::flex_1)
            .child(
                row()
                    .gap(px(10.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(network))
                    .child(
                        p.caption(match wallet.network {
                            "ERC20" => text::ethereum(),
                            "TRC20" => text::tron(),
                            _ => wallet.purpose,
                        })
                        .min_w_0()
                        .flex_1(),
                    ),
            )
            .child(
                div()
                    .font_family("Consolas")
                    .text_size(px(13.))
                    .child(wallet.address),
            );
        let actions = row()
            .gap(px(6.))
            .flex_shrink_0()
            .child(
                self.about_button(("address-copy", index), "copy", cx)
                    .label(text::copy())
                    .accessibility_label(text::copy_address(network))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(wallet.address.into()));
                        this.notice = Some(text::address_copied(network));
                        cx.notify();
                    })),
            )
            .child(
                self.about_button(("address-qr", index), "qr-code", cx)
                    .label(label)
                    .accessibility_label(format!("{label} · {network}"))
                    .aria_expanded(preview.is_some())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.notice = this
                            .about
                            .toggle(wallet, index)
                            .err()
                            .map(|_| text::qr_error(network));
                        cx.notify();
                    })),
            );
        column()
            .w_full()
            .max_w(px(860.))
            .flex_shrink_0()
            .gap(px(10.))
            .py(px(12.))
            .border_t_1()
            .border_color(rgb(p.line))
            .child(
                if narrow { column() } else { row() }
                    .gap(px(8.))
                    .child(info)
                    .child(actions),
            )
            .when_some(preview, |c, qr| {
                c.child(row().justify_center().child(qr.view()))
            })
    }
}
