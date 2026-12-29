use super::{
    Action, Manager, Page,
    style::{column, row},
};
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, Pixels, Point,
    StatefulInteractiveElement, Styled, Window, anchored, deferred, div, point,
    prelude::FluentBuilder as _, px, rgb,
};
use std::path::{Path, PathBuf};

type Commands = [fn() -> Action; 11];

fn commands(managed: bool) -> Commands {
    [
        || Action::Terminal,
        || Action::Folder,
        || Action::Copy,
        || Action::Properties,
        || Action::Favorite,
        || Action::Hide,
        || Action::Primary,
        || Action::PathOnly,
        Action::management(managed),
        || Action::Trash,
        || Action::Restore,
    ]
}

pub(super) struct Menu {
    home: PathBuf,
    caption: String,
    position: Point<Pixels>,
    active: usize,
    commands: Commands,
}

impl Menu {
    fn step(&mut self, forward: bool) {
        let last = self.commands.len().saturating_sub(1);
        self.active = if forward {
            if self.active == last {
                0
            } else {
                self.active.saturating_add(1)
            }
        } else {
            self.active.checked_sub(1).unwrap_or(last)
        };
    }

    fn targets(&self, clicked: &Path, current: Option<&Path>) -> bool {
        self.home == clicked && current == Some(clicked)
    }
}

impl Manager {
    pub(super) fn open_row_menu(
        &mut self,
        home: PathBuf,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.page != Page::Inventory || !self.visible(cx).iter().any(|row| row.home == home) {
            return;
        }
        self.focus.focus(window, cx);
        self.selected = Some(home.clone());
        self.reveal.reset();
        self.menu = Some(Menu {
            commands: commands(self.managed(&home)),
            caption: super::inventory::inspector_path(window, &home),
            home,
            position,
            active: 0,
        });
        cx.notify();
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "GPUI pixel offsets use finite floating-point viewport coordinates"
    )]
    fn menu_anchor(&self, index: Option<usize>) -> Point<Pixels> {
        let bounds = self.scroll.bounds();
        let y = index
            .and_then(|index| self.scroll.bounds_for_item(index))
            .map_or_else(|| bounds.top(), |b| b.bottom() + self.scroll.offset().y);
        point(
            bounds.left() + px(24.),
            y.max(bounds.top()).min(bounds.bottom()),
        )
    }

    pub(super) fn open_menu(
        &mut self,
        position: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let rows = self.visible(cx);
        let Some(row) = self.current(&rows) else {
            return;
        };
        let position = position.unwrap_or_else(|| {
            self.menu_anchor(rows.iter().position(|item| item.home == row.home))
        });
        self.open_row_menu(row.home.clone(), position, window, cx);
    }

    fn run_command(
        &mut self,
        home: &Path,
        index: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let current = self
            .current(&self.visible(cx))
            .map(|item| item.home.as_path());
        if let Some(menu) = &self.menu
            && menu.targets(home, current)
            && let Some(command) = menu.commands.get(index)
        {
            self.act(command(), window, cx);
        } else {
            self.menu = None;
            cx.notify();
        }
    }

    pub(super) fn menu_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(menu) = &mut self.menu else {
            return false;
        };
        match key {
            "escape" => self.menu = None,
            "down" | "up" => menu.step(key == "down"),
            "enter" => {
                let index = menu.active;
                let home = menu.home.clone();
                self.run_command(&home, index, window, cx);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(super) fn popup(&self, menu: &Menu, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        let p = self.colors;
        let full_path = menu.home.display().to_string();
        let panel = column()
            .id("java-menu")
            .occlude()
            .w(px(340.))
            .p(px(5.))
            .rounded(px(8.))
            .shadow_lg()
            .bg(rgb(p.panel))
            .border_1()
            .border_color(rgb(p.line))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.menu = None;
                cx.notify();
            }))
            .child(
                p.caption(menu.caption.clone())
                    .id("menu-home")
                    .tooltip(move |w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(full_path.clone()).build(w, cx)
                    })
                    .px(px(9.))
                    .py(px(5.))
                    .truncate(),
            )
            .children(menu.commands.iter().enumerate().map(|(index, command)| {
                let action = command();
                let (label, icon) = self.action_label(&action, true, cx);
                let home = menu.home.clone();
                column()
                    .when(matches!(index, 0 | 3 | 6 | 9), |group| {
                        group.child(div().my(px(3.)).h(px(1.)).bg(rgb(p.line)))
                    })
                    .child(
                        row()
                            .id(("menu-command", index))
                            .h(px(31.))
                            .px(px(9.))
                            .gap(px(9.))
                            .rounded(px(5.))
                            .cursor_pointer()
                            .when(menu.active == index, |b| {
                                b.bg(rgb(p.selected)).text_color(rgb(p.accent))
                            })
                            .active(|b| b.opacity(0.75))
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered
                                    && let Some(menu) = &mut this.menu
                                    && menu.active != index
                                {
                                    menu.active = index;
                                    cx.notify();
                                }
                            }))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.run_command(&home, index, window, cx);
                            }))
                            .child(p.icon(icon).text_color(rgb(if menu.active == index {
                                p.accent
                            } else {
                                p.muted
                            })))
                            .child(label)
                            .child(div().flex_1())
                            .child(p.caption(action.shortcut())),
                    )
            }));
        deferred(
            anchored()
                .position(menu.position)
                .snap_to_window_with_margin(px(6.))
                .child(panel),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_and_external_java_have_separate_default_and_path_actions() {
        for managed in [false, true] {
            let items = commands(managed);
            let mut shortcuts = items.iter().map(|item| item().shortcut());
            assert!(shortcuts.any(|key| key == "Ctrl+E"));
            assert!(shortcuts.any(|key| key == "Ctrl+P"));
            assert!(shortcuts.any(|key| key == if managed { "Ctrl+Delete" } else { "Ctrl+I" }));
        }
    }

    #[test]
    fn wrapping_and_stale_selection() {
        let a = Path::new("jdk-17");
        let b = Path::new("jdk-21");
        let mut menu = Menu {
            home: a.into(),
            caption: String::new(),
            commands: commands(false),
            position: Point::default(),
            active: 0,
        };
        menu.step(false);
        assert!(matches!(
            menu.commands.get(menu.active).map(|command| command()),
            Some(Action::Restore)
        ));
        menu.step(true);
        assert_eq!(menu.active, 0);
        assert!(menu.targets(a, Some(a)));
        assert!(!menu.targets(a, None));
        assert!(!menu.targets(a, Some(b)));
        assert!(!menu.targets(b, Some(a)));
    }
}
