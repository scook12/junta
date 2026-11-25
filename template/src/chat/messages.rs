use gpui_kit::{
    AnyElement, App, ClipboardItem, Div, Role, SharedString, TestSupportExt as _,
    base::{LayoutDirection, SelectableText, TextSelection},
    component::{
        ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
        bubble::{Bubble, BubbleContent, BubbleVariant},
        h_flex,
        input::Copy,
        label::Label,
        message::{Message, MessageAlignment, MessageContent, MessageFooter, MessageHeader},
        progress::Progress,
        spinner::Spinner,
        v_flex,
    },
    div,
    prelude::*,
    relative,
};

use super::{RunStatus, Turn};

pub(super) fn turn_row(index: usize, turn: &Turn, user_on_right: bool, cx: &App) -> Div {
    let (user_edge, assistant_edge) = if user_on_right != LayoutDirection::global(cx).is_rtl() {
        (MessageAlignment::End, MessageAlignment::Start)
    } else {
        (MessageAlignment::Start, MessageAlignment::End)
    };
    let order = index as u64 * 2;
    let user_bubble = Bubble::new()
        .alignment(user_edge)
        .with_variant(BubbleVariant::Secondary)
        .child(message_text(("prompt", index), order, &turn.prompt));
    let user = Message::new()
        .id(("user-message", index))
        .role(Role::ListItem)
        .alignment(user_edge)
        .header(MessageHeader::new().child("You"))
        .content(MessageContent::new().bubble(user_bubble));

    let mut assistant = Message::new()
        .id(("assistant-message", index))
        .role(Role::ListItem)
        .alignment(assistant_edge)
        .header(MessageHeader::new().child("Assistant"))
        .footer(status_footer(index, &turn.status, cx));
    if !turn.reply.is_empty() || !turn.tasks.is_empty() {
        let body = v_flex()
            .min_w_0()
            .gap_3()
            .when(!turn.reply.is_empty(), |body| {
                body.child(message_text(("reply", index), order + 1, &turn.reply))
            })
            .children(checklist(index, turn, cx));
        let bubble = Bubble::new()
            .alignment(assistant_edge)
            .with_variant(BubbleVariant::Outline)
            .max_w(relative(0.9))
            .when(!turn.tasks.is_empty(), |bubble| {
                bubble
                    .w(relative(0.9))
                    .content(BubbleContent::new().w_full())
            })
            .child(body);
        assistant = assistant.content(MessageContent::new().bubble(bubble));
    }
    v_flex().min_w_0().gap_3().child(user).child(assistant)
}

fn message_text(id: (&'static str, usize), order: u64, source: &str) -> AnyElement {
    // Keep code and URLs literal. Opening a saved transcript must not fetch external content.
    let text: SharedString = source.to_owned().into();
    div()
        .id(id)
        .focusable()
        .tab_stop(false)
        .test_support()
        .role(Role::Label)
        .aria_value(text.clone())
        .min_w_0()
        .max_w_full()
        .whitespace_normal()
        .text_left()
        .cursor_text()
        .on_action(|_: &Copy, window, cx| {
            // Kit's root Copy trims the selection. A copied line of code needs its indentation.
            let selection = TextSelection::selected_text(window, cx);
            if selection.is_empty() {
                cx.propagate();
            } else {
                cx.write_to_clipboard(ClipboardItem::new_string(selection));
            }
        })
        .child(SelectableText::new("selection", text).document_order(order))
        .into_any_element()
}

fn status_footer(index: usize, status: &RunStatus, cx: &App) -> MessageFooter {
    let label: SharedString = match status {
        RunStatus::Waiting => "Waiting for a reply…".into(),
        RunStatus::Streaming => "Responding…".into(),
        RunStatus::Complete => "Complete".into(),
        RunStatus::Canceled => "Canceled".into(),
        RunStatus::Interrupted => "Interrupted on restart".into(),
        RunStatus::Failed(reason) => format!("Failed: {reason}").into(),
    };
    let color = if matches!(status, RunStatus::Failed(_)) {
        cx.theme().danger
    } else {
        cx.theme().muted_foreground
    };
    MessageFooter::new()
        .gap_2()
        .when(*status == RunStatus::Waiting, |footer| {
            footer.child(Spinner::new().xsmall())
        })
        .child(
            Label::new(label)
                .id(("run-status", index))
                .min_w_0()
                .text_xs()
                .text_color(color),
        )
}

fn checklist(index: usize, turn: &Turn, cx: &App) -> Option<Div> {
    let (done, total) = turn.progress()?;
    let count = format!("{done} of {total} tasks complete");
    let bar = Progress::new(("task-progress", index))
        .xsmall()
        .accessibility_label(count.clone())
        .value(100.0 * done as f32 / total as f32);
    let rows = turn.tasks.iter().enumerate().map(|(i, task)| {
        let (icon, status) = if task.done {
            (IconName::Check, "Complete")
        } else {
            (IconName::Minus, "Pending")
        };
        h_flex()
            .id(("task", i))
            .role(Role::ListItem)
            .aria_label(format!("{}. {status}", task.label))
            .min_w_0()
            .gap_2()
            .child(
                Icon::new(icon)
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(div().min_w_0().text_xs().child(task.label.clone()))
    });
    Some(
        v_flex()
            .w_full()
            .min_w_0()
            .gap_1()
            .child(
                Label::new(count)
                    .id(("task-count", index))
                    .text_xs()
                    .font_medium(),
            )
            .child(bar)
            .children(rows),
    )
}
