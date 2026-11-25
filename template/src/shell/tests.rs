use std::{ffi::OsString, fs};

use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Point, TestAppContext, Window, WindowBounds,
    WindowOptions,
    component::{Theme, ThemeMode, dialog::ANIMATION_DURATION},
    point, px, size,
    test::{TestQueryExt as _, TestWindowExt as _},
};

use super::{Workspace, commands};
use crate::{paths::Paths, settings::Settings, store::Store};

fn open(cx: &mut TestAppContext, dir: &std::path::Path) -> AnyWindowHandle {
    let args = [OsString::from("--data-dir"), dir.as_os_str().to_owned()];
    let paths = Paths::for_app("test-desk", args.into_iter())
        .unwrap()
        .unwrap();
    let (store, state) = Store::open(dir).unwrap();
    cx.update(|cx| {
        gpui_kit::init(cx);
        commands::install("Test desk".into(), cx).unwrap();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(1120.), px(720.)),
            })),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                Workspace::new(
                    "Test desk".into(),
                    paths,
                    Settings::default(),
                    store,
                    state,
                    window,
                    cx,
                )
            })
        })
        .unwrap()
        .0
    })
}

fn drive(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    action: impl FnOnce(&mut Window, &mut App),
) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        action(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn dragging_and_toggling_a_panel_restores_its_width(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(cx, dir.path());
    for (left, panel, shortcut, button) in [
        (true, "collection-panel", "secondary-b", "toggle-collection"),
        (false, "chat-panel", "secondary-shift-b", "toggle-chat"),
    ] {
        let mut before = px(0.);
        drive(cx, app, |window, cx| {
            let bounds = window.find(panel).bounds();
            before = bounds.size.width;
            let (edge, delta) = if left {
                (bounds.right() - px(2.), px(48.))
            } else {
                (bounds.left() + px(2.), px(-48.))
            };
            let start = point(edge, bounds.center().y);
            window.drag(start, start + point(delta, px(0.)), cx);
        });
        let mut expanded = px(0.);
        drive(cx, app, |window, cx| {
            expanded = window.find(panel).bounds().size.width;
            assert!(expanded > before, "drag did not widen {panel}");
            window.press(shortcut, cx);
        });
        drive(cx, app, |window, cx| {
            assert!(window.try_find(panel).is_none());
            assert!(window.find("record-detail").visible());
            window.click(button, cx);
        });
        drive(cx, app, |window, _| {
            assert_eq!(window.find(panel).bounds().size.width, expanded);
        });
    }
}

#[gpui_kit::test]
fn filtering_the_palette_executes_the_same_panel_action_as_the_shortcut(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(cx, dir.path());
    drive(cx, app, |window, cx| window.press("secondary-k", cx));
    drive(cx, app, |window, cx| window.input("Toggle agent panel", cx));
    drive(cx, app, |window, cx| window.press("enter", cx));
    drive(cx, app, |window, cx| {
        assert!(window.try_find("chat-panel").is_none());
        assert!(window.find("collection-panel").visible());
        window.press("secondary-shift-b", cx);
    });
    drive(cx, app, |window, _| {
        assert!(window.find("chat-panel").visible())
    });
}

#[gpui_kit::test]
fn hiding_a_panel_from_its_send_button_keeps_workspace_shortcuts_and_draft(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let app = open(cx, dir.path());
    drive(cx, app, |window, cx| window.press("secondary-2", cx));
    drive(cx, app, |window, cx| window.input("Unsent draft", cx));
    drive(cx, app, |window, cx| {
        assert_eq!(
            window.find_by_label("Chat message").value(),
            Some("Unsent draft")
        );
        window.press("tab", cx);
        window.press("secondary-shift-b", cx);
    });
    drive(cx, app, |window, cx| {
        assert!(window.try_find("chat-panel").is_none());
        window.press("secondary-2", cx);
    });
    drive(cx, app, |window, _| {
        let composer = window.find_by_label("Chat message");
        assert_eq!(composer.value(), Some("Unsent draft"));
        assert_eq!(composer.focused(), Some(true));
    });
}

#[gpui_kit::test]
fn settings_dialog_save_and_reload_shortcut_change_the_live_theme(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let app = open(cx, dir.path());
    drive(cx, app, |window, cx| window.press("secondary-,", cx));
    drive(cx, app, |window, cx| {
        for target in ["Dark", "Save settings"] {
            for _ in 0..12 {
                if window.find_by_label(target).focused() == Some(true) {
                    break;
                }
                window.press("tab", cx);
            }
            assert_eq!(
                window.find_by_label(target).focused(),
                Some(true),
                "{target}"
            );
            window.press("space", cx);
        }
    });
    drive(cx, app, |_, cx| {
        assert_eq!(Theme::global(cx).mode, ThemeMode::Dark);
        let saved: toml::Table = toml::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["appearance"].as_str(), Some("dark"));
    });
    // Kit restores the opener's keyboard focus after the dialog exits.
    cx.background_executor.advance_clock(*ANIMATION_DURATION);
    fs::write(&path, "appearance = 'light'").unwrap();
    drive(cx, app, |window, cx| window.press("secondary-shift-r", cx));
    drive(cx, app, |_, cx| {
        assert_eq!(Theme::global(cx).mode, ThemeMode::Light);
    });
}
