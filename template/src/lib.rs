extern crate gpui_kit as gpui;

pub mod chat;
pub mod demo;
mod paths;
pub mod records;
pub mod settings;
mod shell;
mod store;

use std::{cell::RefCell, rc::Rc};

use anyhow::{Context as _, Result};
use gpui_kit::{
    App, AppContext as _, Bounds, SharedString, TitlebarOptions, WindowBounds, WindowOptions, px,
    size,
};
use paths::Paths;
use shell::Workspace;
use store::{Store, WorkspaceState};

pub fn run() -> Result<()> {
    let name = env!("CARGO_PKG_NAME");
    let Some(paths) = Paths::for_app(name, std::env::args_os().skip(1))? else {
        return Ok(());
    };
    let (store, state) = Store::open(&paths.data)?;
    let failure = Rc::new(RefCell::new(None));
    let startup_error = failure.clone();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            if let Err(error) = start(name.into(), paths, store, state, cx) {
                startup_error.replace(Some(error));
                cx.quit();
            }
        });
    match failure.take() {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

fn start(
    title: SharedString,
    paths: Paths,
    store: Store,
    state: WorkspaceState,
    cx: &mut App,
) -> Result<()> {
    gpui_kit::init(cx);
    settings::register_fonts(cx)?;
    let settings = settings::reload(&paths.settings, paths.explicit_settings, cx)?;
    shell::commands::install(title.clone(), cx)?;
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(title.clone()),
            ..Default::default()
        }),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1120.), px(720.)),
            cx,
        ))),
        window_min_size: Some(size(px(680.), px(430.))),
        app_id: Some(env!("CARGO_PKG_NAME").to_owned()),
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| Workspace::new(title, paths, settings, store, state, window, cx))
    })
    .context("Open the workspace window")?;
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    cx.activate(true);
    Ok(())
}
