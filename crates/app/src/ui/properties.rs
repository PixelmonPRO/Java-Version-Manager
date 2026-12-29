use super::{
    Action, Manager, Page,
    settings::Profile,
    style::{column, row},
};
use gpui_kit::{
    AppContext, Context, Div, Entity, FontWeight, InteractiveElement, ParentElement, Styled,
    Window,
    component::{
        input::{Input, InputState},
        scroll::ScrollableElement as _,
    },
    div,
    prelude::FluentBuilder as _,
    px, rgb,
};
use java_manager_core::i18n::text;
use std::path::PathBuf;

pub(super) struct Editor {
    key: PathBuf,
    fields: [Entity<InputState>; 5],
}

impl Manager {
    pub(super) fn installation_action(
        &mut self,
        action: &Action,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let items = self.visible(cx);
        let Some(item) = self.current(&items) else {
            self.notice = Some(text::choose_installation().into());
            return;
        };
        let home = item.home.clone();
        self.selected = Some(home.clone());
        match action {
            Action::Primary | Action::PathOnly => {
                self.navigate(Page::Environment);
                if matches!(action, Action::PathOnly) {
                    self.open_path(home, cx);
                } else {
                    self.open_environment(Some(home), cx);
                }
            }
            Action::Import | Action::Remove => {
                let expected = if matches!(action, Action::Remove) {
                    java_manager_packages::StorageAction::Remove
                } else {
                    java_manager_packages::StorageAction::Import
                };
                if self.managed(&home) != matches!(action, Action::Remove) {
                    self.notice = Some(text::changed_choice().into());
                    return;
                }
                self.navigate(Page::Storage);
                self.open_storage(Some((home, expected)), cx);
            }
            Action::Properties | Action::Favorite | Action::Hide => {
                let Some(key) = self.snapshot().and_then(|s| s.keys.get(&home)).cloned() else {
                    self.notice = Some(text::path_missing().into());
                    return;
                };
                let mut profile = self.settings.profile(&key).cloned().unwrap_or_default();
                if matches!(action, Action::Properties) {
                    let examples = [
                        text::build_example(),
                        "build-21",
                        text::work(),
                        "LTS, JavaFX",
                        text::local_tests(),
                    ];
                    let mut values = profile.fields().into_iter();
                    let fields = examples.map(|example| {
                        let value = values.next().unwrap_or_default();
                        let field = cx.new(|cx| InputState::new(window, cx).placeholder(example));
                        field.update(cx, |state, cx| {
                            state.set_value(value.to_owned(), window, cx);
                        });
                        field
                    });
                    self.navigate(Page::Properties);
                    if let Some(name) = fields.first() {
                        name.update(cx, |state, cx| state.focus(window, cx));
                    }
                    self.editor = Some(Editor { key, fields });
                    return;
                }
                let message = if matches!(action, Action::Favorite) {
                    profile.favorite = !profile.favorite;
                    if profile.favorite {
                        text::added_favorite()
                    } else {
                        text::removed_favorite()
                    }
                } else {
                    profile.hidden = !profile.hidden;
                    if profile.hidden {
                        text::hidden_now()
                    } else {
                        text::unhidden()
                    }
                };
                if self.save_profile(key, profile, cx) {
                    if self.settings.warning().is_none() {
                        self.notice = Some(message.into());
                    }
                    self.navigate(Page::Inventory);
                }
            }
            _ => (),
        }
    }

    pub(super) fn edit_profile(
        &mut self,
        save: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(editor) = &self.editor else {
            return;
        };
        if !save {
            for field in &editor.fields {
                field.update(cx, |state, cx| state.set_value("", window, cx));
            }
            return;
        }
        let key = editor.key.clone();
        let [name, alias, group, tags, note] = editor
            .fields
            .each_ref()
            .map(|field| field.read(cx).value().trim().to_owned());
        let profile = Profile {
            name,
            alias,
            group,
            tags,
            note,
            ..self.settings.profile(&key).cloned().unwrap_or_default()
        };
        if self.save_profile(key, profile, cx) {
            self.navigate(Page::Inventory);
        }
    }

    fn selection_header(&self, title: &'static str, cx: &Context<'_, Self>) -> Div {
        column()
            .gap(px(4.))
            .flex_shrink_0()
            .child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(self.button(|| Action::Back, cx)),
            )
            .child(
                self.colors
                    .caption(
                        self.selected
                            .as_ref()
                            .map_or_else(String::new, |h| h.display().to_string()),
                    )
                    .truncate(),
            )
    }

    pub(super) fn properties_page(&self, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let panel = column()
            .p(px(16.))
            .gap(px(12.))
            .flex_1()
            .child(self.selection_header(text::properties(), cx));
        let Some(editor) = &self.editor else {
            return panel.child(text::choose_java());
        };
        panel
            .when_some(self.notice.as_ref(), |body, message| {
                body.child(
                    div()
                        .flex_shrink_0()
                        .text_color(rgb(p.warn))
                        .child(message.clone()),
                )
            })
            .child(
                column()
                    .id("profile-fields")
                    .gap(px(10.))
                    .pr(px(16.))
                    .flex_1()
                    .child(p.caption(text::alias_rules()))
                    .children(
                        [
                            text::name(),
                            text::alias(),
                            text::group(),
                            text::tags(),
                            text::note(),
                        ]
                        .into_iter()
                        .zip(&editor.fields)
                        .map(|(label, field)| {
                            row()
                                .flex_shrink_0()
                                .max_w(px(760.))
                                .child(div().w(px(112.)).flex_shrink_0().child(label))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(Input::new(field).cleanable(true)),
                                )
                        }),
                    )
                    .overflow_y_scrollbar(),
            )
            .child(
                row()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(self.button(|| Action::SaveProfile, cx))
                    .child(self.button(|| Action::ClearProfile, cx))
                    .child(p.caption(text::cancel_escape())),
            )
    }
}
