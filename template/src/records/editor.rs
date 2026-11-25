use std::cell::Cell;

use gpui_kit::component::{
    ActiveTheme, WindowExt,
    button::{Button, ButtonVariants},
    dialog::{Cancel, Confirm, DialogFooter},
    input::{Enter, Input, InputEvent, InputState, Textarea, TextareaState},
    label::Label,
    radio::RadioGroup,
    v_flex,
};
use gpui_kit::{
    AppContext, Context, Entity, Focusable, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, Role, StatefulInteractiveElement, Styled, WeakEntity, Window, div,
    prelude::FluentBuilder, px,
};

use super::{
    RecordView,
    model::{Content, Record, RecordId, SaveError},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Note,
    Url,
}

struct Editor {
    owner: WeakEntity<RecordView>,
    target: Option<RecordId>,
    kind: Kind,
    title: Entity<InputState>,
    note: Entity<TextareaState>,
    url: Entity<InputState>,
    error: Option<SaveError>,
}

pub(super) fn open(record: Option<&Record>, window: &mut Window, cx: &mut Context<RecordView>) {
    if window.has_active_dialog(cx) {
        return;
    }
    let owner = cx.weak_entity();
    let heading = if record.is_some() {
        "Edit record"
    } else {
        "New record"
    };
    let editor = cx.new(|cx| Editor::new(owner, record, window, cx));
    let first_render = Cell::new(true);
    window.open_dialog(cx, move |dialog, window, cx| {
        if first_render.replace(false) {
            editor.read(cx).title.focus_handle(cx).focus(window, cx);
        }
        let editor = editor.clone();
        dialog
            .title(heading)
            .centered()
            .width(px(440.))
            .close_button(false)
            .overlay_closable(false)
            .child(editor.clone())
            .footer(
                DialogFooter::new()
                    .child(Button::new("record-cancel").label("Cancel").on_click(
                        |_, window, cx| {
                            window.dispatch_action(Box::new(Cancel), cx);
                        },
                    ))
                    .child(Button::new("record-save").label("Save").primary().on_click(
                        |_, window, cx| {
                            window.dispatch_action(Box::new(Confirm { secondary: false }), cx);
                        },
                    )),
            )
            .on_ok(move |_, window, cx| editor.update(cx, |editor, cx| editor.save(window, cx)))
    });
}

impl Editor {
    fn new(
        owner: WeakEntity<RecordView>,
        record: Option<&Record>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (kind, note, url) = match record.map(|record| &record.content) {
            Some(Content::Url(value)) => (Kind::Url, String::new(), value.clone()),
            Some(Content::Note(value)) => (Kind::Note, value.clone(), String::new()),
            None => (Kind::Note, String::new(), String::new()),
        };
        let title = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Record title")
                .default_value(
                    record
                        .map(|record| record.title.clone())
                        .unwrap_or_default(),
                )
        });
        let note = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 5)
                .placeholder("Write a note")
                .default_value(note)
        });
        let url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("https://example.com")
                .default_value(url)
        });
        cx.subscribe(&title, Self::clear_error_on_change).detach();
        cx.subscribe(&note, Self::clear_error_on_change).detach();
        cx.subscribe(&url, Self::clear_error_on_change).detach();
        Self {
            owner,
            target: record.map(|record| record.id),
            kind,
            title,
            note,
            url,
            error: None,
        }
    }

    fn clear_error_on_change<T: 'static>(
        &mut self,
        _: Entity<T>,
        event: &InputEvent,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, InputEvent::Change) && self.error.take().is_some() {
            cx.notify();
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(owner) = self.owner.upgrade() else {
            return true;
        };
        let title = self.title.read(cx).value().to_string();
        let content = match self.kind {
            Kind::Note => Content::Note(self.note.read(cx).value().to_string()),
            Kind::Url => Content::Url(self.url.read(cx).value().to_string()),
        };
        let result = owner.update(cx, |view, cx| {
            view.save(self.target, title, content, window, cx)
        });
        if let Err(error) = result {
            self.error = Some(error);
            match error {
                SaveError::Title => self.title.focus_handle(cx).focus(window, cx),
                SaveError::Note => self.note.focus_handle(cx).focus(window, cx),
                SaveError::Url => self.url.focus_handle(cx).focus(window, cx),
                SaveError::MissingRecord | SaveError::NoMoreIds => {}
            }
            cx.notify();
            return false;
        }
        true
    }
}

fn field(label: &'static str, control: impl IntoElement) -> impl IntoElement {
    v_flex()
        .id(label)
        .w_full()
        .min_w_0()
        .gap_1()
        .child(Label::new(label).text_sm().font_weight(FontWeight::MEDIUM))
        .child(control)
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let value = match self.kind {
            Kind::Note => field(
                "Note text",
                Textarea::new(&self.note)
                    .aria_label("Note text")
                    .h(px(108.)),
            )
            .into_any_element(),
            Kind::Url => field(
                "Web address",
                Input::new(&self.url)
                    .id("record-url")
                    .aria_label("Web address"),
            )
            .into_any_element(),
        };
        v_flex()
            .id("record-fields")
            .w_full()
            .min_w_0()
            .gap_3()
            .on_action(|action: &Enter, window, cx| {
                if action.secondary {
                    window.dispatch_action(Box::new(Confirm { secondary: true }), cx);
                } else {
                    cx.propagate();
                }
            })
            .child(field(
                "Title",
                Input::new(&self.title)
                    .id("record-title")
                    .aria_label("Title"),
            ))
            .child(field(
                "Type",
                RadioGroup::horizontal("record-kind")
                    .child("Note")
                    .child("URL")
                    .selected_index(Some(if self.kind == Kind::Note { 0 } else { 1 }))
                    .on_change(cx.listener(|this, &index, _, cx| {
                        this.kind = if index == 0 { Kind::Note } else { Kind::Url };
                        this.error = None;
                        cx.notify();
                    })),
            ))
            .child(value)
            .when_some(self.error, |form, error| {
                form.child(
                    div()
                        .id("record-error-alert")
                        .role(Role::Alert)
                        .aria_label(error.message())
                        .child(
                            Label::new(error.message())
                                .id("record-error")
                                .text_sm()
                                .text_color(cx.theme().danger),
                        ),
                )
            })
    }
}
