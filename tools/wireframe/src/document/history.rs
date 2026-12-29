//! One validated edit and its inverse own each retained history entry.

use std::{collections::VecDeque, ops::Range};

use super::{Change, Command, Design, DesignError, History, Key, LIMITS, Location, Outcome, ROOT, Slot};

/// An authored design with bounded undo/redo history and no runtime state.
#[derive(Debug)]
pub struct Document {
    design: Design,
    past:   VecDeque<Revision>,
    future: Vec<Revision>,
}

#[derive(Debug)]
struct Revision {
    before: Design,
    after:  Design,
    edit:   Edit,
    key:    Option<Key>,
}

#[derive(Clone, Debug)]
pub(crate) struct Position {
    pub slot:  Slot,
    pub index: usize,
}

impl Position {
    fn checked(design: &Design, location: &Location) -> Result<Self, DesignError> {
        let slot = location.address();
        let len = design.children(&slot)?.len();
        let index = location.gap.unwrap_or(len);

        if index > len {
            return Err(DesignError::new(&slot.parent, "gap", format!("{index} is outside 0..={len} for {:?}", slot.slot)));
        }

        Ok(Self { slot, index })
    }

    pub fn range(&self, count: usize) -> Range<usize> {
        self.index..self.index + count
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Edit {
    Insert(Position, usize),
    Remove(Position, usize),
    Move { key: Key, from: Position, to: Position },
    Configure(Key),
    Metadata,
    Compose,
}

impl Edit {
    fn inverse(&self) -> Self {
        match self {
            Self::Insert(pos, count) => Self::Remove(pos.clone(), *count),
            Self::Remove(pos, count) => Self::Insert(pos.clone(), *count),
            Self::Move { key, from, to } => Self::Move {
                key:  key.clone(),
                from: to.clone(),
                to:   from.clone(),
            },
            Self::Configure(key) => Self::Configure(key.clone()),
            Self::Metadata => Self::Metadata,
            Self::Compose => Self::Compose,
        }
    }
}

pub(crate) enum Prepared {
    Reply(Outcome),
    Commit {
        design: Design,
        edit:   Edit,
        key:    Option<Key>,
        route:  Route,
    },
}

pub(crate) enum Route {
    Fresh,
    Undo,
    Redo,
}

impl Document {
    /// Admit a complete design. No history is carried by a loaded snapshot.
    pub fn new(design: Design) -> Result<Self, DesignError> {
        design.validate()?;

        Ok(Self {
            design,
            past: VecDeque::new(),
            future: Vec::new(),
        })
    }

    /// Borrow the last accepted authored snapshot.
    pub fn design(&self) -> &Design {
        &self.design
    }

    /// Current history counts.
    pub fn history(&self) -> History {
        History {
            undo: self.past.len(),
            redo: self.future.len(),
        }
    }

    /// Execute a typed query or edit without attaching a preview.
    ///
    /// Validation errors return before changing the design or history.
    pub fn execute(&mut self, command: Command) -> Result<Outcome, DesignError> {
        let prepared = self.prepare(command)?;
        Ok(self.publish(prepared))
    }

    pub(crate) fn prepare(&self, command: Command) -> Result<Prepared, DesignError> {
        let reply = match command {
            Command::Catalog => Outcome::Catalog {
                entries: crate::catalog::catalog(),
                limits:  LIMITS,
            },
            Command::Snapshot => Outcome::Snapshot { design: self.design.clone() },
            Command::Hierarchy => Outcome::Hierarchy {
                entries: self.design.hierarchy(),
            },
            Command::Undo => return Ok(self.undo_or_redo(Route::Undo)),
            Command::Redo => return Ok(self.undo_or_redo(Route::Redo)),
            other => return self.fresh(other),
        };

        Ok(Prepared::Reply(reply))
    }

    fn undo_or_redo(&self, route: Route) -> Prepared {
        match route {
            Route::Undo => self.past.back().map(|change| Prepared::Commit {
                design: change.before.clone(),
                edit: change.edit.inverse(),
                key: change.key.clone(),
                route,
            }),
            Route::Redo => self.future.last().map(|change| Prepared::Commit {
                design: change.after.clone(),
                edit: change.edit.clone(),
                key: change.key.clone(),
                route,
            }),
            Route::Fresh => unreachable!("only history commands use this path"),
        }
        .unwrap_or_else(|| self.no_change(None))
    }

    fn current_position(&self, key: &Key) -> Result<Position, DesignError> {
        if key.as_str() == ROOT {
            return Err(DesignError::new(key, "key", "root cannot move or retire"));
        }
        let location = self.design.location(key).ok_or_else(|| DesignError::new(key, "key", "entry does not exist"))?;
        Ok(Position {
            slot:  location.address(),
            index: location.gap.expect("located entry has an ordinal"),
        })
    }

    fn fresh(&self, command: Command) -> Result<Prepared, DesignError> {
        let mut candidate = self.design.clone();
        let (edit, affected) = match command {
            Command::AddWidget { at, node } => {
                let position = Position::checked(&candidate, &at)?;
                let key = node.key.clone();
                candidate.children_mut(&position.slot).insert(position.index, node);
                (Edit::Insert(position, 1), Some(key))
            }
            Command::ConfigureWidget { key, properties, flex } => {
                let node = candidate
                    .root
                    .find_mut(&key)
                    .ok_or_else(|| DesignError::new(&key, "key", "entry does not exist"))?;
                if let Some(properties) = properties {
                    if !properties.apply(&mut node.widget) {
                        return Err(DesignError::new(&key, "properties.kind", "property patch must match the installed kind"));
                    }
                    let slots: Vec<_> = node.slot_names().into_iter().map(str::to_owned).collect();
                    node.slots.retain(|name, children| !children.is_empty() || slots.contains(name));
                }
                let mut placement = node.placement();
                flex.apply(&mut placement);
                if placement != node.placement() {
                    node.flex = Some(placement);
                }
                (Edit::Configure(key.clone()), Some(key))
            }
            Command::MoveWidget { key, to } => {
                let from = self.current_position(&key)?;
                let branch = &candidate.children(&from.slot)?[from.index];
                if branch.find(&to.parent).is_some() {
                    return Err(DesignError::new(&key, "to.parent", "destination is inside the moving branch"));
                }
                let node = candidate.children_mut(&from.slot).remove(from.index);
                let to = Position::checked(&candidate, &to)?;
                candidate.children_mut(&to.slot).insert(to.index, node);
                (Edit::Move { key: key.clone(), from, to }, Some(key))
            }
            Command::RemoveWidget { key } => {
                let position = self.current_position(&key)?;
                candidate.children_mut(&position.slot).remove(position.index);
                (Edit::Remove(position, 1), Some(key))
            }
            Command::ClearChildren { from } => {
                let count = candidate.children(&from)?.len();
                let key = from.parent.clone();
                if count == 0 {
                    return Ok(self.no_change(Some(key)));
                }

                candidate.children_mut(&from).clear();
                (Edit::Remove(Position { slot: from, index: 0 }, count), Some(key))
            }
            Command::SetHint { key, hint } => {
                let node = candidate
                    .root
                    .find_mut(&key)
                    .ok_or_else(|| DesignError::new(&key, "key", "entry does not exist"))?;
                node.hint = hint;
                (Edit::Metadata, Some(key))
            }
            Command::Annotate { key, note } => {
                let node = candidate
                    .root
                    .find_mut(&key)
                    .ok_or_else(|| DesignError::new(&key, "key", "entry does not exist"))?;
                node.note = note;
                (Edit::Metadata, Some(key))
            }
            Command::Compose { design } => {
                candidate = design;
                (Edit::Compose, None)
            }
            _ => unreachable!("queries and history operations have their own paths"),
        };

        // SPEC-HAL-319A INV-319A-EDIT: validate references and every affected
        // slot against the whole candidate before any preview effect.
        candidate.validate()?;
        if candidate == self.design {
            return Ok(self.no_change(affected));
        }

        Ok(Prepared::Commit {
            design: candidate,
            edit,
            key: affected,
            route: Route::Fresh,
        })
    }

    fn no_change(&self, key: Option<Key>) -> Prepared {
        Prepared::Reply(Outcome::Edited {
            change: Change {
                changed: false,
                key,
                history: self.history(),
            },
        })
    }

    pub(crate) fn publish(&mut self, prepared: Prepared) -> Outcome {
        let Prepared::Commit { design, edit, key, route } = prepared else {
            let Prepared::Reply(reply) = prepared else { unreachable!() };
            return reply;
        };

        match route {
            Route::Fresh => {
                let before = std::mem::replace(&mut self.design, design.clone());
                self.future.clear();
                if self.past.len() == LIMITS.history {
                    self.past.pop_front();
                }
                self.past.push_back(Revision {
                    before,
                    after: design,
                    edit,
                    key: key.clone(),
                });
            }
            Route::Undo => {
                self.design = design;
                self.future.push(self.past.pop_back().expect("prepared undo"));
            }
            Route::Redo => {
                self.design = design;
                self.past.push_back(self.future.pop().expect("prepared redo"));
            }
        }

        Outcome::Edited {
            change: Change {
                changed: true,
                key,
                history: self.history(),
            },
        }
    }
}
