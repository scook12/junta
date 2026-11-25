mod messages;
mod model;
#[cfg(test)]
mod tests;

pub use model::{
    ChatProvider, ChatRequest, ProviderEvent, RequestId, RunStatus, TaskItem, Transcript, Turn,
};

use futures::StreamExt as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    Render, Subscription, Task, Window,
    component::{
        ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{InputEvent, Textarea, TextareaState},
        label::Label,
        message_scroller::{MessageScroller, MessageScrollerState},
        v_flex,
    },
    prelude::*,
};

#[derive(Clone, Copy, Debug)]
pub struct TranscriptChanged;

pub struct ChatView {
    transcript: Transcript,
    user_on_right: bool,
    provider: Box<dyn ChatProvider>,
    composer: Entity<TextareaState>,
    scroller: Entity<MessageScrollerState>,
    reader: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<TranscriptChanged> for ChatView {}

impl ChatView {
    pub fn with_provider(
        mut transcript: Transcript,
        user_on_right: bool,
        provider: impl ChatProvider + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        if transcript
            .turns()
            .iter()
            .any(|turn| turn.status.is_active())
        {
            transcript.recover_interrupted();
            cx.defer_in(window, |_, _, cx| cx.emit(TranscriptChanged));
        }
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Write a message…")
                .auto_grow(2, 5)
                .submit_on_enter(true)
        });
        let scroller = cx.new(|cx| MessageScrollerState::new(transcript.turns().len(), cx));
        let subscriptions = [
            cx.subscribe_in(
                &composer,
                window,
                |this, _, event, window, cx| match event {
                    InputEvent::PressEnter { shift: false, .. } => this.send(window, cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                },
            ),
            cx.observe(&scroller, |_, _, cx| cx.notify()),
        ];
        Self {
            transcript,
            user_on_right,
            provider: Box::new(provider),
            composer,
            scroller,
            reader: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn transcript(&self) -> &Transcript {
        &self.transcript
    }

    pub fn set_user_on_right(&mut self, value: bool, cx: &mut Context<Self>) {
        if self.user_on_right != value {
            self.user_on_right = value;
            self.scroller.update(cx, |state, cx| state.remeasure(cx));
            cx.notify();
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = self.composer.read(cx).value().to_string();
        let Some(request) = self.transcript.begin(prompt) else {
            return;
        };
        self.composer
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.focus_handle(cx).focus(window, cx);
        self.scroller.update(cx, |state, cx| {
            state.append(1, cx);
            state.scroll_to_end(cx);
        });
        cx.emit(TranscriptChanged);
        cx.notify();

        let id = request.id;
        let mut events = self.provider.start(request);
        self.reader = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if !this
                    .update(cx, |view, cx| view.receive(id, event, cx))
                    .unwrap_or(false)
                {
                    return;
                }
            }
            let _ = this.update(cx, |view, cx| {
                view.receive(
                    id,
                    ProviderEvent::Failed("The response ended without a result.".into()),
                    cx,
                )
            });
        }));
    }

    fn receive(&mut self, id: RequestId, event: ProviderEvent, cx: &mut Context<Self>) -> bool {
        if self.transcript.apply(id, event) {
            let end = self.transcript.turns().len();
            self.scroller
                .update(cx, |state, cx| state.remeasure_items(end - 1..end, cx));
            cx.emit(TranscriptChanged);
            cx.notify();
        }
        self.transcript.active_request() == Some(id)
    }

    fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.transcript.active_request() {
            self.receive(id, ProviderEvent::Canceled, cx);
            self.reader = None;
            self.focus_handle(cx).focus(window, cx);
        }
    }
}

impl Focusable for ChatView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.composer.focus_handle(cx)
    }
}

impl Render for ChatView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.transcript.active_request().is_some();
        let button = if active {
            Button::new("chat-stop")
                .outline()
                .label("Stop")
                .accessibility_label("Stop response")
                .on_click(cx.listener(|this, _, window, cx| this.stop(window, cx)))
        } else {
            Button::new("chat-send")
                .primary()
                .label("Send")
                .disabled(self.composer.read(cx).value().trim().is_empty())
                .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
        };

        let messages = if self.transcript.turns().is_empty() {
            v_flex()
                .flex_1()
                .min_h_0()
                .justify_center()
                .px_4()
                .gap_1()
                .child(Label::new("Start a conversation").font_medium())
                .child(
                    Label::new("Write or paste a message below.")
                        .text_sm()
                        .text_color(cx.theme().muted_foreground),
                )
                .into_any_element()
        } else {
            let view = cx.entity();
            MessageScroller::new(
                "chat-history",
                self.scroller.clone(),
                move |index, _, cx| {
                    let chat = view.read(cx);
                    messages::turn_row(
                        index,
                        &chat.transcript.turns()[index],
                        chat.user_on_right,
                        cx,
                    )
                },
            )
            .flex_1()
            .min_h_0()
            .into_any_element()
        };

        v_flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .bg(cx.theme().background)
            .child(
                h_flex()
                    .flex_none()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(Label::new("Chat").font_semibold())
                    .child(
                        Label::new(self.provider.name().to_owned())
                            .text_xs()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )
            .child(messages)
            .child(
                v_flex()
                    .flex_none()
                    .min_w_0()
                    .gap_2()
                    .p_3()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(Textarea::new(&self.composer).aria_label("Chat message"))
                    .child(
                        h_flex()
                            .justify_between()
                            .gap_2()
                            .child(
                                Label::new("Shift+Enter for a new line")
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(button.small()),
                    ),
            )
    }
}
