use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::test::{TestAppContextExt, TestQueryExt, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Entity, Focusable, IntoElement,
    ParentElement, Render, ScrollDelta, Styled, TestAppContext, Window, WindowBounds,
    WindowOptions, div, point, prelude::FluentBuilder, px, size,
};
use serde_json::json;
use std::time::Duration;

use super::{Collection, CollectionChanged, RecordView};

struct Panes {
    records: Entity<RecordView>,
    show_list: bool,
    changes: usize,
}

impl Render for Panes {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let detail = self.records.update(cx, |view, cx| view.detail(window, cx));
        h_flex()
            .size_full()
            .when(self.show_list, |panes| {
                panes.child(
                    v_flex()
                        .h_full()
                        .w(px(128.))
                        .flex_shrink_0()
                        .child(self.records.clone()),
                )
            })
            .child(div().h_full().min_w_0().flex_1().child(detail))
    }
}

struct Fixture {
    window: AnyWindowHandle,
    panes: Entity<Panes>,
    records: Entity<RecordView>,
}

impl Fixture {
    fn open(collection: Collection, cx: &mut TestAppContext) -> Self {
        let (window, panes) = cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(true);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Default::default(),
                        size: size(px(480.), px(500.)),
                    })),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let records = cx.new(|cx| RecordView::new(collection, window, cx));
                    records.focus_handle(cx).focus(window, cx);
                    cx.new(|cx| {
                        cx.subscribe(
                            &records,
                            |panes: &mut Panes, _, _: &CollectionChanged, cx| {
                                panes.changes += 1;
                                cx.notify();
                            },
                        )
                        .detach();
                        Panes {
                            records,
                            show_list: true,
                            changes: 0,
                        }
                    })
                },
            )
            .unwrap()
        });
        let records = panes.read_with(cx, |panes, _| panes.records.clone());
        cx.run_until_parked();
        Self {
            window,
            panes,
            records,
        }
    }

    fn step<T>(&self, cx: &mut TestAppContext, f: impl FnOnce(&mut Window, &mut App) -> T) -> T {
        let result = cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                f(window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        result
    }

    fn press(&self, key: &str, cx: &mut TestAppContext) {
        self.step(cx, |window, cx| window.press(key, cx));
    }

    fn edit(&self, cx: &mut TestAppContext) {
        self.step(cx, |window, cx| {
            self.records
                .update(cx, |view, cx| view.edit_record(window, cx))
        });
    }

    fn tab_to(&self, label: &str, cx: &mut TestAppContext) {
        for _ in 0..8 {
            if self.step(cx, |window, _| {
                window.find_by_label(label).focused() == Some(true)
            }) {
                return;
            }
            self.press("tab", cx);
        }
        panic!("Tab never reached {label:?}");
    }

    fn state(&self, cx: &TestAppContext) -> (serde_json::Value, usize) {
        self.panes.read_with(cx, |panes, cx| {
            (
                serde_json::to_value(panes.records.read(cx).collection()).unwrap(),
                panes.changes,
            )
        })
    }
}

#[gpui_kit::test]
async fn keyboard_creates_a_multiline_note_and_returns_to_the_opener(cx: &mut TestAppContext) {
    let empty = json!({"records": [], "selected": null});
    let app = Fixture::open(serde_json::from_value(empty.clone()).unwrap(), cx);
    app.step(cx, |window, cx| {
        assert_eq!(
            window.find("record-empty-heading").value(),
            Some("No records yet")
        );
        assert!(app.records.focus_handle(cx).is_focused(window));
        app.records
            .update(cx, |view, cx| view.new_record(window, cx));
    });
    app.step(cx, |window, _| {
        assert_eq!(window.find("record-title").focused(), Some(true))
    });
    app.press("secondary-enter", cx);
    app.step(cx, |window, cx| {
        assert_eq!(
            window.find("record-error").value(),
            Some("Enter a title on one line.")
        );
        window.input("Field log", cx);
    });
    app.tab_to("Note text", cx);
    app.step(cx, |window, cx| window.input("At the inlet", cx));
    app.press("enter", cx);
    app.step(cx, |window, cx| window.input("High tide", cx));
    assert_eq!(app.state(cx), (empty, 0));
    app.tab_to("Save", cx);
    app.press("space", cx);
    app.step(cx, |window, _| assert!(window.try_find("dialog").is_none()));
    cx.wait_for(app.window, Duration::from_secs(1), |window, cx| {
        app.records.focus_handle(cx).is_focused(window)
    })
    .await;
    app.step(cx, |window, cx| {
        assert!(app.records.focus_handle(cx).is_focused(window));
        assert_eq!(window.find("record-heading").value(), Some("Field log"));
    });
    assert_eq!(
        app.state(cx),
        (
            json!({
                "selected": 1,
                "records": [{"id":1, "title":"Field log", "kind":"note", "value":"At the inlet\nHigh tide"}]
            }),
            1
        )
    );
}

#[gpui_kit::test]
fn invalid_url_edit_can_be_canceled_then_saved_by_id(cx: &mut TestAppContext) {
    let initial = json!({
        "records": [{"id": 81, "title": "Harbor", "kind": "note", "value": "Keep this draft."}],
        "selected": 81
    });
    let app = Fixture::open(serde_json::from_value(initial.clone()).unwrap(), cx);
    app.edit(cx);
    app.tab_to("URL", cx);
    app.press("space", cx);
    app.tab_to("Web address", cx);
    app.step(cx, |window, cx| window.input("file:///not-a-web-link", cx));
    app.press("secondary-enter", cx);
    app.step(cx, |window, _| {
        assert_eq!(window.find("record-url").focused(), Some(true));
        assert_eq!(
            window.find("record-error").value(),
            Some("Enter a full http:// or https:// address with a host.")
        );
    });
    app.press("escape", cx);
    app.step(cx, |window, cx| {
        assert!(window.try_find("dialog").is_none());
        assert!(app.records.focus_handle(cx).is_focused(window));
    });
    assert_eq!(app.state(cx), (initial, 0));

    app.edit(cx);
    app.step(cx, |window, _| {
        assert_eq!(
            window.find_by_label("Note text").value(),
            Some("Keep this draft.")
        );
        assert_eq!(window.find("record-title").value(), Some("Harbor"));
    });
    app.tab_to("URL", cx);
    app.press("space", cx);
    app.tab_to("Web address", cx);
    app.step(cx, |window, cx| {
        window.input("HTTPS://EXAMPLE.ORG/harbor", cx);
        window.click("record-save", cx);
    });
    let saved = json!({
        "records": [{"id": 81, "title": "Harbor", "kind": "url", "value": "https://example.org/harbor"}],
        "selected": 81
    });
    assert_eq!(app.state(cx), (saved.clone(), 1));
    app.edit(cx);
    app.press("secondary-enter", cx);
    assert_eq!(app.state(cx), (saved, 1));
    app.step(cx, |window, cx| {
        window.click(("open-record-url", 81_u64), cx)
    });
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.org/harbor")
    );
}

#[gpui_kit::test]
fn virtual_list_keeps_selection_and_manual_scroll_when_remounted(cx: &mut TestAppContext) {
    let records = (0..160_u64)
        .map(|row| {
            json!({
                "id": 1000 - row,
                "title": format!("Log entry {row} with a long title for the narrow sidebar"),
                "kind": "note",
                "value": format!("Observation {row}")
            })
        })
        .collect::<Vec<_>>();
    let app = Fixture::open(
        serde_json::from_value(json!({"records": records, "selected": 880})).unwrap(),
        cx,
    );
    app.step(cx, |window, _| {
        assert!(window.find(("record", 880_u64)).visible());
        assert!(window.try_find(("record", 1000_u64)).is_none());
        assert_eq!(
            window.find("record-heading").value(),
            Some("Log entry 120 with a long title for the narrow sidebar")
        );
    });
    app.press("down", cx);
    assert_eq!(app.state(cx).0["selected"], 879);
    app.step(cx, |window, cx| {
        window.scroll(
            ("record", 879_u64),
            ScrollDelta::Pixels(point(px(0.), px(8000.))),
            cx,
        );
    });
    app.step(cx, |window, cx| {
        assert!(window.find(("record", 1000_u64)).visible());
        assert!(window.try_find(("record", 879_u64)).is_none());
        app.panes.update(cx, |panes, cx| {
            panes.show_list = false;
            cx.notify();
        });
    });
    app.step(cx, |window, cx| {
        assert!(window.try_find(("record", 1000_u64)).is_none());
        app.panes.update(cx, |panes, cx| {
            panes.show_list = true;
            cx.notify();
        });
    });
    app.step(cx, |window, cx| {
        assert!(window.find(("record", 1000_u64)).visible());
        assert!(window.try_find(("record", 879_u64)).is_none());
        window.click(("record", 999_u64), cx);
    });
    app.step(cx, |window, cx| {
        assert_eq!(
            window.find("record-heading").value(),
            Some("Log entry 1 with a long title for the narrow sidebar")
        );
        assert!(app.records.focus_handle(cx).is_focused(window));
    });
    let (saved, changes) = app.state(cx);
    assert_eq!(saved["selected"], 999);
    assert_eq!(changes, 2);
}

#[test]
fn restoring_rejects_ambiguous_ids_dangling_selection_and_non_web_urls() {
    let note = json!({"id": 9, "title": "Port", "kind": "note", "value": "North pier"});
    for invalid in [
        json!({"records": [note, note], "selected": 9}),
        json!({"records": [note], "selected": 1}),
    ] {
        assert!(serde_json::from_value::<Collection>(invalid).is_err());
    }
    for invalid in [
        "file:///notes",
        "ftp://example.org",
        "https://",
        "example.org",
        "https:///no-host",
        "http://two hosts",
        "http://example.org:bad",
    ] {
        let record = json!({"id":9, "title":"Port", "kind":"url", "value":invalid});
        assert!(
            serde_json::from_value::<Collection>(json!({"records": [record], "selected":9}))
                .is_err(),
            "{invalid}"
        );
    }
    let record = json!({"id":9, "title":"Port", "kind":"url", "value":"http://LOCALHOST:8000/piers?q=north#map"});
    let collection: Collection =
        serde_json::from_value(json!({"records": [record], "selected":9})).unwrap();
    assert_eq!(
        serde_json::to_value(collection).unwrap()["records"][0]["value"],
        "http://localhost:8000/piers?q=north#map"
    );
}
