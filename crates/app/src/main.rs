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
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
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
            let window = gpui_kit::open_window(options, cx, Desktop::build);
            cx.spawn(async move |cx| {
                if let Err(error) = window.await {
                    eprintln!("{}", text::window_error(error));
                    cx.update(|app| app.quit());
                }
            })
            .detach();
        });
}
