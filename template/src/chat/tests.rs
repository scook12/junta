use futures::{
    StreamExt as _,
    channel::mpsc::{self, UnboundedSender},
    stream::BoxStream,
};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, ClipboardItem, Entity, Focusable as _, Role,
    TestAppContext, WindowBounds, WindowOptions, point, px, size,
    test::{TestQueryExt as _, TestWindowExt as _},
};

use super::{
    ChatProvider, ChatRequest, ChatView, ProviderEvent, RunStatus, TaskItem, Transcript,
    TranscriptChanged,
};

fn item(label: &str, done: bool) -> TaskItem {
    TaskItem {
        label: label.into(),
        done,
    }
}

#[test]
fn only_the_current_request_can_update_the_transcript() {
    let mut transcript = Transcript::default();
    assert!(transcript.begin(" \n ".into()).is_none());
    let first = transcript.begin("  fn main() {}\n".into()).unwrap().id;
    assert!(transcript.begin("second".into()).is_none());
    assert_eq!(transcript.turns()[0].status, RunStatus::Waiting);
    assert_eq!(transcript.turns()[0].progress(), None);

    transcript.apply(first, ProviderEvent::TextDelta("part".into()));
    transcript.apply(first, ProviderEvent::Canceled);
    let second = transcript.begin("second".into()).unwrap().id;
    assert_ne!(first, second);
    assert!(!transcript.apply(first, ProviderEvent::TextDelta("late".into())));
    assert!(!transcript.apply(first, ProviderEvent::Complete));
    assert_eq!(transcript.turns()[0].prompt, "  fn main() {}\n");
    assert_eq!(transcript.turns()[0].reply, "part");
    assert_eq!(transcript.turns()[0].status, RunStatus::Canceled);
    assert_eq!(transcript.turns()[1].status, RunStatus::Waiting);

    let list = vec![item("One", false), item("Two", true), item("Three", true)];
    assert!(transcript.apply(second, ProviderEvent::Tasks(list.clone())));
    assert_eq!(transcript.turns()[1].progress(), Some((2, 3)));
    assert!(!transcript.apply(second, ProviderEvent::Tasks(list)));
    transcript.apply(second, ProviderEvent::TextDelta("partial".into()));
    transcript.apply(second, ProviderEvent::Failed("out of memory".into()));
    assert!(!transcript.apply(second, ProviderEvent::Complete));
    assert_eq!(transcript.turns()[1].reply, "partial");
    assert_eq!(
        transcript.turns()[1].status,
        RunStatus::Failed("out of memory".into())
    );
}

#[test]
fn restoring_a_partial_reply_retains_its_text_and_checklist_without_replaying_it() {
    let mut transcript = Transcript::default();
    let finished = transcript.begin("old".into()).unwrap().id;
    transcript.apply(finished, ProviderEvent::TextDelta("done".into()));
    transcript.apply(finished, ProviderEvent::Complete);
    let active = transcript.begin("new".into()).unwrap().id;
    transcript.apply(
        active,
        ProviderEvent::Tasks(vec![item("First", true), item("Next", false)]),
    );
    transcript.apply(active, ProviderEvent::TextDelta("  let note = ".into()));

    let saved = serde_json::to_string(&transcript).unwrap();
    let mut restored: Transcript = serde_json::from_str(&saved).unwrap();
    restored.recover_interrupted();
    restored.recover_interrupted();
    assert_eq!(restored.active_request(), None);
    assert_eq!(restored.turns()[0].status, RunStatus::Complete);
    assert_eq!(restored.turns()[1].reply, "  let note = ");
    assert_eq!(
        restored.turns()[1].tasks,
        [item("First", true), item("Next", false)]
    );
    assert_eq!(restored.turns()[1].status, RunStatus::Interrupted);
    assert!(!restored.apply(active, ProviderEvent::Complete));
}

struct ControlledProvider(UnboundedSender<(ChatRequest, UnboundedSender<ProviderEvent>)>);

impl ChatProvider for ControlledProvider {
    fn name(&self) -> &str {
        "Test provider"
    }

    fn start(&self, request: ChatRequest) -> BoxStream<'static, ProviderEvent> {
        let (tx, rx) = mpsc::unbounded();
        self.0.unbounded_send((request, tx)).unwrap();
        rx.boxed()
    }
}

fn open_chat(
    transcript: Transcript,
    provider: ControlledProvider,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<ChatView>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(360.), px(720.)),
                ))),
                ..Default::default()
            },
            cx,
            |window, cx| {
                cx.new(|cx| ChatView::with_provider(transcript, true, provider, window, cx))
            },
        )
        .unwrap()
    })
}

#[gpui_kit::test]
fn composer_stream_and_stop_use_the_production_view(cx: &mut TestAppContext) {
    let (tx, mut requests) = mpsc::unbounded();
    let (handle, view) = open_chat(Transcript::default(), ControlledProvider(tx), cx);
    let mut changes = cx.events::<TranscriptChanged, _>(&view);
    cx.update_window(handle, |_, window, cx| {
        view.focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Chat message").focused(), Some(true));
        assert_eq!(window.find("chat-send").disabled(), Some(true));
        window.input("first", cx);
        window.press("shift-enter", cx);
        window.input("  second", cx);
        assert_eq!(
            window.find_by_label("Chat message").value(),
            Some("first\n  second")
        );
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let (first, stream) = requests.try_recv().unwrap();
    assert_eq!(first.prompt, "first\n  second");
    assert!(changes.try_recv().is_ok());
    assert!(
        changes.try_recv().is_err(),
        "editing a draft must not save the transcript"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(("run-status", 0usize)).value(),
            Some("Waiting for a reply…")
        );
        assert!(window.try_find(("task-progress", 0usize)).is_none());
    })
    .unwrap();

    stream
        .unbounded_send(ProviderEvent::TextDelta("Look ".into()))
        .unwrap();
    stream
        .unbounded_send(ProviderEvent::TextDelta("here".into()))
        .unwrap();
    stream
        .unbounded_send(ProviderEvent::Tasks(vec![
            item("Read", true),
            item("Write", false),
        ]))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(std::iter::from_fn(|| changes.try_recv().ok()).count(), 3);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let user = window.find(("prompt", 0usize));
        let reply = window.find(("reply", 0usize));
        assert_eq!(reply.value(), Some("Look here"));
        assert!(
            user.bounds().left() > reply.bounds().left(),
            "user text belongs on the right"
        );
        let progress = window.find(("task-progress", 0usize));
        assert_eq!(progress.role(), Some(Role::ProgressIndicator));
        assert_eq!(progress.label(), Some("1 of 2 tasks complete"));
        assert_eq!(
            window.find(("task-count", 0usize)).value(),
            Some("1 of 2 tasks complete")
        );
        view.update(cx, |view, cx| view.set_user_on_right(false, cx));
        window.render_frame(cx);
        assert!(
            window.find(("prompt", 0usize)).bounds().left()
                < window.find(("reply", 0usize)).bounds().left()
        );
        window.input("next draft", cx);
        window.press("tab", cx);
        assert_eq!(window.find("chat-stop").focused(), Some(true));
        window.press("space", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(std::iter::from_fn(|| changes.try_recv().ok()).count(), 1);
    assert!(
        stream.unbounded_send(ProviderEvent::Complete).is_err(),
        "stop drops the provider stream"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(("run-status", 0usize)).value(),
            Some("Canceled")
        );
        assert_eq!(
            window.find_by_label("Chat message").value(),
            Some("next draft")
        );
        window.click("chat-send", cx);
    })
    .unwrap();
    let (next, stream) = requests.try_recv().unwrap();
    assert_ne!(next.id, first.id);
    assert_eq!(next.prompt, "next draft");
    stream
        .unbounded_send(ProviderEvent::TextDelta("Saved.".into()))
        .unwrap();
    stream.unbounded_send(ProviderEvent::Complete).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(("run-status", 1usize)).value(),
            Some("Complete")
        );
        assert_eq!(window.find(("reply", 1usize)).value(), Some("Saved."));
        assert_eq!(view.read(cx).transcript().turns()[0].reply, "Look here");
    })
    .unwrap();
}

#[gpui_kit::test]
fn restored_messages_wrap_and_copy_without_restarting_the_provider(cx: &mut TestAppContext) {
    const PROMPT: &str = "How should I name this variable whose identifier extends beyond the width of a narrow chat panel?";
    const CODE: &str = "    fn main() {\n        let a_very_long_unbroken_identifier_that_extends_past_the_edge_of_the_bubble = 42;\n    }";
    let mut saved = Transcript::default();
    let run = saved.begin(PROMPT.into()).unwrap().id;
    saved.apply(run, ProviderEvent::TextDelta(CODE.into()));

    let (tx, mut requests) = mpsc::unbounded();
    let (handle, _) = open_chat(saved, ControlledProvider(tx), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(("run-status", 0usize)).value(),
            Some("Interrupted on restart")
        );
        for (id, source) in [("prompt", PROMPT), ("reply", CODE)] {
            let bounds = window.find((id, 0usize)).bounds();
            assert!(bounds.size.height > px(35.), "wrapped {id}: {bounds:?}");
            assert!(
                bounds.left() >= px(0.) && bounds.right() <= px(360.),
                "{bounds:?}"
            );
            cx.write_to_clipboard(ClipboardItem::new_string("not copied".into()));
            window.drag(
                point(bounds.left() + px(1.), bounds.top() + px(8.)),
                point(bounds.right() - px(1.), bounds.bottom() - px(8.)),
                cx,
            );
            assert_eq!(
                gpui_kit::base::TextSelection::selected_text(window, cx),
                source,
                "{id} at {bounds:?}"
            );
            window.press(
                if cfg!(target_os = "macos") {
                    "cmd-c"
                } else {
                    "ctrl-c"
                },
                cx,
            );
            assert_eq!(
                cx.read_from_clipboard()
                    .and_then(|item| item.text())
                    .as_deref(),
                Some(source)
            );
        }
    })
    .unwrap();
    assert!(requests.try_recv().is_err());
}

#[gpui_kit::test]
fn a_provider_that_closes_early_leaves_a_visible_failure(cx: &mut TestAppContext) {
    let (tx, mut requests) = mpsc::unbounded();
    let (handle, view) = open_chat(Transcript::default(), ControlledProvider(tx), cx);
    cx.update_window(handle, |_, window, cx| {
        view.focus_handle(cx).focus(window, cx);
        window.input("hello", cx);
        window.press("enter", cx);
    })
    .unwrap();
    let (_, stream) = requests.try_recv().unwrap();
    stream
        .unbounded_send(ProviderEvent::TextDelta("partial".into()))
        .unwrap();
    drop(stream);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(("reply", 0usize)).value(), Some("partial"));
        assert_eq!(
            window.find(("run-status", 0usize)).value(),
            Some("Failed: The response ended without a result.")
        );
    })
    .unwrap();
}
