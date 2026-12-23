//! Ordinary Screen construction, weak callback intake and checked retained projection.

use std::error::Error;

use halcyon::{
    core::{
        app::{Screen, ScreenContext, ScreenFrameContext},
        composition::{scroll_area, widget},
        paint::LAYER_CONTENT,
        widget::Widget,
        widget_tree::{ControlSubtreePlacement, WidgetAvailabilityRequestError, WidgetHandle, WidgetTree},
    },
    model::{
        form_binder::{FormBinder, ValueSlot},
        local_commands::{LocalCommandProjection, LocalCommandSettleError, LocalCommandSettlementState, LocalCommandWork, LocalCommands},
    },
    widgets::{label::Label, text_field::TextField},
};

use crate::{
    controls::{Discrete, Role, Scalar},
    layout::{FamilyPanel, GalleryLayout},
    model::{Family, Intent, Model},
    painting,
};

/// Checked handles always refer to the original installed occurrences, never raw IDs.
struct Views {
    panel:        WidgetHandle<FamilyPanel>,
    action:       WidgetHandle<Discrete>,
    toggle:       WidgetHandle<Discrete>,
    scalar:       WidgetHandle<Scalar>,
    choices:      [WidgetHandle<Discrete>; 3],
    editor:       WidgetHandle<TextField>,
    availability: WidgetHandle<Discrete>,
}

/// One independent model, command scope, value slot and retained family.
struct Instance {
    family:   Family,
    model:    Model,
    commands: LocalCommands<Intent>,
    binder:   FormBinder,
    note:     ValueSlot<String>,
    views:    Option<Views>,
}

impl Instance {
    fn new(family: Family) -> Self {
        let binder = FormBinder::new();
        let note = binder.slot();

        Self {
            family,
            model: Model::new(family),
            commands: LocalCommands::new(),
            binder,
            note,
            views: None,
        }
    }

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) -> Result<(), Box<dyn Error>> {
        let values = self.model.values;
        let panel = cx.mount(widget(FamilyPanel::new(self.family, values)).capture())?;
        let emit = cx.bind_local_commands_to(&mut self.commands, &panel)?;
        let parent_node = cx.tree.resolve_widget(&panel)?;
        let mut children = ScreenFrameContext {
            app: cx.app,
            tree: cx.tree,
            parent_node,
        };
        let family = self.family;

        let mut discrete = |role| {
            let target = emit.clone();
            children.mount(widget(Discrete::new(family, role, values, move |intent| target.emit(intent))).capture())
        };
        let action = discrete(Role::Action)?;
        let toggle = discrete(Role::Toggle)?;

        let target = emit.clone();
        let scalar = children.mount(widget(Scalar::new(family, values, move |intent| target.emit(intent))).capture())?;

        let mut choices = Vec::new();
        for index in 0..3 {
            let target = emit.clone();
            choices.push(children.mount(widget(Discrete::new(family, Role::Choice(index), values, move |intent| target.emit(intent))).capture())?);
        }

        let writer = self.note.writer();
        let mut editor = TextField::new()
            .with_text(&self.model.note)
            .with_placeholder("Type your panel note")
            .with_input_surface_appearance(painting::editor(family)?);
        editor.set_on_change(move |text| writer.set(text.to_owned()));
        let editor = children.mount(widget(editor).capture())?;

        let target = emit.clone();
        let availability = children.mount(widget(Discrete::new(family, Role::Availability, values, move |intent| target.emit(intent))).capture())?;

        let choices: [WidgetHandle<Discrete>; 3] = choices.try_into().map_err(|_| "gallery construction requires exactly three named choices")?;

        // HAL359 §2.5: publish the complete current set after all eight mounts.
        let members = children.tree.children(parent_node);
        children
            .tree
            .set_control_subtree_order(parent_node, &members, ControlSubtreePlacement::Main { z_index: LAYER_CONTENT })?;

        self.views = Some(Views {
            panel,
            action,
            toggle,
            scalar,
            choices,
            editor,
            availability,
        });

        Ok(())
    }

    fn flush(&mut self, cx: &mut ScreenContext<'_>) {
        let mut note = Ok(None);
        self.binder.bind(cx, |values| note = values.take(&self.note));
        let changed_text = match note {
            Ok(Some(note)) => {
                let changed = self.model.note != note;
                self.model.note = note;
                changed
            }
            Ok(None) => false,
            Err(error) => {
                self.model.failure = Some("Text value unavailable");
                eprintln!("{} value refused: {error}", self.family.title());
                return;
            }
        };

        let Self { model, commands, views, .. } = self;
        let result = commands.settle(cx, |work, cx| {
            if let LocalCommandWork::Command(intent) = work
                && let Err(error) = model.apply(intent)
            {
                model.failure = Some(error);
            }

            project(cx, views.as_ref(), model)
        });

        let reported_failure = match result {
            Ok(settlement) => {
                let failed = settlement.report.has_failures();
                if failed {
                    model.failure.get_or_insert("Panel reported an error");
                }

                if settlement.state == LocalCommandSettlementState::ProjectionRefused {
                    model.failure.get_or_insert("Panel view unavailable");
                    return;
                }

                failed
            }
            Err(LocalCommandSettleError::Suspended) => return,
            Err(error) => {
                model.failure.get_or_insert("Panel unavailable");
                eprintln!("Panel settlement refused: {error}");
                return;
            }
        };

        // A consumed new value/receipt gets one checked projection, never an idle retry.
        if (changed_text || reported_failure) && project(cx, views.as_ref(), model) == LocalCommandProjection::Refused {
            model.failure.get_or_insert("Panel view unavailable");
        }
    }
}

/// Requests availability through its existing concrete mounted owner.
fn enabled<W: Widget>(tree: &mut WidgetTree, handle: &WidgetHandle<W>, enabled: bool) -> Result<(), WidgetAvailabilityRequestError> {
    tree.request_widget_enabled_handle(handle, enabled)
}

fn project(cx: &mut ScreenContext<'_>, views: Option<&Views>, model: &Model) -> LocalCommandProjection {
    let Some((tree, views)) = cx.tree.as_deref_mut().zip(views) else {
        return LocalCommandProjection::Refused;
    };

    let value = model.values;
    let update = (|| -> Result<(), Box<dyn Error>> {
        tree.update_widget(&views.panel, |panel, effects| panel.project(value, model.failure, effects))?;
        for handle in [&views.action, &views.toggle, &views.availability].into_iter().chain(views.choices.iter()) {
            tree.update_widget(handle, |control, effects| control.project(value, effects))?;
        }
        tree.update_widget(&views.scalar, |control, effects| control.project(value.level, effects))?;

        for handle in [&views.action, &views.toggle].into_iter().chain(views.choices.iter()) {
            enabled(tree, handle, value.controls_enabled)?;
        }
        enabled(tree, &views.scalar, value.controls_enabled)?;
        enabled(tree, &views.editor, value.controls_enabled)?;
        Ok(())
    })();

    match update {
        Ok(()) => LocalCommandProjection::Complete,
        Err(error) => {
            eprintln!("Gallery retained projection refused: {error}");
            LocalCommandProjection::Refused
        }
    }
}

/// One normal App/Screen; small-window overflow belongs to an ordinary ScrollArea.
pub(super) struct GalleryScreen {
    instances: [Instance; Family::ALL.len()],
}

impl GalleryScreen {
    pub fn new() -> Self {
        Self {
            instances: Family::ALL.map(Instance::new),
        }
    }

    fn mount_all(&mut self, cx: &mut ScreenFrameContext<'_>) -> Result<(), Box<dyn Error>> {
        let grid = cx.mount(scroll_area(widget(GalleryLayout::new()).capture()))?;
        let parent_node = cx.tree.resolve_widget(&grid)?;
        let mut children = ScreenFrameContext {
            app: cx.app,
            tree: cx.tree,
            parent_node,
        };

        for instance in &mut self.instances {
            instance.mount(&mut children)?;
        }

        Ok(())
    }
}

impl Screen for GalleryScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        if let Err(error) = self.mount_all(cx) {
            eprintln!("Style gallery construction refused: {error}");
            if let Err(error) = cx.mount(widget(Label::new(format!("Style gallery could not be constructed: {error}")))) {
                eprintln!("Style gallery failure label refused: {error}");
            }
        }
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        for instance in &mut self.instances {
            instance.flush(cx);
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
