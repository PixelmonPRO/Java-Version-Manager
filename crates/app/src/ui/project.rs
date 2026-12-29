use super::{
    Action, Manager, Page,
    style::{column, row},
};
use gpui_kit::{
    AppContext as _, Context, Div, FontWeight, ParentElement, PathPromptOptions, Styled,
    component::scroll::ScrollableElement as _, div, prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;

impl Manager {
    pub(super) fn choose_project(&mut self, cx: &Context<'_, Self>) {
        if self.project_busy {
            return;
        }
        self.project_busy = true;
        let dialog = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(text::project_folder().into()),
        });
        cx.spawn(async move |this, cx| {
            let result = dialog.await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |state, cx| {
                    state.project_busy = false;
                    match result {
                        Ok(Ok(Some(paths))) => {
                            state.project_dir = paths.into_iter().next();
                            state.project_message = None;
                        }
                        Ok(Ok(None)) => (),
                        Ok(Err(e)) => {
                            state.project_message = Some(text::folder_error(e));
                        }
                        Err(_) => state.project_message = Some(text::dialog_closed().into()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn project_action(&mut self, write: bool, cx: &Context<'_, Self>) {
        if self.project_busy {
            return;
        }
        if write && self.storage.writing() {
            self.project_message = Some(text::storage_busy().into());
            return;
        }
        let Some(project) = self.project_dir.clone() else {
            return;
        };
        let home = self
            .current(&self.visible(cx))
            .map(|item| item.home.clone());
        self.project_busy = true;
        let folders = self.settings.folders().to_vec();
        let job = cx.background_spawn(async move {
            if write {
                let home = home.ok_or_else(|| std::io::Error::other(text::choose_first()))?;
                create_project_file(&project, &home)
            } else {
                let item = java_manager_core::resolve_with_folders(&project, &folders)?;
                Ok(text::project_java(item.home.display()))
            }
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |state, cx| {
                    state.project_busy = false;
                    state.project_message = Some(result.unwrap_or_else(text::error));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn project(&self, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let rows = self.visible(cx);
        let item = self.current(&rows);
        let selected = item.map_or_else(
            || text::choose_inventory().into(),
            |i| i.home.display().to_string(),
        );
        let path = self.project_dir.as_ref().map_or_else(
            || text::project_hint().into(),
            |d| d.join(".java-version").display().to_string(),
        );
        let body = column()
            .p(px(16.))
            .gap(px(9.))
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text::project_title()),
            )
            .child(p.caption(text::project_info()))
            .child(
                column()
                    .gap(px(6.))
                    .flex_shrink_0()
                    .p(px(12.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(p.panel))
                    .child(
                        row()
                            .gap(px(12.))
                            .child(self.button(|| Action::ChooseProject, cx))
                            .child(p.caption("Ctrl+O")),
                    )
                    .child(path)
                    .child(
                        row()
                            .mt(px(10.))
                            .pt(px(10.))
                            .border_t_1()
                            .border_color(rgb(p.line))
                            .gap(px(16.))
                            .child(p.caption(text::file_preview()))
                            .child(self.button(|| Action::Tab(Page::Inventory), cx)),
                    )
                    .child(selected),
            )
            .when(self.project_dir.is_some() && !self.project_busy, |b| {
                b.child(
                    row()
                        .gap(px(10.))
                        .when(item.is_some(), |b| b.child(self.button(|| Action::Pin, cx)))
                        .child(self.button(|| Action::Resolve, cx)),
                )
            })
            .when(self.project_busy, |b| b.child(text::wait()))
            .when_some(self.project_message.as_ref(), |b, msg| b.child(msg.clone()))
            .child(p.caption(text::no_overwrite()))
            .when(self.project_dir.is_some(), |b| {
                b.child(p.caption(text::project_keys()))
            });
        column()
            .flex_1()
            .child(body.flex_1().overflow_y_scrollbar())
    }
}

fn create_project_file(
    project: &std::path::Path,
    home: &std::path::Path,
) -> std::io::Result<String> {
    match java_manager_core::pin(project, home, false) {
        Ok(()) => Ok(text::created(project.join(".java-version").display())),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            Ok(text::already_pinned().to_owned())
        }
        Err(error) => Err(error),
    }
}

#[test]
fn existing_project_file_offers_read_and_preserves_contents() -> std::io::Result<()> {
    use std::fs;

    let project = tempfile::tempdir()?;
    let file = project.path().join(".java-version");
    let home = project.path().join("jdk");
    fs::create_dir_all(home.join("bin"))?;
    fs::write(home.join("bin/java.exe"), [])?;
    fs::write(&file, "17\r\n")?;
    let outcome = create_project_file(project.path(), &home)?;
    assert!(outcome.contains("Ctrl+R"), "{outcome}");
    assert_eq!(fs::read_to_string(file)?, "17\r\n");
    Ok(())
}
