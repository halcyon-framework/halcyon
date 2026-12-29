//! The application-owned selection, placement choices and save state.

use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError},
};

use halcyon::{
    core::app::UiWakeHandle,
    prelude::{Flex, LocalCommandProjection, WidgetHandle, WidgetTree},
};
use halcyon_wireframe::{Command, Design, Key, LiveDocument, LiveError, Node, Outcome, Slot, WidgetKind, document::ROOT};

use super::{
    Action, Emitter, Gap, Inbox, Target, Token, drag,
    panels::{self, Chrome, Inspector},
};
use crate::{storage, transport::Completion};

pub(super) struct Workspace {
    pub live:        LiveDocument,
    pub selected:    Key,
    pub target:      Target,
    pub kind:        WidgetKind,
    pub stamp:       u64,
    revision:        u64,
    serial:          u64,
    chrome:          Chrome,
    inspector:       Option<Inspector>,
    sender:          Emitter,
    wake:            Option<UiWakeHandle>,
    pending_save:    Option<(u64, Receiver<Result<PathBuf, String>>)>,
    needs_hierarchy: bool,
    needs_inspector: bool,
    needs_placement: bool,
    status:          Option<String>,
}

impl Workspace {
    pub fn mount(tree: &mut WidgetTree, root: WidgetHandle<Flex>, sender: &Emitter, wake: Option<UiWakeHandle>, design: Design) -> Result<Self, String> {
        let chrome = Chrome::mount(tree, &root, sender)?;
        let live = LiveDocument::mount(tree, &chrome.preview, design).map_err(|error| error.to_string())?;
        let selected = initial_selection(live.design());
        let destination = Slot::content(live.design().root.key.clone());
        let mut workspace = Self {
            live,
            selected,
            target: Target {
                stamp: 1,
                slot:  destination,
                gap:   Gap::End,
            },
            kind: WidgetKind::TextField,
            stamp: 1,
            revision: 1,
            serial: 0,
            chrome,
            inspector: None,
            sender: sender.clone(),
            wake,
            pending_save: None,
            needs_hierarchy: true,
            needs_inspector: true,
            needs_placement: true,
            status: Some("Ready".into()),
        };
        workspace.render(tree)?;

        Ok(workspace)
    }

    pub fn dispatch(&mut self, tree: &mut WidgetTree, request: Inbox) -> Option<(Completion, Result<Outcome, LiveError>)> {
        match request {
            Inbox::Process(pending) => {
                let (command, reply) = pending.parts();
                return Some((reply, self.command(tree, command, "Local command applied")));
            }
            Inbox::Human(action) => {
                if let Err(error) = self.human(tree, action) {
                    self.status(error);
                }
            }
        }

        None
    }

    fn command(&mut self, tree: &mut WidgetTree, command: Command, message: &str) -> Result<Outcome, LiveError> {
        let preferred = self.live.design().location(&self.selected).map(|location| location.parent);
        let select_added = matches!(&command, Command::AddWidget { .. });
        let result = self.live.execute(tree, command);
        match &result {
            Ok(Outcome::Edited { change }) if change.changed => {
                self.revision = self.revision.checked_add(1).expect("revision exhausted");
                if select_added {
                    self.selected = change.key.clone().expect("AddWidget returns its key");
                } else if self.live.design().node(&self.selected).is_none() {
                    self.selected = preferred
                        .filter(|key| self.live.design().node(key).is_some())
                        .unwrap_or_else(|| Key::from(ROOT));
                }
                self.rebind();
                self.status(message);
            }
            Ok(Outcome::Edited { .. }) => self.status("No design change"),
            Err(error) => self.status(error.to_string()),
            _ => {}
        }

        result
    }

    fn human(&mut self, tree: &mut WidgetTree, action: Action) -> Result<(), String> {
        let (command, message) = match action {
            Action::Template(template) => (Command::Compose { design: template.design()? }, "Template installed"),
            Action::Select { key, stamp } => {
                self.check_stamp(stamp)?;
                let handle = self.live.handle(&key).ok_or("The selected entry no longer exists")?;
                tree.resolve_widget(handle).map_err(|error| error.to_string())?;
                if self.selected != key {
                    self.selected = key;
                    self.rebind();
                }
                return Ok(());
            }
            Action::ChooseKind(kind) => {
                self.kind = kind;
                return Ok(());
            }
            Action::Destination { slot, stamp } => {
                self.check_stamp(stamp)?;
                self.live.design().children(&slot).map_err(|error| error.to_string())?;
                if self.target.slot != slot {
                    self.target = Target { stamp, slot, gap: Gap::End };
                    self.needs_placement = true;
                }
                return Ok(());
            }
            Action::Gap { target } => {
                self.check_target(&target)?;
                let changed = self.target != target;
                self.target = target;
                self.needs_placement |= changed;
                return Ok(());
            }
            Action::Add { target } => {
                self.check_target(&target)?;
                if target != self.target {
                    return Err("The insertion gap changed before this request".into());
                }
                let at = target.location(self.live.design(), None)?;
                let key = self.fresh_key();
                (
                    Command::AddWidget {
                        at,
                        node: Node::new(key, self.kind.defaults()),
                    },
                    "Widget inserted",
                )
            }
            Action::Move { source, target } => {
                self.check_target(&target)?;
                if target != self.target {
                    return Err("The destination changed during this edit".into());
                }
                (drag::resolve_drop(self.live.design(), self.stamp, source, &target)?, "Branch moved with its live state")
            }
            Action::Remove { source } => {
                self.check_subject(&source)?;
                (Command::RemoveWidget { key: source.key }, "Branch removed")
            }
            Action::Clear { target } => {
                self.check_target(&target)?;
                if target != self.target {
                    return Err("The destination changed before clearing".into());
                }
                (Command::ClearChildren { from: target.slot }, "Destination cleared")
            }
            Action::Properties { source } => {
                self.check_subject(&source)?;
                let inspector = self.inspector.as_ref().ok_or("The property editor is unavailable")?;
                (inspector.configuration(tree, source.key)?, "Properties applied")
            }
            Action::Hint { source } => {
                self.check_subject(&source)?;
                let inspector = self.inspector.as_ref().ok_or("The property editor is unavailable")?;
                let hint = panels::optional_note(tree, &inspector.hint)?;
                (Command::SetHint { key: source.key, hint }, "Hint applied")
            }
            Action::Note { source } => {
                self.check_subject(&source)?;
                let inspector = self.inspector.as_ref().ok_or("The property editor is unavailable")?;
                let note = panels::optional_note(tree, &inspector.note)?;
                (Command::Annotate { key: source.key, note }, "Design note applied")
            }
            Action::Undo => (Command::Undo, "Undo applied"),
            Action::Redo => (Command::Redo, "Redo applied"),
            Action::Save => return self.save(tree),
        };
        self.command(tree, command, message).map(|_| ()).map_err(|error| error.to_string())
    }

    fn check_stamp(&self, stamp: u64) -> Result<(), String> {
        if stamp == self.stamp {
            Ok(())
        } else {
            Err("This request belongs to an older editor selection or design".into())
        }
    }

    fn check_subject(&self, source: &Token) -> Result<(), String> {
        self.check_stamp(source.stamp)?;
        if source.key != self.selected {
            return Err("This inspector belongs to a different selection".into());
        }

        Ok(())
    }

    fn check_target(&self, target: &Target) -> Result<(), String> {
        self.check_stamp(target.stamp)?;
        if self.target.slot != target.slot {
            return Err("This position belongs to a different destination".into());
        }

        Ok(())
    }

    fn fresh_key(&mut self) -> Key {
        loop {
            self.serial = self.serial.checked_add(1).expect("generated key range exhausted");
            let key = Key::from(format!("{}-{}", self.kind.name(), self.serial));
            if self.live.design().node(&key).is_none() {
                return key;
            }
        }
    }

    fn rebind(&mut self) {
        self.stamp = self.stamp.checked_add(1).expect("editor subject generation exhausted");
        self.target.stamp = self.stamp;
        if self.live.design().children(&self.target.slot).is_err() {
            self.target.slot = Slot::content(ROOT);
            self.target.gap = Gap::End;
        }
        if self.target.location(self.live.design(), None).is_err() {
            self.target.gap = Gap::End;
        }
        self.needs_hierarchy = true;
        self.needs_inspector = true;
        self.needs_placement = true;
    }

    pub fn status(&mut self, text: impl Into<String>) {
        self.status = Some(text.into());
    }

    pub fn has_status(&self) -> bool {
        self.status.is_some()
    }

    pub fn project_status(&mut self, tree: &mut WidgetTree) {
        if let Some(status) = self.status.as_ref() {
            let history = self.live.history();
            let text = format!("{status}   ·   Undo {}   Redo {}", history.undo, history.redo);
            match tree.set_label_text(&self.chrome.status, text) {
                Ok(_) => self.status = None,
                Err(error) => eprintln!("Wireframe status projection: {error}"),
            }
        }
    }

    pub fn project(&mut self, tree: &mut WidgetTree) -> LocalCommandProjection {
        match self.render(tree) {
            Ok(()) => LocalCommandProjection::Complete,
            Err(error) => {
                eprintln!("Wireframe editor projection: {error}");
                self.status(format!("Editor controls are awaiting recovery · {error}"));
                self.project_status(tree);

                LocalCommandProjection::Refused
            }
        }
    }

    fn render(&mut self, tree: &mut WidgetTree) -> Result<(), String> {
        if self.needs_hierarchy {
            panels::hierarchy(tree, &self.chrome.hierarchy, self, &self.sender)?;
            self.needs_hierarchy = false;
        }
        if self.needs_placement {
            panels::placement(tree, &self.chrome.placement, self, &self.sender)?;
            self.needs_placement = false;
        }
        if self.needs_inspector {
            self.inspector = Some(panels::inspector(tree, &self.chrome.inspector, self, &self.sender)?);
            self.needs_inspector = false;
        }
        self.project_status(tree);

        Ok(())
    }

    fn save(&mut self, tree: &WidgetTree) -> Result<(), String> {
        if self.pending_save.is_some() {
            return Err("A save is already in progress".into());
        }
        let path = panels::optional_text(tree, &self.chrome.path)?.ok_or("Enter a new file path before saving")?;
        let wake = self.wake.clone().ok_or("The native UI wake capability is unavailable")?;
        let task = storage::save_copy(PathBuf::from(path), self.live.design().clone(), wake)?;
        self.pending_save = Some((self.revision, task));
        self.status("Saving design copy…");

        Ok(())
    }

    pub fn poll_save(&mut self) {
        let Some((revision, save)) = self.pending_save.as_ref() else { return };
        let message = match save.try_recv() {
            Ok(Ok(path)) if *revision == self.revision => format!("Saved {}", path.display()),
            Ok(Ok(path)) => format!("Saved {} · newer edits are unsaved", path.display()),
            Ok(Err(error)) => error,
            Err(TryRecvError::Disconnected) => "Save worker ended without a result".into(),
            Err(TryRecvError::Empty) => return,
        };
        self.pending_save = None;
        self.status(message);
    }
}

fn initial_selection(design: &Design) -> Key {
    // Prefer an editable field in a form such as Settings. Authored keys
    // identify entries in this design and carry no template or slot role.
    let rows = design.hierarchy();
    rows.iter()
        .find(|row| row.kind == WidgetKind::TextField)
        .or_else(|| rows.iter().find(|row| row.location.is_some()))
        .map_or_else(|| design.root.key.clone(), |row| row.key.clone())
}
