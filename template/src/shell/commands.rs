use std::cell::Cell;

use gpui_kit::component::{
    WindowExt as _,
    command::{Command, CommandItem, CommandState},
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, KeyBinding, Menu, MenuItem,
    ParentElement as _, SharedString, Window, div, px,
};

use super::Workspace;

#[derive(Clone, Copy, Debug, PartialEq, gpui_kit::Action)]
#[action(namespace = workspace, no_json)]
pub(super) enum CommandId {
    Palette,
    New,
    Edit,
    ToggleLeft,
    ToggleRight,
    FocusLeft,
    FocusRight,
    NarrowLeft,
    WidenLeft,
    NarrowRight,
    WidenRight,
    Settings,
    Reload,
}

use CommandId::*;

const COMMANDS: &[(CommandId, &str, &str)] = &[
    (Palette, "Show commands", "secondary-k"),
    (New, "New record", "secondary-n"),
    (Edit, "Edit selected record", "secondary-e"),
    (ToggleLeft, "Toggle collection panel", "secondary-b"),
    (ToggleRight, "Toggle agent panel", "secondary-shift-b"),
    (FocusLeft, "Focus collection", "secondary-1"),
    (FocusRight, "Focus chat composer", "secondary-2"),
    (NarrowLeft, "Narrow collection panel", "secondary-alt-["),
    (WidenLeft, "Widen collection panel", "secondary-alt-]"),
    (NarrowRight, "Narrow agent panel", "secondary-alt-,"),
    (WidenRight, "Widen agent panel", "secondary-alt-."),
    (Settings, "Open settings", "secondary-,"),
    (Reload, "Reload settings and theme", "secondary-shift-r"),
];

gpui_kit::actions!(workspace, [Quit]);

pub(crate) fn install(title: SharedString, cx: &mut App) -> anyhow::Result<()> {
    let bindings = COMMANDS
        .iter()
        .map(|(id, _, key)| KeyBinding::load(key, Box::new(*id), None, false, None, cx))
        .chain(std::iter::once_with(|| {
            KeyBinding::load("secondary-q", Box::new(Quit), None, false, None, cx)
        }))
        .collect::<Result<Vec<_>, _>>()?;
    cx.bind_keys(bindings);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.set_menus([
        Menu::new(title).items([
            MenuItem::action("Settings...", Settings),
            MenuItem::action("Quit", Quit),
        ]),
        Menu::new("Workspace").items(
            COMMANDS
                .iter()
                .map(|(id, label, _)| MenuItem::action(*label, *id)),
        ),
    ]);
    Ok(())
}

pub(super) fn open_palette(window: &mut Window, cx: &mut Context<Workspace>) {
    let owner = cx.weak_entity();
    let state: Entity<CommandState> = cx.new(|cx| CommandState::new(window, cx));
    let initial = Cell::new(true);
    window.open_dialog(cx, move |dialog, window, cx| {
        if initial.replace(false) {
            state.update(cx, |state, cx| state.focus(window, cx));
        }
        let owner = owner.clone();
        dialog.title("Commands").w(px(460.)).child(
            div()
                .on_action(move |id: &CommandId, window, cx| {
                    window.close_dialog(cx);
                    if let Some(owner) = owner.upgrade() {
                        owner.update(cx, |view, cx| view.execute(*id, window, cx));
                    }
                })
                .child(
                    Command::new(&state).placeholder("Find a command...").items(
                        COMMANDS.iter().filter(|(id, _, _)| *id != Palette).map(
                            |(id, label, _)| CommandItem::new().label(*label).action(Box::new(*id)),
                        ),
                    ),
                ),
        )
    });
}
