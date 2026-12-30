//! One ordinary modal owner, reusing the illustrated form and checked local commands.

use super::{
    commands::{Actions, Command, DialogKind},
    model::{FieldKey, Group, Shared},
    ui::Ui,
};
use halcyon::{
    core::{
        app::{Screen, ScreenContext, ScreenFrameContext},
        composition::{modal_frame, widget},
    },
    prelude::{LocalCommandProjection, LocalCommandWork, LocalCommands},
    widgets::{flex::Flex, label::Label},
};
use std::rc::Rc;

pub(super) struct Modal {
    model:    Shared,
    kind:     DialogKind,
    subject:  usize,
    commands: LocalCommands<Command>,
    ui:       Ui,
}

impl Modal {
    pub fn new(model: Shared, kind: DialogKind) -> Self {
        let subject = if kind == DialogKind::Stop { model.lock().expect("modal subject").selected_asset } else { 6 };
        Self {
            model,
            kind,
            subject,
            commands: super::commands::inbox(),
            ui: Ui::default(),
        }
    }
}

impl Screen for Modal {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let title = match self.kind {
            DialogKind::Setpoint => "Change compressor setpoint",
            DialogKind::Trip => "Trip pump P-2150A",
            DialogKind::Stop => "Stop selected equipment",
        };
        let root = cx.mount(modal_frame(title, widget(Flex::column()).capture())).expect("ordinary modal frame");
        let emitter = cx.bind_local_commands_to(&mut self.commands, &root).expect("modal scope");
        let actions: Actions = Rc::new(move |command| emitter.emit(command));
        let parent = cx.tree.resolve_widget(&root).expect("modal body");
        super::sheets::modal_content(cx.tree, parent, &self.model, &actions, &mut self.ui, self.kind, true);
        let feedback = halcyon::core::composition::mount(cx.tree, parent, widget(Label::new("")).capture()).expect("modal feedback");
        self.ui.dynamic(feedback, |model| model.error.clone().unwrap_or_default());
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let model = self.model.clone();
        let kind = self.kind;
        let subject = self.subject;
        let ui = &mut self.ui;
        let settlement = self.commands.settle(cx, |work, cx| {
            let mut state = model.lock().expect("modal model");
            if let LocalCommandWork::Command(command) = work {
                let result = match command {
                    Command::Text(key, text) => state.edit_text(key, text).map(|_| ()),
                    Command::Value(key, value) => state.set_value(key, value).map(|_| ()),
                    Command::CloseDialog => {
                        state.revert_group(if kind == DialogKind::Setpoint { Group::Setpoint } else { Group::Trip });
                        cx.nav_close_modal();
                        Ok(())
                    }

                    Command::Confirm(requested) if requested == kind => {
                        if kind == DialogKind::Setpoint {
                            state.confirm_setpoint().map(|_| cx.nav_close_modal())
                        } else if state.assets.get(subject).is_none() {
                            Err("This equipment is no longer available".into())
                        } else if state.fields[&FieldKey("trip.tag")].raw != state.assets[subject].tag {
                            Err(format!("Enter the exact sample tag {}", state.assets[subject].tag))
                        } else {
                            state.assets[subject].running = false;
                            state.log("Control Room", "Confirmed the simulated equipment stop");
                            cx.nav_close_modal();
                            Ok(())
                        }
                    }

                    _ => Err("That command is not available in this dialog".into()),
                };
                if let Err(error) = result {
                    state.error = Some(error);
                    state.changed();
                }
            }

            let snapshot = state.clone();
            drop(state);
            if let Some(tree) = cx.tree.as_deref_mut() {
                ui.project(tree, &snapshot);
                ui.project_theme(tree, &cx.app.theme, &snapshot);
            } else {
                return LocalCommandProjection::Refused;
            }

            let requests = ui.choice_requests(cx.tree.as_deref().expect("the current modal tree"), &snapshot);
            if !requests.is_empty() {
                let result = cx.with_composite_editors(|owner| -> Result<(), String> {
                    for (handle, spec) in requests {
                        let reply = owner.sync_combo_box_handle(&handle, spec).map_err(|error| error.to_string())?;
                        if !reply.applied() {
                            return Err(format!("Modal choice refused: {:?}", reply.outcome));
                        }
                    }

                    Ok(())
                });
                if !matches!(result, Ok(Ok(()))) {
                    tracing::error!(?result, "Control Room modal choice projection remains outstanding");
                    return LocalCommandProjection::Refused;
                }
            }

            LocalCommandProjection::Complete
        });
        if let Err(error) = settlement {
            tracing::error!("Control Room modal settlement refused: {error}");
        }
    }
}
