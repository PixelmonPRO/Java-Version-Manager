use super::super::{Order, Palette, Terminal, Visibility};
use super::{Change, Manager, Motion, column, row, settings_group};
use gpui_kit::{Context, Div, FontWeight, ParentElement, Styled, div, px, rgb};
use java_manager_core::i18n::text;

fn options(p: Palette) -> Div {
    row()
        .flex_shrink_0()
        .gap(px(2.))
        .p(px(3.))
        .rounded(px(7.))
        .bg(rgb(p.panel))
}

impl Manager {
    fn setting_row(&self, title: &'static str, hint: &'static str, options: Div) -> Div {
        let p = self.colors;
        row()
            .flex_shrink_0()
            .gap(px(10.))
            .py(px(4.))
            .line_height(px(18.))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                column()
                    .flex_1()
                    .gap(px(2.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(p.caption(hint)),
            )
            .child(options)
    }

    fn motion_options(&self, cx: &Context<'_, Self>) -> Div {
        let buttons = [
            (Motion::System, text::system_language(), "monitor"),
            (Motion::On, text::on(), "play"),
            (Motion::Off, text::off(), "pause"),
        ]
        .map(|(mode, label, icon)| {
            self.setting_button(
                Change::Motion(mode),
                label,
                icon,
                self.settings.prefs.motion == mode,
                cx,
            )
        });
        self.setting_row(
            text::animations(),
            "Ctrl+M",
            options(self.colors).children(buttons),
        )
    }

    pub(super) fn appearance_options(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let light = self.settings.prefs.light_theme;
        let compact = self.settings.prefs.compact_rows;
        settings_group(narrow, 3.)
            .child(
                self.setting_row(
                    text::theme(),
                    text::change_theme(),
                    options(self.colors)
                        .child(self.setting_button(
                            Change::Light(false),
                            text::dark(),
                            "moon",
                            !light,
                            cx,
                        ))
                        .child(self.setting_button(
                            Change::Light(true),
                            text::light(),
                            "sun",
                            light,
                            cx,
                        )),
                ),
            )
            .child(self.motion_options(cx))
            .child(
                self.setting_row(
                    text::row_height(),
                    text::rows_key(),
                    options(self.colors)
                        .child(self.setting_button(
                            Change::Compact(false),
                            text::normal(),
                            "rows-2",
                            !compact,
                            cx,
                        ))
                        .child(self.setting_button(
                            Change::Compact(true),
                            text::compact(),
                            "rows-4",
                            compact,
                            cx,
                        )),
                ),
            )
    }

    pub(super) fn inventory_options(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let prefs = &self.settings.prefs;
        settings_group(narrow, 3.)
            .child(
                self.setting_row(
                    text::sort(),
                    "Ctrl+S",
                    options(self.colors)
                        .child(self.setting_button(
                            Change::Order(Order::Active),
                            "PATH",
                            "terminal",
                            prefs.order == Order::Active,
                            cx,
                        ))
                        .child(self.setting_button(
                            Change::Order(Order::Favorite),
                            text::favorites(),
                            "star",
                            prefs.order == Order::Favorite,
                            cx,
                        ))
                        .child(self.setting_button(
                            Change::Order(Order::Vendor),
                            text::vendor(),
                            "layers",
                            prefs.order == Order::Vendor,
                            cx,
                        )),
                ),
            )
            .child(
                self.setting_row(
                    text::show_kind(),
                    text::initial_filter(),
                    options(self.colors)
                        .child(self.setting_button(
                            Change::Visibility(Visibility::All),
                            text::all(),
                            "layers",
                            prefs.visibility == Visibility::All,
                            cx,
                        ))
                        .child(self.setting_button(
                            Change::Visibility(Visibility::Jdk),
                            "JDK",
                            "coffee",
                            prefs.visibility == Visibility::Jdk,
                            cx,
                        ))
                        .child(self.setting_button(
                            Change::Visibility(Visibility::Jre),
                            "JRE",
                            "coffee",
                            prefs.visibility == Visibility::Jre,
                            cx,
                        )),
                ),
            )
    }

    pub(super) fn launch_options(&self, narrow: bool, cx: &Context<'_, Self>) -> Div {
        let prefs = &self.settings.prefs;
        let startup = prefs.check_updates_on_startup;
        settings_group(narrow, 3.)
            .child(
                self.setting_row(
                    text::terminal(),
                    text::terminal_key(),
                    options(self.colors)
                        .child(self.setting_button(
                            Change::Terminal(Terminal::Cmd),
                            "cmd",
                            "terminal",
                            prefs.terminal == Terminal::Cmd,
                            cx,
                        ))
                        .child(self.setting_button(
                            Change::Terminal(Terminal::PowerShell),
                            "PowerShell",
                            "terminal",
                            prefs.terminal == Terminal::PowerShell,
                            cx,
                        )),
                ),
            )
            .child(
                self.setting_row(
                    text::startup_updates(),
                    text::updates_key(),
                    options(self.colors)
                        .child(self.setting_button(
                            Change::Startup(false),
                            text::off(),
                            "circle-off",
                            !startup,
                            cx,
                        ))
                        .child(self.setting_button(
                            Change::Startup(true),
                            text::on(),
                            "toggle-right",
                            startup,
                            cx,
                        )),
                ),
            )
    }
}
