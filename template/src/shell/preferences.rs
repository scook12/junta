use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::{Confirm, DialogClose, DialogFooter},
    input::{Input, InputState},
    label::Label,
    radio::{Radio, RadioGroup},
    switch::Switch,
    v_flex,
};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window,
    px,
};

use super::{Workspace, report};
use crate::settings::{self, Appearance, Settings};

struct Preferences {
    draft: Settings,
    ui_font: Entity<InputState>,
    mono_font: Entity<InputState>,
}

impl Workspace {
    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let owner = cx.weak_entity();
        let draft = self.settings.clone();
        let form = cx.new(|cx| Preferences {
            ui_font: cx.new(|cx| InputState::new(window, cx).default_value(draft.ui_font.clone())),
            mono_font: cx
                .new(|cx| InputState::new(window, cx).default_value(draft.mono_font.clone())),
            draft,
        });
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            let form_for_save = form.clone();
            dialog
                .title("Settings")
                .w(px(440.))
                .child(form.clone())
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(
                            Button::new("save-settings")
                                .primary()
                                .label("Save settings")
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(
                                        Box::new(Confirm { secondary: false }),
                                        cx,
                                    );
                                }),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    let Some(owner) = owner.upgrade() else {
                        return false;
                    };
                    let form = form_for_save.read(cx);
                    let mut draft = form.draft.clone();
                    draft.ui_font = form.ui_font.read(cx).value().trim().to_owned();
                    draft.mono_font = form.mono_font.read(cx).value().trim().to_owned();
                    owner.update(cx, |this, cx| {
                        match settings::save_and_reload(
                            &this.paths.settings,
                            this.paths.explicit_settings,
                            &draft,
                            cx,
                        ) {
                            Ok(settings) => {
                                this.applied(settings, cx);
                                true
                            }
                            Err(error) => {
                                report(error, window, cx);
                                false
                            }
                        }
                    })
                })
        });
    }
}

impl Render for Preferences {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearances = [Appearance::System, Appearance::Light, Appearance::Dark];
        v_flex()
            .gap_4()
            .child(
                v_flex().gap_2().child(Label::new("Appearance")).child(
                    RadioGroup::horizontal("appearance")
                        .children([
                            Radio::new("system").label("System"),
                            Radio::new("light").label("Light"),
                            Radio::new("dark").label("Dark"),
                        ])
                        .selected_index(
                            appearances
                                .iter()
                                .position(|mode| *mode == self.draft.appearance),
                        )
                        .on_change(cx.listener(move |this, index: &usize, _, cx| {
                            this.draft.appearance = appearances[*index];
                            cx.notify();
                        })),
                ),
            )
            .child(
                v_flex().gap_1().child(Label::new("Interface font")).child(
                    Input::new(&self.ui_font)
                        .id("ui-font")
                        .aria_label("Interface font"),
                ),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(Label::new("Monospace font"))
                    .child(
                        Input::new(&self.mono_font)
                            .id("mono-font")
                            .aria_label("Monospace font"),
                    )
                    .child(
                        Label::new("Bundled: Hack, Fira Code, Inter, Atkinson Hyperlegible.")
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )
            .child(
                Switch::new("user-on-right")
                    .label("Show my messages on the right")
                    .checked(self.draft.user_on_right)
                    .on_change(cx.listener(|this, value: &bool, _, cx| {
                        this.draft.user_on_right = *value;
                        cx.notify();
                    })),
            )
    }
}
