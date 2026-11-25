pub(crate) mod commands;
mod layout;
mod preferences;
#[cfg(test)]
mod tests;

use std::time::Duration;

use anyhow::Result;
use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    label::Label,
    notification::Notification,
    resizable::{HandleEdge, resize_handle},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Axis, Context, DragMoveEvent, Empty, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Task, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    chat::{ChatView, TranscriptChanged},
    demo::DemoProvider,
    paths::Paths,
    records::{CollectionChanged, RecordView},
    settings::{self, Settings},
    store::{Store, WorkspaceState},
};
use commands::CommandId;
pub(crate) use layout::Layout;
use layout::Side;

pub(crate) struct Workspace {
    title: SharedString,
    focus: FocusHandle,
    right_panel_focus: FocusHandle,
    records: Entity<RecordView>,
    chat: Entity<ChatView>,
    layout: Layout,
    paths: Paths,
    settings: Settings,
    store: Store,
    dirty: bool,
    pending_save: Option<Task<()>>,
}

impl Workspace {
    pub fn new(
        title: SharedString,
        paths: Paths,
        settings: Settings,
        store: Store,
        state: WorkspaceState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let records = cx.new(|cx| RecordView::new(state.records, window, cx));
        let chat = cx.new(|cx| {
            let provider = DemoProvider::new(cx.background_executor().clone());
            ChatView::with_provider(state.chat, settings.user_on_right, provider, window, cx)
        });
        cx.subscribe_in(
            &records,
            window,
            |this, _, _: &CollectionChanged, window, cx| {
                this.changed(window, cx);
            },
        )
        .detach();
        cx.subscribe_in(
            &chat,
            window,
            |this, _, _: &TranscriptChanged, window, cx| {
                this.changed(window, cx);
            },
        )
        .detach();
        cx.observe_window_bounds(window, |_, _, cx| cx.notify())
            .detach();
        cx.observe_window_appearance(window, |this, window, cx| {
            this.settings.sync_system_appearance(window, cx);
        })
        .detach();
        cx.on_app_quit(|this, cx| {
            if let Err(error) = this.flush(cx) {
                eprintln!("{error:#}");
            }
            std::future::ready(())
        })
        .detach();
        let owner = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let Some(owner) = owner.upgrade() else {
                return true;
            };
            owner.update(cx, |this, cx| match this.flush(cx) {
                Ok(()) => true,
                Err(error) => {
                    report(error, window, cx);
                    false
                }
            })
        });
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            title,
            focus,
            right_panel_focus: cx.focus_handle(),
            records,
            chat,
            layout: state.layout,
            paths,
            settings,
            store,
            dirty: false,
            pending_save: None,
        }
    }

    fn changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.dirty = true;
        cx.notify();
        if self.pending_save.is_none() {
            self.pending_save = Some(cx.spawn_in(window, async |owner, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let _ = owner.update_in(cx, |this, window, cx| {
                    this.pending_save = None;
                    if let Err(error) = this.flush(cx) {
                        report(error, window, cx);
                    }
                });
            }));
        }
    }

    fn flush(&mut self, cx: &App) -> Result<()> {
        if self.dirty {
            self.store.save(&WorkspaceState::new(
                self.layout,
                self.records.read(cx).collection().clone(),
                self.chat.read(cx).transcript().clone(),
            ))?;
            self.dirty = false;
        }
        Ok(())
    }

    fn execute(&mut self, id: CommandId, window: &mut Window, cx: &mut Context<Self>) {
        use CommandId::*;
        match id {
            Palette => commands::open_palette(window, cx),
            New => self
                .records
                .update(cx, |view, cx| view.new_record(window, cx)),
            Edit => self
                .records
                .update(cx, |view, cx| view.edit_record(window, cx)),
            ToggleLeft | ToggleRight => {
                let side = if id == ToggleLeft {
                    Side::Left
                } else {
                    Side::Right
                };
                let focus = if side == Side::Left {
                    self.records.focus_handle(cx)
                } else {
                    self.right_panel_focus.clone()
                };
                let panel = self.layout.panel_mut(side);
                panel.visible = !panel.visible;
                if !panel.visible && focus.contains_focused(window, cx) {
                    self.focus.focus(window, cx);
                }
                self.changed(window, cx);
            }
            FocusLeft | FocusRight => {
                let (panel, handle) = if id == FocusLeft {
                    (&mut self.layout.left, self.records.focus_handle(cx))
                } else {
                    (&mut self.layout.right, self.chat.focus_handle(cx))
                };
                panel.visible = true;
                self.changed(window, cx);
                handle.focus(window, cx);
            }
            NarrowLeft | WidenLeft | NarrowRight | WidenRight => {
                let side = if matches!(id, NarrowLeft | WidenLeft) {
                    Side::Left
                } else {
                    Side::Right
                };
                let step = if matches!(id, NarrowLeft | NarrowRight) {
                    -32.
                } else {
                    32.
                };
                let panel = self.layout.panel_mut(side);
                panel.visible = true;
                let width = f32::from(panel.width) + step;
                self.layout
                    .resize(side, width, window.viewport_size().width.into());
                self.changed(window, cx);
            }
            Settings => self.open_settings(window, cx),
            Reload => {
                match settings::reload(&self.paths.settings, self.paths.explicit_settings, cx) {
                    Ok(settings) => {
                        self.applied(settings, cx);
                        window.push_notification(Notification::success("Settings reloaded"), cx);
                    }
                    Err(error) => report(error, window, cx),
                }
            }
        }
    }

    fn applied(&mut self, settings: Settings, cx: &mut Context<Self>) {
        self.chat.update(cx, |view, cx| {
            view.set_user_on_right(settings.user_on_right, cx)
        });
        self.settings = settings;
        cx.notify();
    }

    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let button = |id: &'static str, label: &'static str, icon: IconName, command: CommandId| {
            Button::new(id)
                .ghost()
                .small()
                .icon(icon)
                .accessibility_label(label)
                .tooltip_with_action(label, &command, None)
                .on_click(move |_, window, cx| window.dispatch_action(Box::new(command), cx))
        };
        h_flex()
            .id("header")
            .h(px(46.))
            .flex_shrink_0()
            .px_3()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(button(
                "toggle-collection",
                "Toggle collection",
                IconName::PanelLeft,
                CommandId::ToggleLeft,
            ))
            .child(Label::new(self.title.clone()))
            .child(div().flex_1())
            .child(
                Button::new("commands")
                    .small()
                    .ghost()
                    .icon(IconName::Search)
                    .label("Commands")
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(CommandId::Palette), cx)
                    }),
            )
            .child(button(
                "settings",
                "Settings",
                IconName::Settings,
                CommandId::Settings,
            ))
            .child(button(
                "toggle-chat",
                "Toggle agent chat",
                IconName::PanelRight,
                CommandId::ToggleRight,
            ))
    }

    fn side_panel(&self, side: Side, width: f32, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (id, edge_id, edge) = match side {
            Side::Left => (
                "collection-panel",
                "collection-splitter",
                HandleEdge::Trailing,
            ),
            Side::Right => ("chat-panel", "chat-splitter", HandleEdge::Leading),
        };
        div()
            .id(id)
            .test_support()
            .relative()
            .h_full()
            .w(px(width))
            .min_w_0()
            .overflow_hidden()
            .flex_shrink_0()
            .bg(cx.theme().sidebar)
            .map(|panel| match side {
                Side::Left => panel.child(self.records.clone()),
                Side::Right => panel
                    .track_focus(&self.right_panel_focus)
                    .child(self.chat.clone()),
            })
            .child(
                resize_handle(edge_id, Axis::Horizontal)
                    .inside(edge)
                    .on_drag(side, |_, _, _, cx| cx.new(|_| Empty)),
            )
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (left, right) = self.layout.widths(window.viewport_size().width.into());
        let detail = self.records.update(cx, |view, cx| view.detail(window, cx));
        v_flex()
            .id("workspace")
            .track_focus(&self.focus)
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(
                cx.listener(|this, id: &CommandId, window, cx| this.execute(*id, window, cx)),
            )
            .child(self.header(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .on_drag_move(
                        cx.listener(|this, event: &DragMoveEvent<Side>, window, cx| {
                            let side = *event.drag(cx);
                            let width = match side {
                                Side::Left => event.event.position.x - event.bounds.left(),
                                Side::Right => event.bounds.right() - event.event.position.x,
                            };
                            this.layout
                                .resize(side, width.into(), event.bounds.size.width.into());
                            this.changed(window, cx);
                        }),
                    )
                    .when(self.layout.left.visible, |row| {
                        row.child(self.side_panel(Side::Left, left, cx))
                    })
                    .child(
                        div()
                            .id("record-detail")
                            .test_support()
                            .h_full()
                            .min_w_0()
                            .flex_1()
                            .overflow_hidden()
                            .child(detail),
                    )
                    .when(self.layout.right.visible, |row| {
                        row.child(self.side_panel(Side::Right, right, cx))
                    }),
            )
    }
}

pub(super) fn report(error: anyhow::Error, window: &mut Window, cx: &mut App) {
    eprintln!("{error:#}");
    window.push_notification(Notification::error(format!("{error:#}")), cx);
}
