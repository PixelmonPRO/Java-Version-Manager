use super::{Action, Manager};
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Svg, div, prelude::FluentBuilder as _, px, rgb, svg,
};
use java_manager_core::i18n::text;

#[derive(Clone, Copy, Debug)]
pub(super) struct Palette {
    pub dark: bool,
    pub bg: u32,
    pub panel: u32,
    pub line: u32,
    pub fg: u32,
    pub muted: u32,
    pub accent: u32,
    pub home: u32,
    pub selected: u32,
    pub hover: u32,
    pub warn: u32,
}

impl Palette {
    pub(super) const DARK: Self = Self {
        dark: true,
        bg: 0x19_23_26,
        panel: 0x20_2d_30,
        line: 0x34_44_47,
        fg: 0xe8_f1_f0,
        muted: 0xab_bd_bf,
        accent: 0x7a_d8_c1,
        home: 0xaf_cb_ff,
        selected: 0x26_47_42,
        hover: 0x30_40_43,
        warn: 0xff_c2_77,
    };
    pub(super) const LIGHT: Self = Self {
        dark: false,
        bg: 0xf3_f7_f7,
        panel: 0xff_ff_ff,
        line: 0xd4_df_de,
        fg: 0x15_2a_2c,
        muted: 0x50_65_68,
        accent: 0x00_6c_5b,
        home: 0x29_4c_91,
        selected: 0xd8_f1_ea,
        hover: 0xe6_ef_ee,
        warn: 0x8f_48_00,
    };

    pub(super) fn caption(self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(13.))
            .text_color(rgb(self.muted))
            .child(text.into())
    }
}

pub(super) fn row() -> Div {
    div().flex().flex_row().items_center()
}
pub(super) fn column() -> Div {
    div().flex().flex_col().min_h_0().min_w_0()
}
impl Palette {
    pub(super) fn icon(self, name: &str) -> Svg {
        svg()
            .text_color(rgb(self.fg))
            .path(format!("icons/{name}.svg"))
            .size(px(17.))
            .flex_shrink_0()
    }
}

impl Action {
    pub(super) const fn shortcut(&self) -> &'static str {
        match self {
            Self::ChooseProject | Self::Folder => "Ctrl+O",
            Self::Pin | Self::SaveProfile => "Ctrl+S",
            Self::Resolve => "Ctrl+R",
            Self::Copy => "Ctrl+Shift+C",
            Self::Terminal | Self::Install => "Ctrl+Enter",
            Self::Preview | Self::ShowInstalled => "Enter",
            Self::Theme => "Ctrl+L",
            Self::Refresh => "F5",
            Self::Reset | Self::Back | Self::CancelPreview => "Esc",
            Self::More => "Shift+F10",
            Self::Primary => "Ctrl+E",
            Self::PathOnly => "Ctrl+P",
            Self::Import => "Ctrl+I",
            Self::Remove => "Ctrl+Delete",
            Self::Properties => "F2",
            Self::Favorite => "Ctrl+D",
            Self::Hide => "Ctrl+H",
            Self::ClearProfile => "Ctrl+Shift+Backspace",
            Self::Trash => "Ctrl+8",
            Self::Restore => "Ctrl+7",
            Self::Collection(super::Collection::Favorites) => "Ctrl+B",
            Self::Collection(super::Collection::Hidden) => "Ctrl+\\",
            Self::Tab(super::Page::About) => "F1",
            Self::Tab(_) => "Ctrl+1",
            _ => "",
        }
    }
}
impl Manager {
    pub(super) fn action_label(
        &self,
        action: &Action,
        in_menu: bool,
        cx: &Context<'_, Self>,
    ) -> (&'static str, &'static str) {
        let p = self.colors;
        match action {
            Action::Tab(super::Page::About) => (text::about(), "info"),
            Action::Back if self.page == super::Page::About => (text::back(), "arrow-left"),
            Action::Tab(_) => (text::switch_java(), "layers"),
            Action::Back => (text::to_list(), "arrow-left"),
            Action::More => (text::more(), "ellipsis"),
            Action::Primary => (text::set_default(), "pin"),
            Action::PathOnly => (text::path_only_action(), "route"),
            Action::WindowsEnvironment => (text::windows_environment(), "settings"),
            Action::Remove => (text::to_trash(), "archive"),
            Action::Import if in_menu => (text::import_copy(), "folder-input"),
            Action::Import => (text::import(), "folder-input"),
            Action::Properties => (text::properties_action(), "pencil"),
            Action::Favorite
                if self
                    .current(&self.visible(cx))
                    .and_then(|item| self.profile(&item.home))
                    .is_some_and(|p| p.favorite) =>
            {
                (text::unfavorite(), "star-off")
            }
            Action::Favorite => (text::favorite(), "star"),
            Action::Hide if self.collection == super::Collection::Hidden => (text::unhide(), "eye"),
            Action::Hide => (text::hide(), "eye-off"),
            Action::SaveProfile => (text::save(), "save"),
            Action::ClearProfile => (text::clear_fields(), "rotate-ccw"),
            Action::Trash => (text::trash(), "archive"),
            Action::Restore => (text::restore_settings(), "undo-2"),
            Action::Collection(super::Collection::Favorites) => (text::favorites(), "star"),
            Action::Collection(super::Collection::Hidden) => (text::hidden(), "eye-off"),
            Action::ChooseProject => (text::pick_folder(), "folder-open"),
            Action::Pin => (text::pin(), "file-plus"),
            Action::Resolve => (text::read_file(), "file-search"),
            Action::ShowInstalled => (text::show(), "layers"),
            Action::Preview => (text::find_build(), "search"),
            Action::Install => (text::install_build(), "download"),
            Action::CancelPreview => (text::cancel_key(), "x"),
            Action::Theme if p.dark => (text::light(), "sun"),
            Action::Theme => (text::dark(), "moon"),
            Action::Refresh => (text::refresh(), "refresh-cw"),
            Action::Copy => (text::copy_path(), "copy"),
            Action::Folder => (text::open_folder(), "folder-open"),
            Action::Terminal => (text::open_terminal(), "terminal"),
            _ => (text::reset_filters(), "rotate-ccw"),
        }
    }
    pub(super) fn button(&self, action: fn() -> Action, cx: &Context<'_, Self>) -> Stateful<Div> {
        self.control(action, false, cx)
    }
    pub(super) fn control(
        &self,
        action: fn() -> Action,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> Stateful<Div> {
        let p = self.colors;
        let primary = matches!(
            action(),
            Action::SaveProfile
                | Action::Terminal
                | Action::Pin
                | Action::ShowInstalled
                | Action::Preview
                | Action::Install
        ) || (matches!(action(), Action::ChooseProject)
            && self.project_dir.is_none());
        let shortcut = action().shortcut();
        let (label, symbol) = self.action_label(&action(), false, cx);
        row()
            .id(label)
            .h(px(34.))
            .gap(px(8.))
            .px(px(if compact { 7. } else { 11. }))
            .rounded(px(5.))
            .cursor_pointer()
            .flex_shrink_0()
            .when(primary, |b| {
                b.bg(rgb(p.accent))
                    .text_color(rgb(p.bg))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .hover(move |b| {
                if primary {
                    b.opacity(0.88)
                } else {
                    b.bg(rgb(p.hover))
                }
            })
            .active(|b| b.opacity(0.72))
            .when(compact || !matches!(action(), Action::PathOnly), |b| {
                b.child(
                    p.icon(symbol)
                        .text_color(rgb(if primary { p.bg } else { p.fg })),
                )
            })
            .when(!compact, |b| match action() {
                Action::PathOnly => b.child(text::path_only_short()),
                _ => b.child(label),
            })
            .when(compact, |b| match action() {
                Action::Primary => b.child(label),
                Action::PathOnly => b.child("PATH…"),
                Action::Terminal => b.child(text::terminal()),
                _ => b,
            })
            .tooltip(move |w, cx| {
                let hint = if shortcut.is_empty()
                    || label.split_whitespace().next_back() == Some(shortcut)
                {
                    label.to_owned()
                } else {
                    format!("{label}    {shortcut}")
                };
                gpui_kit::component::tooltip::Tooltip::new(hint).build(w, cx)
            })
            .on_click(
                cx.listener(move |this, event: &gpui_kit::ClickEvent, window, cx| {
                    if matches!(action(), Action::More) {
                        this.open_menu(Some(event.position()), window, cx);
                    } else {
                        this.act(action(), window, cx);
                    }
                }),
            )
    }
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "Pixel offsets use floating point geometry"
)]
pub(super) fn page_text(scroll: &gpui_kit::ScrollHandle, name: &str) -> bool {
    use gpui_kit::point;
    let page = (scroll.bounds().size.height - px(32.)).max(px(24.));
    let y = scroll.offset().y;
    let end = -scroll.max_offset().y;
    let target = match name {
        "pageup" => (y + page).min(px(0.)),
        "pagedown" => (y - page).max(end),
        "home" => px(0.),
        "end" => end,
        _ => return false,
    };
    scroll.set_offset(point(px(0.), target));
    true
}
