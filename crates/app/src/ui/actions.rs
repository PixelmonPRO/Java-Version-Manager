use super::{Collection, Manager, Page, search::SearchKey, settings::Change};
use gpui_kit::{ClipboardItem, Context, KeyDownEvent, Window};
use java_manager_core::Kind;
use java_manager_core::i18n::text;
use std::path::PathBuf;

mod launch;

#[derive(Debug)]
pub(super) enum Action {
    Tab(Page),
    Theme,
    Settings(Change),
    Refresh,
    Search,
    ToggleRegex,
    Reset,
    Filter(Option<Kind>),
    Select(PathBuf),
    Move(bool),
    Collection(Collection),
    More,
    Primary,
    PathOnly,
    WindowsEnvironment,
    Import,
    Remove,
    Favorite,
    Hide,
    Properties,
    SaveProfile,
    ClearProfile,
    Restore,
    Trash,
    Back,
    Copy,
    Folder,
    Terminal,
    ChooseProject,
    Pin,
    Resolve,
    Preview,
    CancelPreview,
    ShowInstalled,
    Install,
    CatalogKey(String),
}

impl Action {
    pub(super) fn management(managed: bool) -> fn() -> Self {
        if managed {
            || Self::Remove
        } else {
            || Self::Import
        }
    }

    fn inventory_preview(key: &str, managed: bool) -> Option<Self> {
        match (key, managed) {
            ("i" | "ш", false) => Some(Self::Import),
            ("delete", true) => Some(Self::Remove),
            _ => None,
        }
    }
}

impl Manager {
    pub(super) fn navigate(&mut self, page: Page) {
        self.menu = None;
        if page == Page::Inventory {
            self.reveal.reset();
        }
        if page == Page::About && self.page != Page::About {
            self.before_about = self.page;
            self.page = page;
            return;
        }
        if self.page == Page::About && page == self.before_about {
            self.page = page;
            return;
        }
        if self.page != page {
            self.updates.cancel_preview();
            self.environment.cancel_preview();
            self.storage.cancel_preview();
            self.editor = None;
            self.settings.confirm_reset = false;
            self.settings.pending_alias = None;
            self.page = page;
        }
    }

    pub(super) fn key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let key = &event.keystroke;
        if self.result_key(key, window, cx) {
            cx.stop_propagation();
            return;
        }
        let name = key.key.to_lowercase();
        if self.page == Page::About && self.about_key(&name, key.modifiers.control, window, cx) {
            cx.stop_propagation();
            return;
        }
        if self.page == Page::Inventory {
            match self.search_key(&name, key.modifiers.control, window, cx) {
                SearchKey::Input => return,
                SearchKey::Clear | SearchKey::Select { .. } => {
                    cx.stop_propagation();
                    return;
                }
                SearchKey::Manager => {}
            }
        }
        if self.menu.is_some() && !key.modifiers.control && self.menu_key(&name, window, cx) {
            cx.stop_propagation();
            return;
        }
        if self.page == Page::Diagnostics
            && key.modifiers.control
            && self.diagnostic_key(&name, window, cx)
        {
            cx.stop_propagation();
            return;
        }
        if (self.page == Page::Environment
            && self.environment_key(&name, key.modifiers.control, cx))
            || (self.page == Page::Storage && self.storage_key(&name, key.modifiers.control, cx))
        {
            cx.stop_propagation();
            return;
        }
        if self.page == Page::Updates && self.updates_key(&name, key.modifiers.control, cx) {
            cx.stop_propagation();
            return;
        }
        if self.page == Page::Settings
            && let Some(change) = self.settings.shortcut(key.modifiers.control, &name)
        {
            cx.stop_propagation();
            self.act(Action::Settings(change), window, cx);
            return;
        }
        if let Some(action) = self.shortcut(&name, key, cx) {
            cx.stop_propagation();
            self.act(action, window, cx);
        }
    }

    fn shortcut(
        &self,
        name: &str,
        key: &gpui_kit::Keystroke,
        cx: &Context<'_, Self>,
    ) -> Option<Action> {
        Some(match (key.modifiers.control, name) {
            (false, "f1") => Action::Tab(Page::About),
            (true, "7") => Action::Restore,
            (true, "8") => Action::Trash,
            (false, "escape")
                if matches!(
                    self.page,
                    Page::About | Page::Properties | Page::Environment | Page::Storage
                ) =>
            {
                Action::Back
            }
            (true, "s" | "ы") if self.page == Page::Properties => Action::SaveProfile,
            (true, "backspace") if self.page == Page::Properties && key.modifiers.shift => {
                Action::ClearProfile
            }
            (true, "5") => Action::Tab(Page::Updates),
            (true, "," | "б" | "6") => Action::Tab(Page::Settings),
            (true, "3") => Action::Tab(Page::Project),
            (true, "4") => Action::Tab(Page::Catalog),
            (true, "1") => Action::Tab(Page::Inventory),
            (true, "2") => Action::Tab(Page::Diagnostics),
            (true, "f" | "а" | "k" | "л") => Action::Search,
            (true, "l" | "д") => Action::Theme,
            (false, "f5") => Action::Refresh,
            (true, "o" | "щ") if self.page == Page::Project => Action::ChooseProject,
            (true, "s" | "ы") if self.page == Page::Project => Action::Pin,
            (true, "r" | "к") if self.page == Page::Project => Action::Resolve,
            (ctrl, key) if self.page == Page::Catalog => self.catalog_key(ctrl, key)?,
            _ if self.page != Page::Inventory => return None,
            (false, "r" | "к") if key.modifiers.alt => Action::ToggleRegex,
            (false, "f10") if key.modifiers.shift => Action::More,
            (false, "f2") => Action::Properties,
            (true, "e" | "у") => Action::Primary,
            (true, "p" | "з") => Action::PathOnly,
            (true, "i" | "ш" | "delete")
                if !key.modifiers.shift && !key.modifiers.alt && !key.modifiers.platform =>
            {
                let row = self.current(&self.visible(cx))?;
                Action::inventory_preview(name, self.managed(&row.home))?
            }
            (true, "d" | "в") => Action::Favorite,
            (true, "h" | "р") => Action::Hide,
            (true, "b" | "и") => Action::Collection(Collection::Favorites),
            (true, "bslash" | "\\") => Action::Collection(Collection::Hidden),
            (false, "escape") => Action::Reset,
            (false, "up") if self.page == Page::Inventory => Action::Move(false),
            (false, "down") if self.page == Page::Inventory => Action::Move(true),
            (true, "enter") => Action::Terminal,
            (true, "o" | "щ") => Action::Folder,
            (true, "c" | "с") if key.modifiers.shift => Action::Copy,
            (true, "0") => Action::Filter(None),
            (true, "j" | "о") => Action::Filter(Some(Kind::Jdk)),
            (true, "r" | "к") => Action::Filter(Some(Kind::Jre)),
            _ => return None,
        })
    }

    fn show_collection(
        &mut self,
        collection: Collection,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let toggling = self.page == Page::Inventory && self.collection == collection;
        if matches!(self.page, Page::Settings | Page::Catalog) {
            self.filter = None;
            self.query = super::search::Query::default();
            self.search
                .update(cx, |state, cx| state.set_value("", window, cx));
        }
        self.navigate(Page::Inventory);
        self.collection = if toggling {
            Collection::Main
        } else {
            collection
        };
        self.reveal.reset();
    }

    fn show_installed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(home) = self.installed_home().cloned() else {
            return;
        };
        let collection = if self.profile(&home).is_some_and(|profile| profile.hidden) {
            Collection::Hidden
        } else {
            Collection::Main
        };
        self.show_collection(collection, window, cx);
        if self.visible(cx).iter().any(|item| item.home == home) {
            self.selected = Some(home);
            self.reveal.reset();
        }
    }

    fn move_selection(&mut self, forward: bool, cx: &Context<'_, Self>) {
        let rows = self.visible(cx);
        if let Some(current) = self.current(&rows)
            && let Some(index) = rows.iter().position(|r| r.home == current.home)
        {
            let next = if forward {
                index.saturating_add(1)
            } else {
                index.saturating_sub(1)
            };
            if let Some(row) = rows.get(next) {
                self.selected = Some(row.home.clone());
                self.reveal.reset();
            }
        }
    }

    fn reset_filters(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.collection = Collection::Main;
        self.filter = None;
        self.query = super::search::Query::default();
        self.search
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.reveal.reset();
    }

    pub(super) fn act(&mut self, action: Action, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.menu = None;
        self.storage.collapse_result();
        self.notice = None;
        self.focus.focus(window, cx);
        match action {
            Action::Import | Action::Remove | Action::Trash if self.storage.writing() => {
                self.notice = Some(text::wait_storage().into());
            }
            Action::ShowInstalled => self.show_installed(window, cx),
            Action::CatalogKey(key) => self.catalog.change(&key),
            Action::CancelPreview => self.catalog.cancel_lookup(),
            Action::ChooseProject => self.choose_project(cx),
            Action::Pin | Action::Resolve => self.project_action(matches!(action, Action::Pin), cx),
            Action::Preview | Action::Install => {
                self.package_action(matches!(action, Action::Install), cx);
            }
            Action::Tab(page) => self.navigate(page),
            Action::Theme => self.change_setting(Change::Light(self.colors.dark), window, cx),
            Action::Settings(change) => self.change_setting(change, window, cx),
            Action::Refresh if self.page == Page::Storage => self.refresh_storage(cx),
            Action::Refresh => self.refresh(cx),
            Action::ToggleRegex => {
                self.query =
                    super::search::Query::new(&self.search.read(cx).value(), !self.query.regex());
                self.reveal.reset();
                self.search.update(cx, |state, cx| state.focus(window, cx));
            }
            Action::Search => {
                self.navigate(Page::Inventory);
                self.search.update(cx, |state, cx| {
                    state.focus(window, cx);
                    state.select_all(window, cx);
                });
            }
            Action::Collection(collection) => {
                self.show_collection(collection, window, cx);
            }
            Action::Restore => {
                self.navigate(Page::Environment);
                self.open_environment(None, cx);
            }
            Action::Trash => {
                self.navigate(Page::Storage);
                self.open_storage(None, cx);
            }
            Action::Back if self.page == Page::About => self.navigate(self.before_about),
            Action::Back => self.navigate(Page::Inventory),
            Action::SaveProfile | Action::ClearProfile => {
                self.edit_profile(matches!(action, Action::SaveProfile), window, cx);
            }
            Action::More => self.open_menu(None, window, cx),
            Action::WindowsEnvironment => {
                if let Err(error) = launch::advanced_settings() {
                    self.notice = Some(text::launch_error(error));
                }
            }
            Action::Primary
            | Action::PathOnly
            | Action::Import
            | Action::Remove
            | Action::Favorite
            | Action::Hide
            | Action::Properties => {
                self.installation_action(&action, window, cx);
            }
            Action::Reset => self.reset_filters(window, cx),
            Action::Filter(filter) => {
                self.navigate(Page::Inventory);
                self.filter = filter;
                self.reveal.reset();
            }
            Action::Select(home) => {
                self.selected = Some(home);
                self.reveal.reset();
            }
            Action::Move(forward) => self.move_selection(forward, cx),
            Action::Copy | Action::Folder | Action::Terminal => {
                let rows = self.visible(cx);
                if let Some(item) = self.current(&rows) {
                    self.notice = Some(match action {
                        Action::Copy => {
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                item.home.display().to_string(),
                            ));
                            text::path_copied().to_owned()
                        }
                        _ => launch::launch(
                            &item.home,
                            matches!(action, Action::Terminal).then_some(self.settings.terminal()),
                        )
                        .unwrap_or_else(text::launch_error),
                    });
                }
            }
        }
        cx.notify();
    }
}

#[test]
fn preview_shortcuts_match_buttons_and_never_change_operation() {
    for key in ["i", "ш"] {
        assert!(matches!(
            Action::inventory_preview(key, false),
            Some(Action::Import)
        ));
        assert!(Action::inventory_preview(key, true).is_none());
    }
    assert!(matches!(
        Action::inventory_preview("delete", true),
        Some(Action::Remove)
    ));
    assert!(Action::inventory_preview("delete", false).is_none());
    assert_eq!(Action::management(false)().shortcut(), "Ctrl+I");
    assert_eq!(Action::management(true)().shortcut(), "Ctrl+Delete");
}
