//! HAL-421 composition of ordinary retained named Buttons under HAL-415.
use super::{
    Mount, MountError, MountScope, PopoverHandle, PopoverOpenError, PopoverStatus, ReplaceError, build, flex, open_popover, panel, private,
    replace_single_child, scroll_area, widget,
};
use crate::{
    core::{
        layout::{Alignment, FlexParams, Padding},
        paint::Color,
        paragraph::TextAlign,
        widget_tree::{WidgetAccessError, WidgetHandle, WidgetTree},
    },
    model::selection_resolver::OptionId,
    widgets::{button::Button, flex::Flex},
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{HashSet, VecDeque},
    rc::{Rc, Weak},
};

/// Application-projected secondary action. Availability belongs to the caller.
#[derive(Clone, Debug)]
pub struct ChoiceAction<A> {
    pub action:  A,
    pub name:    String,
    pub enabled: bool,
}

/// Application-projected primary choice and its independent actions.
#[derive(Clone, Debug)]
pub struct ChoiceActionRow<A> {
    pub option:  OptionId,
    pub name:    String,
    pub enabled: bool,
    pub actions: Vec<ChoiceAction<A>>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChoiceActionPopoverError {
    #[error("a choice or action control needs a name")]
    EmptyName,
    #[error("duplicate choice option {0:?}")]
    DuplicateOption(OptionId),
    #[error("choice body width and maximum height must be finite and positive")]
    InvalidBounds,
    #[error("the original choice occurrence is not open")]
    Closed,
    #[error(transparent)]
    Open(#[from] PopoverOpenError),
    #[error(transparent)]
    Replace(#[from] ReplaceError),
}

/// Complete offered row projection, prepared before any ordinary mounting.
/// `selected` is a supplied value-owner fact, independent of availability/focus.
pub struct ChoiceActionCandidate<A> {
    rows:     Vec<ChoiceActionRow<A>>,
    selected: Option<OptionId>,
}

impl<A> ChoiceActionCandidate<A> {
    pub fn new(rows: Vec<ChoiceActionRow<A>>, selected: Option<OptionId>) -> Result<Self, ChoiceActionPopoverError> {
        let mut options = HashSet::with_capacity(rows.len());
        for row in &rows {
            if !options.insert(row.option) {
                return Err(ChoiceActionPopoverError::DuplicateOption(row.option));
            }
            if row.name.trim().is_empty() || row.actions.iter().any(|action| action.name.trim().is_empty()) {
                return Err(ChoiceActionPopoverError::EmptyName);
            }
        }
        Ok(Self { rows, selected })
    }
}

struct Origin {
    occurrence: PopoverHandle,
    control:    WidgetHandle<Button>,
}

impl Origin {
    fn admitted(&self, tree: &WidgetTree) -> bool {
        self.occurrence.admits_control(tree, &self.control)
    }
}

/// An original, once-taken primary activation, carrying no value writer.
pub struct ChoiceSelectionRequest {
    option: OptionId,
    origin: Origin,
}

impl ChoiceSelectionRequest {
    pub fn option(&self) -> OptionId {
        self.option
    }

    pub fn occurrence(&self) -> &PopoverHandle {
        &self.origin.occurrence
    }

    pub fn control(&self) -> &WidgetHandle<Button> {
        &self.origin.control
    }

    pub fn admitted(&self, tree: &WidgetTree) -> bool {
        self.origin.admitted(tree)
    }

    /// Once the application has prepared an admitted transition without
    /// writing it, requalify this exact member and request the original close.
    /// A successful result permits the caller's synchronous publication.
    pub fn accept_close(self, tree: &mut WidgetTree) -> bool {
        self.admitted(tree) && self.origin.occurrence.close(tree)
    }
}

/// A separate action activation against the original stable choice subject.
pub struct ChoiceSecondaryRequest<A> {
    subject: OptionId,
    action:  A,
    origin:  Origin,
}

impl<A> ChoiceSecondaryRequest<A> {
    pub fn subject(&self) -> OptionId {
        self.subject
    }

    pub fn action(&self) -> &A {
        &self.action
    }

    pub fn occurrence(&self) -> &PopoverHandle {
        &self.origin.occurrence
    }

    pub fn control(&self) -> &WidgetHandle<Button> {
        &self.origin.control
    }

    pub fn admitted(&self, tree: &WidgetTree) -> bool {
        self.origin.admitted(tree)
    }

    /// The caller checks current action admission before consuming the intent.
    /// This operation requalifies the member and moves its subject/request once.
    pub fn into_admitted_action(self, tree: &WidgetTree) -> Option<(OptionId, A)> {
        self.admitted(tree).then_some((self.subject, self.action))
    }
}

/// Distinct ordinary activations, in their original order.
pub enum ChoicePopoverRequest<A> {
    Select(ChoiceSelectionRequest),
    Action(ChoiceSecondaryRequest<A>),
}

/// Outputs of the actual ordinary row recipe, for checked prop updates and
/// ordinary structural retirement. These handles never rebind to later rows.
pub struct MountedChoiceActionRow<A> {
    pub option:  OptionId,
    pub row:     WidgetHandle<Flex>,
    pub choice:  WidgetHandle<Button>,
    pub actions: Vec<(A, WidgetHandle<Button>)>,
}

type Requests<A> = VecDeque<ChoicePopoverRequest<A>>;

struct RequestBindings<A> {
    occurrence: Rc<OnceCell<PopoverHandle>>,
    output:     Weak<RefCell<Requests<A>>>,
}

/// Concrete occurrence and ordinary mounted recipe outputs. Dropping this
/// output does not unmount the body, but leaves no request receiver alive.
pub struct ChoiceActionOccurrence<A> {
    handle:     PopoverHandle,
    owner:      WidgetHandle<Flex>,
    slot:       WidgetHandle<Flex>,
    rows_root:  WidgetHandle<Flex>,
    rows:       Vec<MountedChoiceActionRow<A>>,
    requests:   Rc<RefCell<Requests<A>>>,
    occurrence: Rc<OnceCell<PopoverHandle>>,
}

impl<A: Clone + 'static> ChoiceActionOccurrence<A> {
    pub fn handle(&self) -> &PopoverHandle {
        &self.handle
    }

    pub fn rows(&self) -> &[MountedChoiceActionRow<A>] {
        &self.rows
    }

    pub fn take_request(&mut self) -> Option<ChoicePopoverRequest<A>> {
        self.requests.borrow_mut().pop_front()
    }

    /// Replace the offered ordinary row recipe at the caller's existing
    /// structural settlement boundary. The original captured controls retire
    /// through the ordinary single-child replacement. Queued intents keep
    /// their exact old mounts even when identical subjects reappear.
    pub fn replace_rows(&mut self, tree: &mut WidgetTree, candidate: ChoiceActionCandidate<A>) -> Result<(), ChoiceActionPopoverError> {
        if self.handle.status() != PopoverStatus::Open {
            return Err(ChoiceActionPopoverError::Closed);
        }
        let bindings = RequestBindings {
            occurrence: self.occurrence.clone(),
            output:     Rc::downgrade(&self.requests),
        };
        let (root, rows) = replace_single_child(tree, &self.owner, &self.slot, &self.rows_root, rows_recipe(candidate, bindings))?;
        self.rows_root = root;
        self.rows = rows;
        Ok(())
    }
}

/// A typed mounted ordinary trigger and its deferred open activations.
pub struct ChoiceActionPopover {
    trigger:       WidgetHandle<Button>,
    open_requests: Rc<Cell<usize>>,
}

/// Consumed trigger recipe for HAL-408 composition, including Toolbar children.
pub struct ChoiceActionPopoverRecipe {
    caption: String,
    params:  Option<FlexParams>,
    z_order: i16,
}

pub fn choice_action_popover(caption: impl Into<String>) -> ChoiceActionPopoverRecipe {
    ChoiceActionPopoverRecipe {
        caption: caption.into(),
        params:  None,
        z_order: 0,
    }
}

impl ChoiceActionPopoverRecipe {
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    pub fn with_z_order(mut self, z: i16) -> Self {
        self.z_order = z;
        self
    }
}

impl Mount for ChoiceActionPopoverRecipe {
    type Output = ChoiceActionPopover;
}

impl private::Sealed for ChoiceActionPopoverRecipe {
    fn install(self, cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let requests = Rc::new(Cell::new(0_usize));
        let sender = Rc::downgrade(&requests);
        let mut recipe = widget(Button::with_text(self.caption).on_click(move || {
            if let Some(requests) = sender.upgrade() {
                requests.set(requests.get().checked_add(1).expect("choice open request count exhausted"));
            }
        }))
        .with_z_order(self.z_order);
        if let Some(params) = self.params {
            recipe = recipe.with_flex(params);
        }
        let installed = recipe.capture().install(cx)?;
        Ok(private::Installed {
            node:   installed.node,
            output: ChoiceActionPopover {
                trigger:       installed.output,
                open_requests: requests,
            },
        })
    }
}

const ROW_HEIGHT: f32 = 32.0;
const ROW_SPACING: f32 = 4.0;

impl ChoiceActionPopover {
    pub fn trigger(&self) -> &WidgetHandle<Button> {
        &self.trigger
    }

    /// Project the caller's accepted choice on the ordinary Button.
    pub fn set_caption(&self, tree: &mut WidgetTree, caption: String) -> Result<(), WidgetAccessError> {
        tree.update_widget(&self.trigger, |button, effects| {
            if button.text.as_ref() != Some(&caption) {
                button.text = Some(caption);
                effects.invalidate_layout();
            }
        })
    }

    pub fn take_open_request(&self) -> bool {
        let count = self.open_requests.get();
        if count == 0 {
            return false;
        }
        self.open_requests.set(count - 1);
        true
    }

    /// Open the prepared projection under the exact trigger using the existing
    /// native primary base Screen update owner and ordinary finite ScrollArea.
    pub fn open<A: Clone + 'static>(
        &self,
        tree: &mut WidgetTree,
        candidate: ChoiceActionCandidate<A>,
        width: f32,
        max_height: f32,
    ) -> Result<ChoiceActionOccurrence<A>, ChoiceActionPopoverError> {
        if !width.is_finite() || width <= 0.0 || !max_height.is_finite() || max_height <= 0.0 {
            return Err(ChoiceActionPopoverError::InvalidBounds);
        }
        let height = ((ROW_HEIGHT + ROW_SPACING) * candidate.rows.len().max(1) as f32 - ROW_SPACING).min(max_height);
        let padding = Padding::all(6.0);
        let border = 1.0;
        let body_height = height + padding.vertical() + border * 2.0;
        let requests = Rc::new(RefCell::new(VecDeque::new()));
        let occurrence = Rc::new(OnceCell::new());
        let bindings = RequestBindings {
            occurrence: occurrence.clone(),
            output:     Rc::downgrade(&requests),
        };
        let rows = rows_recipe(candidate, bindings);
        // An ordinary single-child slot permits checked row recipe replacement
        // while preserving the original ScrollArea and anchored occurrence.
        // Keep the ordinary rows inset symmetrically within the scroll body.
        // Its overlay thumb and expanded hit area must not cover an action's
        // content or turn the edge of its Button into a scroll target.
        let content = flex(
            Flex::column().with_align_items(Alignment::Stretch).with_scrollbar_content_clearance(),
            (flex(Flex::column().with_align_items(Alignment::Stretch), (rows,)).capture(),),
        ).capture();
        let body = flex(
            Flex::row().with_align_items(Alignment::Start),
            (panel(flex(Flex::column().with_align_items(Alignment::Stretch), (scroll_area(content).with_flex(FlexParams::new(0.0, 1.0, height)),)))
                .with_padding(padding)
                .with_border(Color::TRANSPARENT, border)
                .with_theme_border()
                .with_flex(FlexParams {
                    grow:   0.0,
                    shrink: 1.0,
                    basis:  width,
                }),),
        )
        // The Popover's ordinary measuring column otherwise offers an
        // unbounded main-axis probe. A ScrollArea cannot report its assigned
        // viewport height in that probe. Give the complete framed body the
        // same finite basis as its scroll viewport plus Panel insets.
        .with_flex(FlexParams::new(0.0, 1.0, body_height));
        let (handle, ((_, (content,)),)) = open_popover(tree, &self.trigger, body)?;
        let (owner, ((slot, ((rows_root, rows),)),)) = content;
        assert!(occurrence.set(handle.clone()).is_ok(), "a prospective occurrence binds only once");
        Ok(ChoiceActionOccurrence {
            handle,
            owner,
            slot,
            rows_root,
            rows,
            requests,
            occurrence,
        })
    }
}

fn rows_recipe<A: Clone + 'static>(
    candidate: ChoiceActionCandidate<A>,
    bindings: RequestBindings<A>,
) -> impl Mount<Output = (WidgetHandle<Flex>, Vec<MountedChoiceActionRow<A>>)> {
    flex(
        Flex::column().with_spacing(ROW_SPACING).with_align_items(Alignment::Stretch),
        build(move |scope| {
            let mut mounted = Vec::with_capacity(candidate.rows.len());
            for row in candidate.rows {
                let option = row.option;
                let (row_handle, (choice, actions)) = scope.mount(
                    flex(
                        Flex::row().with_spacing(ROW_SPACING).with_align_items(Alignment::Stretch),
                        build(|scope| {
                            let name = if candidate.selected == Some(option) { format!("✓ {}", row.name) } else { row.name };
                            let choice = mount_request_button(
                                scope,
                                &bindings,
                                Button::with_text(name).with_caption_alignment(TextAlign::Left).with_enabled(row.enabled),
                                FlexParams::new(1.0, 1.0, 0.0),
                                move |origin| ChoicePopoverRequest::Select(ChoiceSelectionRequest { option, origin }),
                            )?;
                            let mut actions = Vec::with_capacity(row.actions.len());
                            for action in row.actions {
                                let id = action.action.clone();
                                let handle = mount_request_button(
                                    scope,
                                    &bindings,
                                    Button::with_text(action.name).with_enabled(action.enabled),
                                    FlexParams::new(0.0, 1.0, 0.0),
                                    move |origin| {
                                        ChoicePopoverRequest::Action(ChoiceSecondaryRequest {
                                            subject: option,
                                            action: id.clone(),
                                            origin,
                                        })
                                    },
                                )?;
                                actions.push((action.action, handle));
                            }
                            Ok((choice, actions))
                        }),
                    )
                    .with_flex(FlexParams::fixed(ROW_HEIGHT))
                    .capture(),
                )?;
                mounted.push(MountedChoiceActionRow {
                    option,
                    row: row_handle,
                    choice,
                    actions,
                });
            }
            Ok(mounted)
        }),
    )
    .capture()
}

fn mount_request_button<A: 'static>(
    scope: &mut MountScope<'_>,
    bindings: &RequestBindings<A>,
    button: Button,
    params: FlexParams,
    make: impl Fn(Origin) -> ChoicePopoverRequest<A> + 'static,
) -> Result<WidgetHandle<Button>, MountError> {
    let concrete = Rc::new(OnceCell::<WidgetHandle<Button>>::new());
    let member = concrete.clone();
    let occurrence = bindings.occurrence.clone();
    let output = bindings.output.clone();
    let button = button.on_click(move || {
        if let (Some(control), Some(occurrence), Some(output)) = (member.get(), occurrence.get(), output.upgrade())
            && occurrence.status() == PopoverStatus::Open
        {
            output.borrow_mut().push_back(make(Origin {
                occurrence: occurrence.clone(),
                control:    control.clone(),
            }));
        }
    });
    let handle = scope.mount(widget(button).with_flex(params).capture())?;
    assert!(concrete.set(handle.clone()).is_ok(), "a mounted row control binds only once");
    Ok(handle)
}
