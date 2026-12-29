use super::{Change, Manager, column, row};
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, StatefulInteractiveElement,
    Styled, div, prelude::FluentBuilder as _, px, rgb,
};
use java_manager_core::i18n::text;

impl Manager {
    pub(super) fn folder_hint(&self) -> Div {
        self.colors.caption(if self.settings.folders().is_empty() {
            text::folder_key()
        } else {
            text::folder_keys()
        })
    }

    pub(super) fn search_folders(&self, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let folders = self.settings.folders();
        column()
            .flex_shrink_0()
            .gap(px(4.))
            .child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text::search_folders()),
                    )
                    .child(self.setting_button(Change::Add, text::add(), "folder-plus", false, cx)),
            )
            .child(p.caption(text::choose_folder()))
            .children(folders.iter().enumerate().map(|(index, path)| {
                let name = path.display().to_string();
                row()
                    .id(("search-folder", index))
                    .when(self.settings.folder_index == Some(index), |b| {
                        b.bg(rgb(p.selected))
                    })
                    .gap(px(8.))
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(rgb(p.line))
                    .child(p.icon("folder"))
                    .child(div().min_w_0().flex_1().truncate().child(name.clone()))
                    .child(self.setting_button(
                        Change::Remove(path.clone()),
                        text::remove(),
                        "minus",
                        false,
                        cx,
                    ))
                    .tooltip(move |w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(name.clone()).build(w, cx)
                    })
            }))
    }

    pub(super) fn saved_aliases(&self, cx: &Context<'_, Self>) -> Div {
        let p = self.colors;
        let aliases = self
            .settings
            .prefs
            .profiles
            .iter()
            .filter(|(_, profile)| !profile.alias.is_empty());
        column()
            .w_full()
            .flex_shrink_0()
            .gap(px(6.))
            .mt(px(8.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text::aliases()),
            )
            .when(aliases.clone().next().is_none(), |b| {
                b.child(p.caption(text::no_aliases()))
            })
            .children(aliases.enumerate().map(|(index, (path, profile))| {
                let home = path.display().to_string();
                let status = if self
                    .snapshot()
                    .is_some_and(|s| !s.keys.values().any(|key| key == path))
                {
                    text::alias_missing()
                } else if profile.hidden {
                    text::alias_hidden()
                } else {
                    ""
                };
                let title = format!("@{}  {}{status}", profile.alias, profile.name);
                let tooltip = format!("{title}\n{home}");
                row()
                    .id(("alias-owner", index))
                    .flex_shrink_0()
                    .gap(px(8.))
                    .py(px(4.))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(
                        column()
                            .flex_1()
                            .child(div().truncate().child(title))
                            .child(p.caption(home).truncate()),
                    )
                    .child(self.setting_button(
                        Change::AskAlias(path.clone()),
                        text::free_alias(),
                        "x",
                        false,
                        cx,
                    ))
                    .tooltip(move |w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tooltip.clone()).build(w, cx)
                    })
            }))
    }
}
