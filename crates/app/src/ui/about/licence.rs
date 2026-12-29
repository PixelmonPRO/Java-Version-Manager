use super::{About, Manager, column, reader::LegalText, row};
use gpui_kit::{
    Context, Div, FontWeight, ParentElement, Styled, div, prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;
use java_manager_core::legal::{ATTRIBUTION, CONTACT, LICENCE, PROJECT};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

fn notices_path(exe: &Path) -> io::Result<PathBuf> {
    let path = exe.with_file_name("THIRD-PARTY-NOTICES.txt");
    if !path.symlink_metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            text::regular_file(),
        ));
    }
    fs::File::open(&path)?;
    Ok(path)
}

fn open_notices() -> Result<(), String> {
    let path = match env::current_exe().and_then(|exe| notices_path(&exe)) {
        Ok(path) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(text::notices_missing().into());
        }
        Err(error) => {
            return Err(text::notices_access(error));
        }
    };
    let Some(root) = env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    else {
        return Err(text::notices_no_explorer().into());
    };
    match Command::new(root.join("explorer.exe")).arg(path).spawn() {
        Ok(_) => Ok(()),
        Err(error) => Err(text::notices_manual(error)),
    }
}

impl Manager {
    pub(super) fn licence_summary(&self) -> Div {
        let p = self.colors;
        column()
            .w_full()
            .max_w(px(860.))
            .flex_shrink_0()
            .gap(px(10.))
            .py(px(12.))
            .border_t_1()
            .border_color(rgb(p.line))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(17.))
                    .child(text::licences()),
            )
            .child(
                column()
                    .gap(px(8.))
                    .p(px(14.))
                    .rounded(px(7.))
                    .bg(rgb(p.panel))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text::licence_title(LICENCE)),
                    )
                    .child(format!("{ATTRIBUTION} · v{}", env!("CARGO_PKG_VERSION")))
                    .child(p.caption(text::licence_notice()))
                    .child(p.caption(text::terms_excerpt(text::terms_summary())))
                    .child(p.caption(text::source_url(PROJECT)))
                    .child(p.caption(text::contact_email(CONTACT)))
                    .child(p.caption(text::legal_original())),
            )
    }

    pub(super) fn licence_controls(&self, cx: &Context<'_, Self>) -> Div {
        let buttons = [
            (LegalText::Licence, "LICENSE", text::licence_text()),
            (
                LegalText::Terms,
                "ADDITIONAL-TERMS.txt",
                text::additional_terms(),
            ),
        ]
        .map(|(document, file, label)| {
            self.about_button(file, "eye", cx)
                .label(label)
                .tooltip(file)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.about.reader.open(document);
                    cx.notify();
                }))
        });
        row()
            .w_full()
            .max_w(px(860.))
            .flex_shrink_0()
            .flex_wrap()
            .gap(px(8.))
            .children(buttons)
    }
    pub(super) fn licence_footer(&self, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        column()
            .w_full()
            .max_w(px(860.))
            .flex_shrink_0()
            .gap(px(10.))
            .pt(px(12.))
            .child(
                column()
                    .flex_shrink_0()
                    .gap(px(7.))
                    .p(px(14.))
                    .bg(rgb(p.panel))
                    .rounded(px(7.))
                    .child(
                        row()
                            .gap(px(7.))
                            .child(p.icon("package").text_color(rgb(p.accent)))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(text::java_distributions()),
                            ),
                    )
                    .child(text::java_rights())
                    .child(p.caption(text::java_trademarks()))
                    .child(p.caption("JAVA-DISTRIBUTIONS.txt")),
            )
            .child(
                row().child(
                    self.about_button("about-third-party", "folder-open", cx)
                        .label(text::third_party())
                        .tooltip(text::open_notices())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.about.notices_error = open_notices().err();
                            this.notice = this
                                .about
                                .notices_error
                                .is_none()
                                .then(|| text::notices_opening().into());
                            if this.about.notices_error.is_some() {
                                this.about
                                    .scroll
                                    .scroll_to_top_of_item(About::LICENCES.saturating_add(2));
                            }
                            cx.notify();
                        })),
                ),
            )
            .when_some(self.about.notices_error.as_ref(), |footer, error| {
                footer.child(
                    row()
                        .gap(px(8.))
                        .p(px(10.))
                        .bg(rgb(self.colors.panel))
                        .rounded(px(5.))
                        .text_color(rgb(self.colors.warn))
                        .child(
                            self.colors
                                .icon("triangle-alert")
                                .flex_shrink_0()
                                .text_color(rgb(self.colors.warn)),
                        )
                        .child(div().flex_1().min_w_0().child(error.clone())),
                )
            })
            .child(
                div()
                    .mt(px(6.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(17.))
                    .child(text::privacy()),
            )
            .child(self.colors.caption(text::privacy_note()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_must_be_a_regular_file_beside_the_executable() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let exe = dir.path().join("java-manager.exe");
        let path = dir.path().join("THIRD-PARTY-NOTICES.txt");
        assert!(matches!(notices_path(&exe), Err(e) if e.kind() == io::ErrorKind::NotFound));
        fs::create_dir(&path)?;
        assert!(matches!(notices_path(&exe), Err(e) if e.kind() == io::ErrorKind::InvalidData));
        fs::remove_dir(&path)?;
        fs::write(&path, "Third-party notices")?;
        assert_eq!(notices_path(&exe)?, path);
        Ok(())
    }
}
