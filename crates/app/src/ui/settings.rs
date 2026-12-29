use java_manager_core::i18n::{self, Language, text};
mod language;
mod page;
mod store;

use super::{Manager, Palette};
use gpui_kit::{
    Context, PathPromptOptions, Window,
    component::{Theme, ThemeMode},
};
use std::path::PathBuf;
pub(super) use store::{Choice, Order, Profile, SUPPLIERS, Terminal, VERSIONS, Visibility};
use store::{Motion, Preferences, Store};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Section {
    General,
    Catalog,
    Folders,
    Data,
}
impl Section {
    const fn next(self, forward: bool) -> Self {
        match (self, forward) {
            (Self::General, true) | (Self::Folders, false) => Self::Catalog,
            (Self::Catalog, true) | (Self::Data, false) => Self::Folders,
            (Self::Folders, true) | (Self::General, false) => Self::Data,
            (Self::Data, true) | (Self::Catalog, false) => Self::General,
        }
    }
}
#[derive(Clone, Debug)]
pub(super) enum Change {
    Section(Section),
    Language(Option<Language>),
    Catalog(Choice),
    Light(bool),
    Compact(bool),
    Motion(Motion),
    Startup(bool),
    Order(Order),
    Visibility(Visibility),
    Terminal(Terminal),
    Add,
    Remove(PathBuf),
    SelectFolder(usize),
    AskAlias(PathBuf),
    ConfirmAlias,
    AskReset,
    ConfirmReset,
    Cancel,
}

pub(super) struct Settings {
    section: Section,
    prefs: Preferences,
    store: Option<Store>,
    warning: Option<std::io::Error>,
    pub(super) confirm_reset: bool,
    pub(super) pending_alias: Option<(PathBuf, String)>,
    picking: bool,
    folder_index: Option<usize>,
    pending_check: bool,
}

impl Settings {
    pub(super) fn shortcut(&self, ctrl: bool, key: &str) -> Option<Change> {
        let last = self.folders().len().checked_sub(1);
        if !ctrl
            && self.section == Section::Catalog
            && let Some(choice) = self.prefs.catalog.changed(key)
        {
            return Some(Change::Catalog(choice));
        }
        match (ctrl, key) {
            (true, "g" | "п") if self.section == Section::General => {
                let mut choices = Language::ALL.into_iter();
                if let Some(current) = self.prefs.language {
                    let _ = choices.find(|&language| language == current);
                }
                Some(Change::Language(choices.next()))
            }
            (true, "left" | "right") => Some(Change::Section(self.section.next(key == "right"))),
            (true, "s" | "ы") => Some(Change::Order(match self.prefs.order {
                Order::Active => Order::Favorite,
                Order::Favorite => Order::Vendor,
                Order::Vendor => Order::Active,
            })),
            (true, "j" | "о") => Some(Change::Visibility(match self.prefs.visibility {
                Visibility::All => Visibility::Jdk,
                Visibility::Jdk => Visibility::Jre,
                Visibility::Jre => Visibility::All,
            })),
            (true, "t" | "е") => Some(Change::Terminal(match self.prefs.terminal {
                Terminal::Cmd => Terminal::PowerShell,
                Terminal::PowerShell => Terminal::Cmd,
            })),
            (true, "o" | "щ") => Some(Change::Add),
            (true, "m" | "ь") if self.section == Section::General => {
                Some(Change::Motion(match self.prefs.motion {
                    Motion::System => Motion::On,
                    Motion::On => Motion::Off,
                    Motion::Off => Motion::System,
                }))
            }
            (true, "d" | "в") => Some(Change::Compact(!self.prefs.compact_rows)),
            (true, "u" | "г") => Some(Change::Startup(!self.startup_check())),
            (true, "r" | "к") => Some(Change::AskReset),
            (true, "enter") if self.pending_alias.is_some() => Some(Change::ConfirmAlias),
            (true, "enter") if self.confirm_reset => Some(Change::ConfirmReset),
            (false, "escape") => Some(Change::Cancel),
            (false, "down") => Some(Change::SelectFolder(
                self.folder_index
                    .map_or(0, |i| i.saturating_add(1))
                    .min(last?),
            )),
            (false, "up") => Some(Change::SelectFolder(
                self.folder_index.map_or(last?, |i| i.saturating_sub(1)),
            )),
            (false, "delete") if self.section == Section::Folders => Some(Change::Remove(
                self.folders().get(self.folder_index?)?.clone(),
            )),
            _ => None,
        }
    }

    pub(super) fn warning(&self) -> Option<String> {
        self.warning.as_ref().map(|error| {
            if self.store.is_some() {
                text::settings_failed(error)
            } else {
                text::settings_untouched(error)
            }
        })
    }

    fn use_language(preference: Option<Language>) {
        let active = preference.unwrap_or_else(|| Language::preferred(sys_locale::get_locales()));
        i18n::activate(active);
        gpui_kit::component::set_locale(active.code());
    }

    pub(super) fn load() -> Self {
        Self::use_language(None);
        let (store, prefs, warning) = match Store::local() {
            Ok((store, prefs)) => (Some(store), prefs, None),
            Err(e) => (None, Preferences::default(), Some(e)),
        };
        if prefs.language.is_some() {
            Self::use_language(prefs.language);
        }
        Self {
            store,
            section: Section::General,
            pending_check: prefs.check_updates_on_startup,
            prefs,
            warning,
            confirm_reset: false,
            pending_alias: None,
            picking: false,
            folder_index: None,
        }
    }

    pub(super) const fn catalog(&self) -> Choice {
        self.prefs.catalog
    }

    pub(super) fn profile(&self, home: &std::path::Path) -> Option<&Profile> {
        self.prefs.profiles.get(home)
    }
    pub(super) const fn order(&self) -> Order {
        self.prefs.order
    }
    pub(super) const fn terminal(&self) -> Terminal {
        self.prefs.terminal
    }
    pub(super) const fn filter(&self) -> Option<super::Kind> {
        match self.prefs.visibility {
            Visibility::All => None,
            Visibility::Jdk => Some(super::Kind::Jdk),
            Visibility::Jre => Some(super::Kind::Jre),
        }
    }

    pub(super) fn folders(&self) -> &[PathBuf] {
        &self.prefs.search_folders
    }

    pub(super) fn take_startup_check(&mut self) -> bool {
        std::mem::take(&mut self.pending_check) && self.startup_check()
    }

    const fn startup_check(&self) -> bool {
        self.prefs.check_updates_on_startup
    }
}

impl Manager {
    pub(super) const fn compact_rows(&self) -> bool {
        self.settings.prefs.compact_rows
    }

    pub(super) fn apply_appearance(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        use gpui_kit::base::{ReduceMotionPreference, set_reduce_motion_preference};
        set_reduce_motion_preference(
            match self.settings.prefs.motion {
                Motion::System => ReduceMotionPreference::System,
                Motion::On => ReduceMotionPreference::Allow,
                Motion::Off => ReduceMotionPreference::Reduce,
            },
            cx,
        );
        if self.colors.dark != self.settings.prefs.light_theme {
            return;
        }
        let (colors, mode) = if self.settings.prefs.light_theme {
            (Palette::LIGHT, ThemeMode::Light)
        } else {
            (Palette::DARK, ThemeMode::Dark)
        };
        self.colors = colors;
        Theme::change(mode, Some(window), cx);
    }

    pub(super) fn save_profile(
        &mut self,
        key: PathBuf,
        profile: Profile,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if let Some(message) = self.settings.prefs.alias_conflict(&key, &profile.alias) {
            self.notice = Some(message);
            return false;
        }
        let mut prefs = self.settings.prefs.clone();
        if profile == Profile::default() {
            prefs.profiles.remove(&key);
        } else {
            prefs.profiles.insert(key, profile);
        }
        self.save_settings(prefs, cx)
    }

    fn save_settings(&mut self, prefs: Preferences, cx: &mut Context<'_, Self>) -> bool {
        let changed_roots = prefs.search_folders != self.settings.prefs.search_folders;
        if let Some(store) = &mut self.settings.store {
            if let Err(e) = store.save(&prefs) {
                self.settings.warning = Some(e);
                self.notice = self.settings.warning();
                return false;
            }
            self.settings.warning = None;
            self.notice = Some(text::settings_saved().into());
        } else if let Err(e) = prefs.validate() {
            self.notice = Some(e.to_string());
            return false;
        } else {
            self.notice = Some(text::temporary().into());
        }
        let visibility_changed = self.settings.prefs.visibility != prefs.visibility;
        if prefs.catalog != self.settings.prefs.catalog {
            self.catalog.apply_defaults(prefs.catalog);
        }
        self.settings.prefs = prefs;
        if visibility_changed {
            self.filter = self.settings.filter();
        }
        if changed_roots {
            self.settings.folder_index = None;
            // Dropping the previous GPUI task cancels its result before a new scan starts.
            self.scan = None;
            self.refresh(cx);
        }
        true
    }

    pub(super) fn change_setting(
        &mut self,
        change: Change,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let pending = self.settings.pending_alias.take();
        let mut next = self.settings.prefs.clone();
        let confirming = std::mem::take(&mut self.settings.confirm_reset)
            && matches!(change, Change::ConfirmReset);
        match change {
            Change::Section(section) => {
                self.settings.section = section;
                self.settings.folder_index = None;
                return;
            }
            Change::Language(language) => next.language = language,
            Change::Catalog(choice) => next.catalog = choice,
            Change::Terminal(value) => next.terminal = value,
            Change::Visibility(value) => next.visibility = value,
            Change::Order(value) => next.order = value,
            Change::Light(value) => next.light_theme = value,
            Change::Compact(value) => next.compact_rows = value,
            Change::Motion(value) => next.motion = value,
            Change::Startup(value) => next.check_updates_on_startup = value,
            Change::Remove(path) => next.search_folders.retain(|folder| folder != &path),
            Change::Add => {
                self.settings.section = Section::Folders;
                self.choose_search_folder(cx);
                return;
            }
            Change::SelectFolder(index) => {
                self.settings.section = Section::Folders;
                self.settings.folder_index = Some(index);
                self.notice = self
                    .settings
                    .folders()
                    .get(index)
                    .map(|path| text::remove_path(path.display()));
                return;
            }
            Change::AskAlias(home) => {
                if let Some(profile) = next.profiles.get(&home).filter(|p| !p.alias.is_empty()) {
                    self.settings.pending_alias = Some((home, profile.alias.clone()));
                }
                return;
            }
            Change::ConfirmAlias => {
                let Some((home, alias)) = pending else {
                    return;
                };
                if !next.release_alias(&home, &alias) {
                    return;
                }
            }
            Change::AskReset => {
                self.settings.confirm_reset = true;
                return;
            }
            Change::ConfirmReset if confirming => {
                let profiles = next.profiles;
                next = Preferences::default();
                next.profiles = profiles;
            }
            Change::ConfirmReset | Change::Cancel => {
                self.settings.folder_index = None;
                return;
            }
        }
        let language_changed = self.settings.prefs.language != next.language;
        if self.save_settings(next, cx) {
            if confirming {
                self.catalog.apply_defaults(self.settings.catalog());
            }
            if language_changed {
                Settings::use_language(self.settings.prefs.language);
                self.search.update(cx, |state, cx| {
                    state.set_placeholder(text::search_java(), window, cx);
                });
                self.query =
                    super::search::Query::new(&self.search.read(cx).value(), self.query.regex());
                self.notice = Some(
                    if self.settings.store.is_some() {
                        text::language_changed()
                    } else {
                        text::temporary()
                    }
                    .into(),
                );
                self.reveal.reset();
            }
        }
        self.apply_appearance(window, cx);
    }

    fn choose_search_folder(&mut self, cx: &Context<'_, Self>) {
        if self.settings.picking {
            return;
        }
        self.settings.picking = true;
        let dialog = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(text::add_directory().into()),
        });
        cx.spawn(async move |this, cx| {
            let result = dialog.await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |state, cx| {
                    state.settings.picking = false;
                    match result {
                        Ok(Ok(Some(paths))) => {
                            let mut next = state.settings.prefs.clone();
                            next.search_folders.extend(paths);
                            state.save_settings(next, cx);
                        }
                        Ok(Ok(None)) => (),
                        Ok(Err(e)) => state.notice = Some(text::picker_error(e)),
                        Err(_) => state.notice = Some(text::dialog_closed().into()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}
