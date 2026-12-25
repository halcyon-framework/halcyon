//! HAL421 composition of ordinary retained choice and action Buttons under HAL415.
//!
//! The application supplies accepted selection and current offers. Controls record
//! ordered requests against original popup/control mounts; receipt is not admission.
//! Value publication follows preparation and exact close acceptance. Secondary
//! actions keep their independent domain owner. The existing popup owns opening,
//! focus and dismissal in its native primary profile.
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

/// An application-supplied secondary action for one offered choice.
/// The payload and availability are projected facts; this value grants no execution authority.
#[derive(Clone, Debug)]
pub struct ChoiceAction<A> {
    /// The caller's action payload, cloned when an ordinary activation records a request.
    pub action: A,

    /// The action control's displayed name. Candidate preparation rejects a whitespace-only name.
    pub name: String,

    /// Availability of this action control, independent of the row's primary choice.
    pub enabled: bool,
}

/// One offered primary choice and its independently targetable actions.
/// Selection is supplied separately to the candidate; it is not inferred from availability or focus.
#[derive(Clone, Debug)]
pub struct ChoiceActionRow<A> {
    /// The stable choice subject, unique within a prepared candidate.
    pub option: OptionId,

    /// The primary control's displayed name, preserved verbatim after nonblank validation.
    pub name: String,

    /// Availability of the primary choice control; it does not disable the secondary actions.
    pub enabled: bool,

    /// Secondary actions in authored order, each mounted as its own ordinary Button.
    pub actions: Vec<ChoiceAction<A>>,
}

/// A choice-candidate, popup-opening or retained-row replacement refusal.
/// The called operation determines which variants it can return.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChoiceActionPopoverError {
    /// A primary choice or secondary action name is empty after trimming for validation.
    #[error("a choice or action control needs a name")]
    EmptyName,

    /// A candidate repeats the supplied stable choice identity.
    #[error("duplicate choice option {0:?}")]
    DuplicateOption(OptionId),

    /// Opening received a nonfinite or nonpositive width or maximum height.
    #[error("choice body width and maximum height must be finite and positive")]
    InvalidBounds,

    /// Row replacement found that its original occurrence is not `Open`.
    #[error("the original choice occurrence is not open")]
    Closed,

    /// The existing anchored-popover owner refused opening.
    #[error(transparent)]
    Open(#[from] PopoverOpenError),

    /// Checked single-child replacement of the row subtree was refused.
    #[error(transparent)]
    Replace(#[from] ReplaceError),
}

/// A validated offered-row projection, prepared without mounting controls.
/// The supplied `selected` value marks the primary caption only; it does not own selection, focus or eligibility.
pub struct ChoiceActionCandidate<A> {
    rows:     Vec<ChoiceActionRow<A>>,
    selected: Option<OptionId>,
}

impl<A> ChoiceActionCandidate<A> {
    /// Prepares rows with unique `OptionId`s and nonblank primary/action names.
    /// Empty row lists are allowed. Names are not normalized, action payloads are not
    /// validated, and `selected` need not identify an offered row.
    ///
    /// # Errors
    ///
    /// Checks each row in order, rejecting its duplicate option before its blank names.
    /// No controls are mounted and no application value is written.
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

/// A once-taken primary activation retaining its original occurrence and control.
/// Taking this request does not admit a value change; the application owns current offer/value validation and preparation.
pub struct ChoiceSelectionRequest {
    option: OptionId,
    origin: Origin,
}

impl ChoiceSelectionRequest {
    /// Copies the originally requested stable choice identity, without checking its current offer.
    pub fn option(&self) -> OptionId {
        self.option
    }

    /// Borrows the original popup capability; it never resolves a later occurrence.
    pub fn occurrence(&self) -> &PopoverHandle {
        &self.origin.occurrence
    }

    /// Borrows the exact originally activated primary Button handle, not a row-index lookup.
    pub fn control(&self) -> &WidgetHandle<Button> {
        &self.origin.control
    }

    /// Checks the original occurrence and control through the existing popup owner.
    /// Requires its current native primary base Screen update scope and eligible member mount.
    /// This does not validate the current domain offer or prepare a value transition.
    pub fn admitted(&self, tree: &WidgetTree) -> bool {
        self.origin.admitted(tree)
    }

    /// Consumes the request, rechecks its exact member and requests the original popup's close.
    /// After preparing an admitted value transition without writing it, call this in the
    /// same ordinary update. Only `true` permits synchronous publication by the value owner;
    /// `false` neither authorizes a value write nor closes a successor. This method writes no value.
    pub fn accept_close(self, tree: &mut WidgetTree) -> bool {
        self.admitted(tree) && self.origin.occurrence.close(tree)
    }
}

/// An independent action request against the original stable choice subject.
/// It retains the original popup/control identity and carries no domain executor or selection writer.
pub struct ChoiceSecondaryRequest<A> {
    subject: OptionId,
    action:  A,
    origin:  Origin,
}

impl<A> ChoiceSecondaryRequest<A> {
    /// Copies the stable subject recorded by the original action control.
    pub fn subject(&self) -> OptionId {
        self.subject
    }

    /// Borrows the recorded application action payload without executing or validating it.
    pub fn action(&self) -> &A {
        &self.action
    }

    /// Borrows this request's original popup capability, without finding a successor.
    pub fn occurrence(&self) -> &PopoverHandle {
        &self.origin.occurrence
    }

    /// Borrows the exact originally activated secondary Button handle.
    pub fn control(&self) -> &WidgetHandle<Button> {
        &self.origin.control
    }

    /// Checks original popup/member admission in the current native primary base Screen update.
    /// The caller must separately qualify the subject's current domain action admission.
    pub fn admitted(&self, tree: &WidgetTree) -> bool {
        self.origin.admitted(tree)
    }

    /// Consumes the request and returns its subject/payload only while the original member is admitted.
    /// The caller separately checks current domain action admission. `None` consumes the request
    /// without execution. Neither branch selects a row or closes the popup.
    pub fn into_admitted_action(self, tree: &WidgetTree) -> Option<(OptionId, A)> {
        self.admitted(tree).then_some((self.subject, self.action))
    }
}

/// Distinct primary and secondary activations queued in original order.
/// Receiving either variant is a request receipt, not admission or acceptance.
pub enum ChoicePopoverRequest<A> {
    /// A primary choice proposal requiring value preparation and exact close acceptance.
    Select(ChoiceSelectionRequest),

    /// A secondary action proposal that does not select or close as a composition side effect.
    Action(ChoiceSecondaryRequest<A>),
}

/// Concrete ordinary row outputs for checked property updates and structural retirement.
/// The widget tree owns these controls; handles do not rebind when a later row reuses the same subject.
pub struct MountedChoiceActionRow<A> {
    /// The stable subject supplied for this mounted row.
    pub option: OptionId,

    /// The actual row Flex handle, distinct from its separately targetable children.
    pub row: WidgetHandle<Flex>,

    /// The primary choice Button's original mount handle.
    pub choice: WidgetHandle<Button>,

    /// Authored action payloads and their original Button handles, in action order.
    pub actions: Vec<(A, WidgetHandle<Button>)>,
}

type Requests<A> = VecDeque<ChoicePopoverRequest<A>>;

// Callbacks retain exact origins but only a weak reference to the request receiver.
struct RequestBindings<A> {
    occurrence: Rc<OnceCell<PopoverHandle>>,
    output:     Weak<RefCell<Requests<A>>>,
}

/// One concrete popup occurrence, its mounted row metadata and request receiver.
/// Dropping this output does not unmount the body. Button callbacks hold only a weak
/// receiver, so later activations cannot keep a discarded receiver alive.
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
    /// Borrows this exact popup capability; its status remains owned by the popup lifecycle.
    pub fn handle(&self) -> &PopoverHandle {
        &self.handle
    }

    /// Borrows the current stored row outputs without resolving or admitting their handles.
    pub fn rows(&self) -> &[MountedChoiceActionRow<A>] {
        &self.rows
    }

    /// Removes the oldest queued activation once, or returns `None`.
    /// Taking a request performs no original-member or domain admission check.
    pub fn take_request(&mut self) -> Option<ChoicePopoverRequest<A>> {
        self.requests.borrow_mut().pop_front()
    }

    /// Replaces the offered row subtree at the caller's lawful structural settlement boundary.
    /// The original ScrollArea and popup occurrence remain; old row controls retire through
    /// ordinary checked single-child replacement. Queued requests retain their old mounts,
    /// even when identical subjects reappear. Stored outputs change only on success.
    ///
    /// # Errors
    ///
    /// Returns `Closed` unless the original status is `Open`, or wraps a checked replacement refusal.
    /// It neither writes selection nor accepts domain actions.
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

/// A retained ordinary trigger and deferred open-request counter.
/// It owns neither the accepted choice nor an automatically opened popup; the application
/// consumes requests and supplies the current projection at its lawful update boundary.
pub struct ChoiceActionPopover {
    trigger:       WidgetHandle<Button>,
    open_requests: Rc<Cell<usize>>,
}

/// A consumed HAL408 trigger recipe for HAL421 choice/action composition.
/// Mounting installs the ordinary trigger and receiver metadata; opening remains an explicit owner operation.
pub struct ChoiceActionPopoverRecipe {
    caption: String,
    params:  Option<FlexParams>,
    z_order: i16,
}

/// Stores a trigger caption in a consumed choice/action-popover recipe.
/// This constructor mounts nothing, opens no popup and supplies no accepted choice.
pub fn choice_action_popover(caption: impl Into<String>) -> ChoiceActionPopoverRecipe {
    ChoiceActionPopoverRecipe {
        caption: caption.into(),
        params:  None,
        z_order: 0,
    }
}

impl ChoiceActionPopoverRecipe {
    /// Replaces the trigger's parent-placement parameters for installation.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Replaces the trigger's `i16` sibling order; it does not select a paint layer.
    pub fn with_z_order(mut self, z: i16) -> Self {
        self.z_order = z;
        self
    }
}

impl Mount for ChoiceActionPopoverRecipe {
    /// The installed trigger's checked handle and deferred open-request receiver.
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
    /// Borrows the actual trigger Button handle for checked access to that mount.
    pub fn trigger(&self) -> &WidgetHandle<Button> {
        &self.trigger
    }

    /// Projects the caller's accepted caption through checked trigger access.
    /// Exact stored text equality is quiet; a changed caption replaces the Button text and
    /// reports local layout. No choice, activation or frame request is produced.
    ///
    /// # Errors
    ///
    /// Returns the existing checked widget-access refusal for the original trigger.
    pub fn set_caption(&self, tree: &mut WidgetTree, caption: String) -> Result<(), WidgetAccessError> {
        tree.update_widget(&self.trigger, |button, effects| {
            if button.text.as_ref() != Some(&caption) {
                button.text = Some(caption);
                effects.invalidate_layout();
            }
        })
    }

    /// Consumes one pending trigger activation, returning `false` when none remains.
    /// This counter receipt neither opens nor admits a popup. Trigger callbacks use checked
    /// counter addition and panic if the request count is exhausted.
    pub fn take_open_request(&self) -> bool {
        let count = self.open_requests.get();
        if count == 0 {
            return false;
        }

        self.open_requests.set(count - 1);
        true
    }

    /// Opens a prepared row projection below this exact trigger through the existing
    /// native primary base Screen update owner. The body uses an ordinary finite scroll
    /// viewport, framed insets and separately mounted choice/action Buttons. A selected
    /// caption mark does not assign focus; popup admission and focus remain external.
    ///
    /// # Errors
    ///
    /// Rejects nonfinite or nonpositive `width`/`max_height` before construction, then propagates
    /// anchored opening refusals. It writes no application selection or action state.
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
        )
        .capture();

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
    // Bind once after installation; callbacks never reconstruct a successor control.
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
