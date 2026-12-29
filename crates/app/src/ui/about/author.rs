//! Author profile and donation addresses for Java Version Manager.
use super::{Manager, column, row};
use gpui_kit::{
    Bounds, ClipboardItem, Context, Div, FontWeight, ParentElement, Styled, canvas, div, fill,
    point, px, rgb, size,
};
use java_manager_core::i18n::text;
use java_manager_core::legal::{AUTHOR, CONTACT, Wallet};
use qrcodegen::{DataTooLong, QrCode, QrCodeEcc};
use std::rc::Rc;

impl Manager {
    pub(super) fn author_card(&self, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let name = div()
            .text_size(px(17.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(AUTHOR);
        let heading = row()
            .flex_wrap()
            .gap(px(8.))
            .child(name)
            .child(p.caption(text::author_role()));
        let contact = self
            .about_button("about-email", "mail", cx)
            .label(CONTACT)
            .tooltip(text::contact_author())
            .on_click(|_, _, cx| cx.open_url(&format!("mailto:{CONTACT}")));
        let copy = self
            .about_button("about-copy-email", "copy", cx)
            .tooltip(text::copy_email())
            .accessibility_label(text::copy_email())
            .on_click(cx.listener(|this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(CONTACT.into()));
                this.notice = Some(text::email_copied().into());
                cx.notify();
            }));
        column()
            .flex_shrink_0()
            .rounded(px(7.))
            .bg(rgb(p.panel))
            .p(px(14.))
            .gap(px(8.))
            .child(heading)
            .child(div().line_height(px(21.)).child(text::author_message()))
            .child(row().flex_wrap().gap(px(8.)).child(contact).child(copy))
    }
}

pub(super) struct Preview {
    pub network: &'static str,
    code: Rc<QrCode>,
}

impl Preview {
    pub(super) fn new(wallet: Wallet) -> Result<Self, DataTooLong> {
        let code = QrCode::encode_text(wallet.address, QrCodeEcc::Medium)?;
        Ok(Self {
            network: wallet.network,
            code: Rc::new(code),
        })
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "GPUI pixel offsets span at most 177 QR modules plus eight margin modules at 4 px each"
    )]
    pub(super) fn view(&self) -> Div {
        let code = Rc::clone(&self.code);
        // Four white modules on each edge, including in the dark theme.
        let square = px(4.);
        let side = square * (0..code.size()).count().saturating_add(8);
        div().size(side).flex_shrink_0().child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    window.paint_quad(fill(bounds, rgb(0xff_ff_ff)));
                    let origin = bounds.origin + point(square * 4., square * 4.);
                    for (row, y) in (0..code.size()).enumerate() {
                        for (column, x) in (0..code.size()).enumerate() {
                            if code.get_module(x, y) {
                                let offset = point(square * column, square * row);
                                let tile = Bounds::new(origin + offset, size(square, square));
                                window.paint_quad(fill(tile, rgb(0)));
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::about::About;
    use java_manager_core::legal::WALLETS;

    #[test]
    fn switching_networks_replaces_the_qr_with_exact_address_bytes()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut about = About::default();
        assert!(about.preview.is_none());
        for (index, wallet) in WALLETS.into_iter().enumerate() {
            about.toggle(wallet, index)?;
            let preview = about
                .preview
                .as_ref()
                .ok_or("selected address has no QR code")?;
            assert_eq!(preview.network, wallet.network);
            let expected = QrCode::encode_binary(wallet.address.as_bytes(), QrCodeEcc::Medium)?;
            assert_eq!(preview.code.size(), expected.size());
            for y in 0..expected.size() {
                for x in 0..expected.size() {
                    assert_eq!(preview.code.get_module(x, y), expected.get_module(x, y));
                }
            }
        }
        if let Some(last) = WALLETS.last() {
            about.toggle(*last, WALLETS.len().saturating_sub(1))?;
        }
        assert!(about.preview.is_none());
        Ok(())
    }
}
