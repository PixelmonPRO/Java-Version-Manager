use java_manager_core::i18n::text;
mod about;
mod actions;
mod activity;
mod catalog;
mod details;
mod diagnostics;
mod environment;
mod inventory;
mod menu;
mod project;
mod properties;
mod search;
mod settings;
mod shell;
mod storage;
mod style;
mod updates;
mod vendor;

use actions::Action;
use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, ScrollHandle, Task, Window,
    component::input::{InputEvent, InputState},
};
use java_manager_core::{Environment, Finding, Installation, Inventory, Kind};
use std::{
    io,
    path::{Path, PathBuf},
};
use style::Palette;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Inventory,
    Diagnostics,
    Project,
    Catalog,
    Updates,
    Settings,
    About,
    Properties,
    Environment,
    Storage,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Collection {
    #[default]
    Main,
    Favorites,
    Hidden,
}

struct Snapshot {
    env: Environment,
    inventory: Inventory,
    issues: Vec<Finding>,
    diagnostic_targets: diagnostics::Targets,
    active: Option<PathBuf>,
    home: Option<PathBuf>,
    keys: std::collections::HashMap<PathBuf, PathBuf>,
    saved: Option<PathBuf>,
    managed: std::collections::HashSet<PathBuf>,
}

impl Snapshot {
    fn read(folders: &[PathBuf]) -> io::Result<Self> {
        let env = Environment::capture()?;
        let mut inventory = Inventory::discover(&env, folders);
        let issues = env.findings();
        let diagnostic_targets = diagnostics::Targets::read(&env, &inventory);
        let active = env
            .java
            .first()
            .and_then(|path| diagnostic_targets.executable(path))
            .cloned();
        let home = env
            .process_home
            .as_ref()
            .and_then(|path| diagnostic_targets.home(path))
            .cloned();
        inventory.installations.sort_by_key(|item| {
            (
                Some(&item.home) != active.as_ref(),
                Some(&item.home) != home.as_ref(),
            )
        });
        let keys: std::collections::HashMap<_, _> = inventory
            .installations
            .iter()
            .filter_map(|item| Some((item.home.clone(), item.home.canonicalize().ok()?)))
            .collect();
        let saved = env
            .user_home
            .as_ref()
            .and_then(|path| diagnostic_targets.home(path))
            .cloned();
        let managed = keys
            .keys()
            .filter(|home| storage::is_managed_home(home))
            .cloned()
            .collect();
        Ok(Self {
            env,
            inventory,
            issues,
            diagnostic_targets,
            active,
            home,
            keys,
            saved,
            managed,
        })
    }
}

struct Manager {
    data: Option<io::Result<Snapshot>>,
    page: Page,
    about: about::About,
    before_about: Page,
    menu: Option<menu::Menu>,
    selected: Option<PathBuf>,
    filter: Option<Kind>,
    collection: Collection,
    editor: Option<properties::Editor>,
    environment: environment::EnvironmentView,
    storage: storage::StorageView,
    search: Entity<InputState>,
    query: search::Query,
    focus: FocusHandle,
    notice: Option<String>,
    colors: Palette,
    scroll: ScrollHandle,
    reveal: inventory::Reveal,
    scan: Option<Task<()>>,
    project_dir: Option<PathBuf>,
    project_message: Option<String>,
    project_busy: bool,
    catalog: catalog::Catalog,
    settings: settings::Settings,
    updates: updates::Updates,
}

impl Manager {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let settings = settings::Settings::load();
        let manager = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            manager
                .upgrade()
                .is_none_or(|entity| !entity.read(cx).updates.restarting())
        });
        cx.on_next_frame(window, |_, _, cx| {
            let result = cx.background_spawn(async { java_manager_packages::manager_started() });
            cx.spawn(async move |this, cx| {
                if let Some(outcome) = result.await
                    && let Some(entity) = this.upgrade()
                {
                    entity.update(cx, |state, cx| {
                        if let Err(reason) = outcome {
                            state.updates.reverted = Some(reason);
                            state.page = Page::Updates;
                        } else {
                            state.notice = Some(text::manager_updated(env!("CARGO_PKG_VERSION")));
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
        });
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(text::search_java()));
        cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.query = search::Query::new(&this.search.read(cx).value(), this.query.regex());
                this.menu = None;
                this.notice = None;
                this.reveal.reset();
                cx.notify();
            }
        })
        .detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut manager = Self {
            data: None,
            page: Page::Inventory,
            before_about: Page::Inventory,
            about: about::About::default(),
            menu: None,
            selected: None,
            filter: settings.filter(),
            collection: Collection::Main,
            editor: None,
            environment: environment::EnvironmentView::default(),
            storage: storage::StorageView::default(),
            search,
            query: search::Query::default(),
            focus,
            notice: settings.warning(),
            colors: Palette::DARK,
            scroll: ScrollHandle::new(),
            reveal: inventory::Reveal::default(),
            scan: None,
            project_dir: None,
            project_message: None,
            project_busy: false,
            catalog: catalog::Catalog::new(settings.catalog()),
            settings,
            updates: updates::Updates::default(),
        };
        manager.apply_appearance(window, cx);
        manager.refresh(cx);
        manager
    }

    fn refresh_after_write(&mut self, cx: &mut Context<'_, Self>) {
        // Drop the pending GPUI task before it can publish a pre-install snapshot.
        self.scan = None;
        self.refresh(cx);
    }

    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        if self.scan.is_some() {
            return;
        }
        self.reveal.reset();
        self.refresh_updates(cx);
        let folders = self.settings.folders().to_vec();
        let job = cx.background_spawn(async move { Snapshot::read(&folders) });
        self.scan = Some(cx.spawn(async move |this, cx| {
            let snapshot = job.await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |manager, cx| {
                    manager.menu = None;
                    manager.data = Some(snapshot);
                    manager.reveal.reset();
                    manager.scan = None;
                    if manager.settings.take_startup_check() {
                        manager.check_updates(cx);
                    }
                    cx.notify();
                });
            }
        }));
        cx.notify();
    }

    fn snapshot(&self) -> Option<&Snapshot> {
        self.data.as_ref()?.as_ref().ok()
    }

    fn managed(&self, home: &Path) -> bool {
        self.snapshot().is_some_and(|s| s.managed.contains(home))
    }

    fn profile(&self, home: &Path) -> Option<&settings::Profile> {
        self.settings.profile(self.snapshot()?.keys.get(home)?)
    }

    fn visible(&self, _cx: &App) -> Vec<&Installation> {
        let mut items: Vec<_> = self
            .snapshot()
            .into_iter()
            .flat_map(|s| &s.inventory.installations)
            .filter(|i| self.filter.as_ref().is_none_or(|k| *k == i.kind))
            .filter(|i| {
                let profile = self.profile(&i.home);
                let hidden = profile.is_some_and(|p| p.hidden);
                let show = match self.collection {
                    Collection::Main => !hidden,
                    Collection::Hidden => hidden,
                    Collection::Favorites => !hidden && profile.is_some_and(|p| p.favorite),
                };
                show && self.query.matches(i, profile)
            })
            .collect();
        match self.settings.order() {
            settings::Order::Active => (),
            settings::Order::Favorite => {
                items.sort_by_key(|i| !self.profile(&i.home).is_some_and(|p| p.favorite));
            }
            settings::Order::Vendor => {
                items.sort_by_cached_key(|i| inventory::vendor(i).to_lowercase());
            }
        }
        items
    }

    fn current<'a>(&self, items: &[&'a Installation]) -> Option<&'a Installation> {
        let find = |target: Option<&Path>| {
            items
                .iter()
                .copied()
                .find(|i| Some(i.home.as_path()) == target)
        };
        find(self.selected.as_deref())
            .or_else(|| find(self.snapshot()?.active.as_deref()))
            .or_else(|| items.first().copied())
    }
}
impl super::Desktop {
    pub(super) fn build(
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<impl gpui_kit::Render + use<>> {
        cx.new(|cx| Manager::new(window, cx))
    }

    pub(super) fn recovery(
        error: &io::Error,
        cx: &mut App,
    ) -> Entity<impl gpui_kit::Render + use<>> {
        struct Recovery(String);
        impl gpui_kit::Render for Recovery {
            fn render(
                &mut self,
                _: &mut Window,
                _: &mut Context<'_, Self>,
            ) -> impl gpui_kit::IntoElement {
                use gpui_kit::{ParentElement as _, Styled as _, div, px, rgb};
                let p = Palette::DARK;
                style::column()
                    .size_full()
                    .bg(rgb(p.bg))
                    .text_color(rgb(p.fg))
                    .p(px(28.))
                    .gap(px(16.))
                    .child(div().text_size(px(22.)).child("Java Version Manager"))
                    .child(
                        div()
                            .text_color(rgb(p.warn))
                            .child(text::manager_recovery()),
                    )
                    .child(self.0.clone())
            }
        }
        drop(settings::Settings::load());
        cx.new(|_| Recovery(error.to_string()))
    }
}
