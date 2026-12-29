//! Windows Java inventory and diagnostics.
#![windows_subsystem = "windows"]
use java_manager_core::i18n::text;

mod ui;
struct Desktop;
use gpui_kit::{
    Bounds, TitlebarOptions, WindowBounds, WindowOptions,
    component::{Theme, ThemeMode, scroll::ScrollbarMode},
    px, size,
};
fn main() {
    let recovery = match java_manager_packages::apply_manager_update() {
        Ok(true) => return,
        Ok(false) => None,
        Err(error) => Some(error),
    };
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::update(cx, |theme| {
                let colors = &mut std::rc::Rc::make_mut(&mut theme.dark_theme).colors;
                colors.scrollbar_thumb = Some("#85A7A6".into());
                colors.scrollbar_thumb_hover = Some("#7AD8C1".into());
            });
            Theme::change(ThemeMode::Dark, None, cx);
            Theme::set_scrollbar_mode(ScrollbarMode::Always, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1060.), px(700.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(540.), px(520.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Java Version Manager".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            if let Some(error) = recovery {
                open(options, cx, move |_, cx| Desktop::recovery(&error, cx));
            } else {
                open(options, cx, Desktop::build);
            }
        });
}

fn open<V: gpui_kit::Render>(
    options: WindowOptions,
    cx: &mut gpui_kit::App,
    build: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::Entity<V> + 'static,
) {
    let window = gpui_kit::open_window(options, cx, build);
    cx.spawn(async move |cx| {
        if let Err(error) = window.await {
            eprintln!("{}", text::window_error(error));
            cx.update(|app| app.quit());
        }
    })
    .detach();
}
