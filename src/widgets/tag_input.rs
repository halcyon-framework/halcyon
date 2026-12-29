//! Ordered tag selection, optional custom entries and a filterable nonmodal popup.
//!
//! SPEC-HAL-276 owns tag policy; HAL-101 owns the real inline text-child contract.
//!
//! User toggle/create/remove actions publish selection immediately; closing the
//! popup preserves that selection and emits no additional change. Programmatic
//! [selection projection](TagInput::set_selection) instead replaces known item
//! IDs without a callback. Ordered output and set membership are distinct when
//! duplicate custom entries are allowed.
//!
//! TagInput owns the shell, chips, popup and source-associated ghost suffix.
//! WidgetTree owns its one real TextField child, document and editing lifecycle;
//! normal traversal paints that child. Mounted item/policy changes use
//! [`CompositeEditorOwnerContext`](crate::core::composite_text_edit::CompositeEditorOwnerContext) through
//! [`ScreenContext::with_composite_editors`](crate::core::app::ScreenContext::with_composite_editors)
//! at the ordinary post-route flush boundary.

use std::{cell::Cell, collections::HashSet};

use crate::{
    core::{
        composite_text_edit::{CompositeEditOperation, CompositeEditOutcome, CompositeEditReply, CompositeEditorId},
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind},
        icon::IconId,
        layout::{Constraints, LayoutResult},
        math::{Point, RectF, Size, snap_to_physical},
        paint::{Color, ColorStop, GradientDef, GradientKind, LAYER_CONTENT, LAYER_OVERLAY, RoundedCorners, TextBackgroundSpan},
        paragraph::TextAlign,
        theme::{ControlChromeCategory, ControlChromeState},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, OverlayHitRegion, WidgetInvalidation},
    },
    renderer::path::{Path, StrokeParams},
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::{
        checkbox::paint_binary_indicator,
        combo_box::PopupGeometry,
        composite_edit_host::{CompositeEditorFilter, CompositeEditorSeed, CompositeEditorState, CompositeHostContinuation, CompositeHostStep},
        scrollbar::ScrollbarV,
    },
};

/// Logical height shared by popup item and group-header rows.
const ROW_HEIGHT: f32 = 24.0;

/// Popup text layer above the base overlay surface.
const POPUP_TEXT_LAYER: u32 = LAYER_OVERLAY + 2;

/// Paints the themed vector close affordance when its material/icon/size are usable.
fn paint_chip_close(cx: &mut PaintContext, close: RectF, hovered: bool, layer: u32) -> bool {
    // Material, icon and drawable size jointly admit this close affordance.
    let Some((backing, ink)) = cx.theme.tag_chip_close_colors(hovered) else {
        return false;
    };

    let Some(icon) = cx.icon_registry.get(IconId::CLOSE) else {
        return false;
    };

    let px = cx.one_px();
    let scale = cx.scale_factor;
    let size = ((close.width.min(close.height) - 2.0) * scale).floor() / scale;
    if size <= 2.0 * px {
        return false;
    }

    let x = snap_to_physical(close.center().x - size * 0.5, scale);
    let y = snap_to_physical(close.center().y - size * 0.5, scale);
    let radius = size * 0.5;

    if let Some(fill) = backing {
        cx.scene
            .push_rounded_rect(RectF::new(x, y, size, size), fill, RoundedCorners::uniform(radius), layer, None);
    }

    cx.scene.push_icon(cx.icon_registry.presentation(icon, size), x, y, size, ink, layer + 1);

    true
}

// ─────────────────────────────────────────────────────────────────────────────
// Types
// ─────────────────────────────────────────────────────────────────────────────

/// One application-supplied predefined tag candidate.
///
/// IDs drive selection and lookup; this data type does not validate uniqueness.
/// The label supplies display/filter text and the optional group supplies a
/// noninteractive popup header.
#[derive(Debug, Clone)]
pub struct TagItem {
    /// Stable candidate ID referenced by [`TagEntry::Item`].
    pub id: u64,

    /// Owned display label, also used for matching and ghost completion.
    pub label: String,

    /// Optional group label used to sort popup items and insert headers.
    pub group: Option<String>,

    /// Whether ordinary addition/navigation accepts this candidate.
    ///
    /// Disabled items remain visible and may be included by programmatic selection.
    /// This flag is not an immutable-selection lock on every removal path.
    pub enabled: bool,
}

/// Operation policy consumed alongside the separate enabled flag.
///
/// These values do not select a [`TagDisplayMode`]. Focusability, capture
/// eligibility and individual host paths remain distinct decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagInputPolicy {
    /// Enables ordinary interactions and bulk icons when their item threshold is met.
    #[default]
    Full,

    /// Shares ordinary interaction admission but withholds bulk icons.
    ///
    /// Current inline-filter and chip-close paths are not suppressed by this value.
    ToggleOnly,

    /// Is not capture-eligible, while an enabled control can remain focusable.
    ///
    /// Retains the configured display mode.
    Locked,

    /// Is excluded from focus and capture eligibility, retaining the chosen display mode.
    ReadOnly,
}

/// Presentation of the ordered selection in the control body.
///
/// Counts include ordered entries, including repeated custom values when allowed.
/// The current explicit inline-editor span is prepared only for [`Chips`](Self::Chips).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagDisplayMode {
    /// Draws fitting chips, close regions and an overflow badge; the default mode.
    #[default]
    Chips,

    /// Draws the ordered entry count as an `N selected` caption.
    CountBadge,

    /// Draws up to two labels, followed by the remaining entry count when needed.
    Summary,
}

/// Popup/inline-entry mode and the unmatched-input choice for ordinary tag commands.
///
/// Changing this configuration does not erase predefined items or current entries.
/// It is not a universal validation gate for every custom-creation path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagCreationMode {
    /// Uses the selection popup; unmatched Enter/split segments do not add custom tags.
    #[default]
    SelectOnly,

    /// Shows inline-entry presentation without popup or affordance icons.
    ///
    /// Configured predefined items and existing selection remain stored.
    FreeFormOnly,

    /// Combines the selection popup with unmatched custom-entry creation.
    Hybrid,
}

/// A predefined selection or an owned custom label.
///
/// Equality and hashing distinguish the variants and compare custom strings
/// case-sensitively. Ordered output can contain repeated custom entries when
/// enabled, even though membership uses a set.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TagEntry {
    /// A selection referencing an application-supplied candidate ID.
    Item(u64),

    /// An owned custom value, potentially repeated in ordered output.
    Custom(String),
}

/// Stored trigger configuration with separate key and text-event behavior.
///
/// Defaults are Enter enabled, comma/Tab disabled. Comma and Tab characters can
/// delimit multi-character text events; current Enter/Tab key dispatch is
/// independent of the stored switches described by those fields.
#[derive(Debug, Clone, Copy)]
pub struct TagTriggerKeys {
    /// Stored Enter preference, true by default.
    ///
    /// The current Enter key handler does not consult this flag.
    pub enter: bool,

    /// Enables direct creation for a single comma text event and comma splitting
    /// for longer text events. False by default.
    pub comma: bool,

    /// Enables Tab-character splitting inside longer text events; false by default.
    ///
    /// The current Tab key handler still closes the popup and retires delegation
    /// without consulting this flag.
    pub tab: bool,
}

impl Default for TagTriggerKeys {
    /// Selects Enter=true, comma=false and Tab=false without installing an input owner.
    fn default() -> Self {
        Self {
            enter: true,
            comma: false,
            tab:   false,
        }
    }
}

/// Cached chip rect for hit-testing × buttons.
#[derive(Debug, Clone)]
struct ChipRect {
    /// Entry whose matching ordered occurrences a close action removes.
    entry: TagEntry,

    /// Widget-local close region prepared during paint.
    close_rect: RectF,
}

/// Which affordance icon is being interacted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AffordanceIcon {
    /// Select enabled predefined candidates through the existing bulk path.
    SelectAll,

    /// Remove predefined entries while retaining custom values.
    ClearAll,

    /// Toggle the ordinary selection popup.
    Dropdown,
}

/// A row in the popup display list (item or group header).
#[derive(Debug, Clone)]
enum PopupRow {
    /// Nonselectable label inserted before a named group.
    GroupHeader(String),

    /// Candidate ID mapped back to the filtered-item index for interaction.
    Item(u64),
}

// ─────────────────────────────────────────────────────────────────────────────
// Widget
// ─────────────────────────────────────────────────────────────────────────────

/// Retained multi-value control with immediately committed user actions.
///
/// [`new`](Self::new) starts enabled with Full policy, Chips display, SelectOnly
/// creation, no items/selection/placeholder/limit/validator, and duplicate custom
/// tags disabled. Enter defaults true; comma and Tab default false. Bulk icons
/// are considered when more than ten configured items and the current policy
/// permit them.
///
/// Configure owned initial data with builders before installation. The tree
/// installs the real inline TextField; this host retains only its copied relation
/// and owned observations. Use [`set_selection`](Self::set_selection) for pure
/// known-ID projection. Once the inline relation exists, item/policy replacement
/// requires the scoped composite owner rather than mutable peer-widget access.
///
/// Individual toggles/direct custom creation, split input and bulk actions have
/// separate admission paths. Limits and validators are not a universal filter
/// over every path. Popup close does not defer, repeat or revert a selection
/// callback. Field/inline geometry follows ordinary layout and the selected
/// display mode; no second text editor is painted by the host.
pub struct TagInput {
    /// Stable host identity; the real child has its own concrete tree identity.
    id: WidgetInternalId,

    /// Owned predefined candidates, without uniqueness normalization.
    items: Vec<TagItem>,

    /// Committed membership, distinct from ordered duplicate occurrences.
    committed_set: HashSet<TagEntry>,

    /// Committed insertion-order snapshot supplied to readers and callbacks.
    committed_order: Vec<TagEntry>,

    /// Popup/command membership shadow, synchronized by each selection action.
    working_set: HashSet<TagEntry>,

    /// Popup/command order shadow used while the popup is open.
    working_order: Vec<TagEntry>,

    /// Group-sorted filtered candidate IDs, separate from display-header rows.
    filtered_ids: Vec<u64>,

    /// Whether the host's ordinary selection popup is open.
    popup_open: bool,

    /// Highlighted candidate index, not a group-aware display-row index.
    highlighted_index: Option<usize>, // index into filtered_ids

    /// Current popup row offset used by the existing paint/input paths.
    popup_scroll_row: usize,

    /// Configured chips, count or summary presentation.
    display_mode: TagDisplayMode,

    /// Operation policy, independent of effective availability.
    policy: TagInputPolicy,

    /// Host availability value applied through the existing tree policy owner.
    enabled: bool,

    /// Optional membership-count bound used by individual addition paths.
    max_selections: Option<usize>,

    /// Owned closed/empty placeholder caption.
    placeholder: String,

    /// Local focus fact; capture exit remains a separate lifecycle notification.
    focused: bool,

    /// Local host capture fact used to classify composite tag commands.
    in_capture: bool,

    /// Stored popup/inline and unmatched-entry mode.
    tag_creation_mode: TagCreationMode,

    /// Stored key/text delimiter switches with path-specific consumption.
    trigger_keys: TagTriggerKeys,

    /// Capture-free function pointer used by direct custom-tag validation.
    tag_validator: Option<fn(&str) -> bool>,

    /// Whether custom creation may append an already-present ordered value.
    allow_duplicate_tags: bool,

    /// Owned callback invoked with the current committed ordered slice.
    on_change: Option<Box<dyn FnMut(&[TagEntry])>>,

    /// Last control height from ordinary layout, in logical units.
    control_height: f32,

    /// Last control width used by host and popup hit regions.
    last_layout_width: f32,

    /// Layout-reserved width for dropdown and optional bulk affordances.
    affordance_width: f32,

    /// Existing vertical scrollbar drag/hover model for the popup.
    scrollbar_v: ScrollbarV,

    /// Paint-prepared widget-local close hit regions; no child-widget references.
    chip_rects: Cell<Vec<ChipRect>>,

    /// Copied composite relation, initial props and owned text observations.
    inline_input: CompositeEditorState,

    /// Layout-owned inline start/width when that presentation is visible.
    inline_span: Option<(f32, f32)>,

    /// Layout-owned local text-cursor region, distinct from the host shell.
    inline_cursor_rect: Option<RectF>,

    /// Number of ordered chips admitted by the last layout.
    visible_chip_count: usize,

    /// Layout-owned start/width of the overflow-count badge.
    overflow_badge_span: Option<(f32, f32)>,

    /// Host layout demand; ordinary layout clears it after recomputing spans.
    inline_layout_dirty: bool,

    /// Visual-only suffix associated with the current highlighted source.
    ghost_completion: Option<String>,

    /// Observed document revision, candidate ID and label qualifying the ghost source.
    ghost_source: Option<(Option<u64>, Option<u64>, String)>,

    /// Host validation signal consumed by the ordinary chrome recipe.
    validation_error: bool,

    /// Duplicate feedback entry and its last-event-based start timestamp.
    chip_flash: Option<(TagEntry, u64)>,

    /// Latest event-time sample used for flash start/retirement; not an Update clock.
    last_frame_ms: u64,

    /// Configured item-count threshold for the two Full-policy bulk icons.
    select_all_threshold: usize,

    /// Group-aware popup display rows, including noninteractive headers.
    popup_rows: Vec<PopupRow>,

    /// Hovered host affordance.
    hovered_icon: Option<AffordanceIcon>,

    /// Pressed host affordance, cleared by its normal terminal owners.
    pressed_icon: Option<AffordanceIcon>,

    /// Entry whose close region is currently hovered.
    hovered_close: Option<TagEntry>,
}

/// Closed host continuation within the engine's original composite dispatch.
pub(crate) enum CompositeTagContinuation {
    /// Finish entry after the real child has been seeded and observed.
    Entry,

    /// Finish retirement without requiring another live text observation.
    Retire {
        /// Final handled disposition of the originating lifecycle/key path.
        handled: bool,
    },

    /// Apply a host key command after current observation/activity.
    Key {
        /// Original key classification, without a second event dispatch.
        code: KeyCode,
    },

    /// Consume an ordinary delegated input reply and its narrow host follow-up.
    Input {
        /// Rebuild popup filtering/ghost from the accepted observation.
        refilter: bool,

        /// Clear the host validation signal after accepted ordinary input.
        clear_validation: bool,

        /// Preserve a handled host disposition even when the child did no edit.
        force_handled: bool,
    },

    /// Finish the named post-command child clear without replaying selection.
    Clear {
        /// Refilter after the accepted clear.
        refilter: bool,

        /// Retained earlier-emission flag, not consulted by this continuation.
        emitted: bool,
    },

    /// Attempt direct custom creation before an optional final clear.
    Create {
        /// Refilter after the final child clear when requested.
        refilter: bool,
    },

    /// Process one owned multi-character text payload through the bulk path.
    Split {
        /// Original text used for configured delimiter splitting.
        text: String,
    },
}

impl TagInput {
    /// Selects the real inline child's shared text presentation before binding.
    ///
    /// Changes only owned construction props; it creates no child widget or
    /// active editing session.
    ///
    /// # Panics
    /// Panics if the inline composite relation has already been registered.
    pub fn with_smooth_caret_prototype(mut self, enabled: bool) -> Self {
        self.inline_input
            .set_initial_motion(enabled)
            .expect("composite presentation is a construction property");
        self
    }

    /// Copies construction props and selects the ordinary input-chrome child palette.
    pub(crate) fn composite_seed(&self) -> CompositeEditorSeed {
        let mut seed = self.inline_input.construction_seed();
        seed.palette = crate::widgets::composite_edit_host::CompositeEditorPalette::InputChrome;
        seed
    }

    /// Borrows only the copied opaque relation handle, never child widget state.
    pub(crate) fn composite_id(&self) -> Option<&CompositeEditorId> {
        self.inline_input.id.as_ref()
    }

    /// Registers the one copied host/child relation without replacing an existing binding.
    pub(crate) fn composite_bind(&mut self, id: CompositeEditorId, child: NodeId) -> bool {
        self.inline_input.bind(id, child)
    }

    /// Admits active text delegation only for local capture, interaction policy and a real inline span.
    pub(crate) fn composite_active(&self) -> bool {
        self.in_capture && self.can_interact() && self.inline_span.is_some()
    }

    /// Reports whether enabled layout currently exposes an inline span.
    pub(crate) fn composite_visible(&self) -> bool {
        self.enabled && self.inline_span.is_some()
    }

    /// Supplies the child operation's existing enabled policy; read-only is not synthesized here.
    pub(crate) fn composite_policy(&self) -> crate::core::text_edit_policy::TextEditPolicy {
        crate::core::text_edit_policy::TextEditPolicy {
            enabled:   self.can_interact(),
            read_only: false,
        }
    }

    /// Absorbs an exact owned reply and requalifies an existing ghost source when applied.
    pub(crate) fn composite_observe(&mut self, reply: &CompositeEditReply) -> bool {
        let applied = self.inline_input.absorb(reply);

        if applied && self.ghost_completion.is_some() {
            self.set_ghost_completion(self.ghost_completion.clone());
        }

        applied
    }

    /// Reads the host's presentation-source revision without changing editor state.
    pub(crate) fn composite_presentation_revision(&self) -> u64 {
        self.inline_input.presentation_revision()
    }

    /// Associates a ghost suffix with the observed document revision and highlighted candidate.
    fn set_ghost_completion(&mut self, ghost: Option<String>) {
        let source = ghost.as_ref().map(|_| {
            let id = self.highlighted_index.and_then(|index| self.filtered_ids.get(index)).copied();
            let label = id
                .and_then(|id| self.items.iter().find(|item| item.id == id))
                .map(|item| item.label.clone())
                .unwrap_or_default();
            (self.inline_input.snapshot.as_ref().map(|snapshot| snapshot.revision), id, label)
        });

        if self.ghost_completion != ghost || self.ghost_source != source {
            self.inline_input.change_presentation_source();
            self.ghost_completion = ghost;
            self.ghost_source = source;
        }
    }

    /// Applies an owner-admitted item replacement and refilters the owned observation.
    pub(crate) fn composite_set_items(&mut self, items: Vec<TagItem>) {
        self.items = items;
        self.refilter_from_input();
    }

    /// Applies an owner-admitted policy, closes the popup and refilters without a selection callback.
    pub(crate) fn composite_set_policy(&mut self, policy: TagInputPolicy) {
        self.policy = policy;
        self.popup_open = false;
        self.refilter_from_input();
    }

    /// Stages one closed request for the current composite dispatch and reports admission.
    fn request_inline(&self, cx: &mut EventContext, operation: CompositeEditOperation, continuation: CompositeTagContinuation) -> bool {
        cx.request_composite_edit(operation, CompositeHostContinuation::Tag(continuation)).is_ok()
    }

    /// Names the post-command child clear and its final host continuation.
    fn final_clear(refilter: bool, emitted: bool) -> CompositeHostStep {
        CompositeHostStep::Final {
            operation:    CompositeEditOperation::ClearAfterTagCommand,
            continuation: CompositeHostContinuation::Tag(CompositeTagContinuation::Clear { refilter, emitted }),
        }
    }

    /// Names forwarding of the engine's original current input and its host follow-up.
    fn final_input(refilter: bool, force_handled: bool) -> CompositeHostStep {
        CompositeHostStep::Final {
            operation:    CompositeEditOperation::ForwardCurrentInput,
            continuation: CompositeHostContinuation::Tag(CompositeTagContinuation::Input {
                refilter,
                clear_validation: false,
                force_handled,
            }),
        }
    }

    /// Consumes an owned composite reply before the selected host action.
    ///
    /// Retirement terminates directly. Other continuations require an enabled host
    /// and accepted current observation. Split input adds through its existing bulk
    /// path, publishes once, then requests the named child clear.
    pub(crate) fn resume_composite(&mut self, cx: &mut EventContext, continuation: CompositeTagContinuation, reply: CompositeEditReply) -> CompositeHostStep {
        // Retirement terminates directly; other stages need an enabled host and current owned reply.
        if let CompositeTagContinuation::Retire { handled } = continuation {
            return CompositeHostStep::Done { handled };
        }

        if !self.enabled {
            return CompositeHostStep::Done { handled: false };
        }

        if !self.composite_observe(&reply) {
            return CompositeHostStep::Done { handled: reply.handled };
        }

        match continuation {
            CompositeTagContinuation::Entry => {
                if self.tag_creation_mode != TagCreationMode::FreeFormOnly {
                    self.open_popup();
                }
                CompositeHostStep::Done { handled: true }
            }
            CompositeTagContinuation::Key { code } => self.resume_inline_key(cx, code),
            CompositeTagContinuation::Input {
                refilter,
                clear_validation,
                force_handled,
            } => {
                if refilter {
                    self.refilter_from_input();
                }
                if clear_validation {
                    self.validation_error = false;
                }
                CompositeHostStep::Done {
                    handled: force_handled || reply.handled,
                }
            }
            CompositeTagContinuation::Clear { refilter, .. } => {
                if refilter {
                    self.refilter_from_input();
                }
                CompositeHostStep::Done { handled: true }
            }
            CompositeTagContinuation::Create { refilter } => {
                if self.try_create_tag() {
                    Self::final_clear(refilter, true)
                } else {
                    CompositeHostStep::Done { handled: true }
                }
            }
            CompositeTagContinuation::Split { text } => {
                let delimiters = [
                    if self.trigger_keys.comma { ',' } else { '\0' },
                    if self.trigger_keys.tab { '\t' } else { '\0' },
                ];

                for segment in text.split(|c| delimiters.contains(&c)) {
                    let trimmed = segment.trim();
                    if trimmed.is_empty() {
                        continue;
                    }

                    if let Some(item) = self.items.iter().find(|item| item.label.eq_ignore_ascii_case(trimmed) && item.enabled) {
                        let entry = TagEntry::Item(item.id);
                        if !self.working_set.contains(&entry) {
                            self.working_set.insert(entry.clone());
                            self.working_order.push(entry);
                        }
                    } else if matches!(self.tag_creation_mode, TagCreationMode::Hybrid | TagCreationMode::FreeFormOnly) {
                        let entry = TagEntry::Custom(trimmed.to_owned());
                        if self.allow_duplicate_tags || !self.working_set.contains(&entry) {
                            self.working_set.insert(entry.clone());
                            self.working_order.push(entry);
                        }
                    }
                }

                self.committed_set = self.working_set.clone();
                self.committed_order = self.working_order.clone();
                self.fire_on_change();

                Self::final_clear(true, true)
            }
            CompositeTagContinuation::Retire { .. } => unreachable!(),
        }
    }

    /// Classifies host keys after current child observation/activity, without redispatch.
    fn resume_inline_key(&mut self, cx: &mut EventContext, code: KeyCode) -> CompositeHostStep {
        match code {
            KeyCode::Enter => self.handle_enter(cx),
            KeyCode::Tab => {
                if self.popup_open {
                    self.close_popup_commit();
                }

                CompositeHostStep::Final {
                    operation:    CompositeEditOperation::RetireDelegation,
                    continuation: CompositeHostContinuation::Tag(CompositeTagContinuation::Retire { handled: false }),
                }
            }
            KeyCode::Down => {
                if self.popup_open {
                    self.highlight_next_enabled();
                    self.ensure_highlight_visible();
                    self.recompute_ghost();
                } else if self.tag_creation_mode != TagCreationMode::FreeFormOnly {
                    self.open_popup();
                }

                CompositeHostStep::Done { handled: true }
            }
            KeyCode::Up => {
                if self.popup_open {
                    self.highlight_prev_enabled();
                    self.ensure_highlight_visible();
                    self.recompute_ghost();
                } else if self.tag_creation_mode != TagCreationMode::FreeFormOnly {
                    self.open_popup();
                    if let Some(index) = self
                        .filtered_ids
                        .iter()
                        .rposition(|id| self.items.iter().any(|item| item.id == *id && item.enabled))
                    {
                        self.highlighted_index = Some(index);
                        self.ensure_highlight_visible();
                    }
                }

                CompositeHostStep::Done { handled: true }
            }
            KeyCode::Backspace if self.inline_input.text().is_empty() => CompositeHostStep::Done { handled: true },
            KeyCode::Backspace | KeyCode::Delete => Self::final_input(true, true),
            KeyCode::Home | KeyCode::End | KeyCode::Left | KeyCode::Right => Self::final_input(false, true),
            KeyCode::PageDown if self.popup_open => {
                self.highlighted_index = Some((self.highlighted_index.unwrap_or(0) + self.visible_rows()).min(self.filtered_ids.len().saturating_sub(1)));
                self.ensure_highlight_visible();
                self.recompute_ghost();
                CompositeHostStep::Done { handled: true }
            }
            KeyCode::PageUp if self.popup_open => {
                self.highlighted_index = Some(self.highlighted_index.unwrap_or(0).saturating_sub(self.visible_rows()));
                self.ensure_highlight_visible();
                self.recompute_ghost();
                CompositeHostStep::Done { handled: true }
            }
            _ => Self::final_input(false, false),
        }
    }

    /// Constructs an empty enabled host with owned initial props and no child widget.
    ///
    /// Uses the defaults described on [`TagInput`]. Installation of the real inline
    /// TextField belongs to the ordinary tree construction owner.
    pub fn new() -> Self {
        Self {
            id:                   WidgetInternalId::new(),
            items:                Vec::new(),
            committed_set:        HashSet::new(),
            committed_order:      Vec::new(),
            working_set:          HashSet::new(),
            working_order:        Vec::new(),
            filtered_ids:         Vec::new(),
            popup_open:           false,
            highlighted_index:    None,
            popup_scroll_row:     0,
            display_mode:         TagDisplayMode::default(),
            policy:               TagInputPolicy::default(),
            enabled:              true,
            max_selections:       None,
            placeholder:          String::new(),
            focused:              false,
            in_capture:           false,
            tag_creation_mode:    TagCreationMode::SelectOnly,
            trigger_keys:         TagTriggerKeys::default(),
            tag_validator:        None,
            allow_duplicate_tags: false,
            on_change:            None,
            control_height:       0.0,
            last_layout_width:    0.0,
            affordance_width:     20.0,
            scrollbar_v:          ScrollbarV::new(),
            chip_rects:           Cell::new(Vec::new()),
            inline_input:         Self::make_inline_input(),
            inline_span:          None,
            inline_cursor_rect:   None,
            visible_chip_count:   0,
            overflow_badge_span:  None,
            inline_layout_dirty:  true,
            ghost_completion:     None,
            ghost_source:         None,
            validation_error:     false,
            chip_flash:           None,
            last_frame_ms:        0,
            select_all_threshold: 10,
            popup_rows:           Vec::new(),
            hovered_icon:         None,
            pressed_icon:         None,
            hovered_close:        None,
        }
    }

    // ── Builders ──

    /// Replaces initial candidates and refilters the host's current owned query.
    ///
    /// Call before [`with_selection`](Self::with_selection) so its IDs resolve against
    /// this list. Existing selection is not pruned or normalized by this builder.
    pub fn with_items(mut self, items: Vec<TagItem>) -> Self {
        self.items = items;
        self.refilter_from_input();
        self
    }

    /// Seeds known predefined IDs in first-occurrence order, without a callback.
    ///
    /// Drops unknown/duplicate IDs, permits known disabled items and ignores the
    /// user-selection maximum. Replaces committed/working membership and order;
    /// custom entries cannot be supplied through this item-ID API.
    pub fn with_selection(mut self, ids: &[u64]) -> Self {
        (self.committed_set, self.committed_order) = self.normalized_selection(ids);
        self.working_set = self.committed_set.clone();
        self.working_order = self.committed_order.clone();
        self
    }

    /// Builds known-ID membership and first-occurrence order without enabled/max filtering.
    fn normalized_selection(&self, ids: &[u64]) -> (HashSet<TagEntry>, Vec<TagEntry>) {
        let mut selected = HashSet::new();
        let mut order = Vec::new();

        for &id in ids {
            let entry = TagEntry::Item(id);
            if self.items.iter().any(|it| it.id == id) && selected.insert(entry.clone()) {
                order.push(entry);
            }
        }

        (selected, order)
    }

    /// Replaces selection with known item IDs without an edit or callback.
    ///
    /// Keeps first-occurrence order, drops unknown/duplicate IDs, permits disabled
    /// known items and applies no user-selection maximum. Equal normalized order
    /// returns false without changing state or invalidation.
    ///
    /// A change replaces committed/working membership and order together, marks
    /// inline layout dirty, reports layout invalidation and returns true. The
    /// registered child, query, history, popup and interaction state are preserved;
    /// no refilter or child operation runs.
    pub fn set_selection(&mut self, ids: &[u64], invalidation: &mut WidgetInvalidation) -> bool {
        let (selected, order) = self.normalized_selection(ids);

        if order == self.committed_order {
            return false;
        }

        self.committed_set = selected;
        self.committed_order = order;
        self.working_set = self.committed_set.clone();
        self.working_order = self.committed_order.clone();
        self.inline_layout_dirty = true;
        invalidation.invalidate_layout();

        true
    }

    /// Stores the initial operation policy without running a mounted property transaction.
    pub fn with_policy(mut self, policy: TagInputPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// Stores initial availability independently of the operation policy.
    ///
    /// Mounted changes use the owning tree's
    /// [enabled request](crate::core::widget_tree::WidgetTree::request_widget_enabled),
    /// which retains ordinary interaction/session retirement.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Reads this host's applied availability value, independently of operation policy.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Applies availability and clears local transients on disable; engine domains remain external.
    pub(crate) fn apply_availability_policy(&mut self, enabled: bool) {
        self.enabled = enabled;

        if enabled {
            self.inline_layout_dirty |= self.shows_inline_input();
            return;
        }

        self.inline_layout_dirty |= self.inline_span.is_some();
        self.focused = false;
        self.in_capture = false;
        if self.popup_open {
            self.close_popup_commit();
        }

        self.scrollbar_v.end_drag();
        self.set_ghost_completion(None);
        self.validation_error = false;
        self.chip_flash = None;
        self.hovered_icon = None;
        self.pressed_icon = None;
        self.hovered_close = None;
    }

    /// Selects chips, count or summary presentation for ordinary layout/paint.
    pub fn with_display_mode(mut self, mode: TagDisplayMode) -> Self {
        self.display_mode = mode;
        self
    }

    /// Stores a membership-count bound for individual additions.
    ///
    /// Individual item toggles and direct custom creation check it; it does not prune
    /// existing values or constrain ID projection, Select All or split-input paths.
    /// Repeated ordered custom entries and unique membership are different counts.
    pub fn with_max_selections(mut self, max: usize) -> Self {
        self.max_selections = Some(max);
        self
    }

    /// Copies the caption used when the existing empty/closed placeholder condition holds.
    pub fn with_placeholder(mut self, text: &str) -> Self {
        self.placeholder = text.to_string();
        self
    }

    /// Installs an owned callback receiving the complete committed ordered slice.
    ///
    /// User actions publish immediately; Enter/create/split callbacks occur before
    /// the named child clear and any final refilter. Bulk helpers can notify even if
    /// membership was already unchanged. Programmatic ID projection and popup close
    /// do not invoke this callback. Copy entries if they must outlive the borrowed slice.
    pub fn on_change(mut self, cb: impl FnMut(&[TagEntry]) + 'static) -> Self {
        self.on_change = Some(Box::new(cb));
        self
    }

    /// Stores the popup/inline and unmatched-entry mode without clearing items or selection.
    pub fn with_tag_creation(mut self, mode: TagCreationMode) -> Self {
        self.tag_creation_mode = mode;
        self
    }

    /// Stores path-specific trigger preferences without changing current input ownership.
    ///
    /// See [`TagTriggerKeys`] for the distinction between text delimiters and the
    /// current Enter/Tab key handlers.
    pub fn with_trigger_keys(mut self, keys: TagTriggerKeys) -> Self {
        self.trigger_keys = keys;
        self
    }

    /// Installs a capture-free `fn(&str) -> bool` for direct custom-tag creation.
    ///
    /// The direct path trims first; false retains the draft and sets the host error
    /// signal. The split-input path does not call this validator. Capturing closures
    /// cannot be stored in this function-pointer slot.
    pub fn with_tag_validator(mut self, f: fn(&str) -> bool) -> Self {
        self.tag_validator = Some(f);
        self
    }

    /// Allows repeated equal custom values in ordered creation/split output when true.
    ///
    /// Membership remains a set; counts and limits therefore need not match ordered
    /// length. Closing a matching chip removes all equal ordered occurrences. The
    /// predefined-item normalization rules are unchanged.
    pub fn with_allow_duplicate_tags(mut self, allow: bool) -> Self {
        self.allow_duplicate_tags = allow;
        self
    }

    // ── Setters ──

    /// Replaces candidates before the inline composite relation has been registered.
    ///
    /// On success, refilters the owned query without pruning selection or emitting a
    /// selection callback. Once the relation exists, returns
    /// [`CompositeEditOutcome::OwnerContextRequired`] before changing state.
    ///
    /// Mounted callers use
    /// [`CompositeEditorOwnerContext::set_tag_items`](crate::core::composite_text_edit::CompositeEditorOwnerContext::set_tag_items)
    /// inside [`ScreenContext::with_composite_editors`](crate::core::app::ScreenContext::with_composite_editors)
    /// at its admitted post-route flush boundary, with the exact current relation.
    pub fn set_items(&mut self, items: Vec<TagItem>) -> Result<(), CompositeEditOutcome> {
        if self.inline_input.id.is_some() {
            return Err(CompositeEditOutcome::OwnerContextRequired);
        }

        self.composite_set_items(items);

        Ok(())
    }

    /// Sets policy, closes the popup and refilters before inline relation registration.
    ///
    /// Once the relation exists, returns [`CompositeEditOutcome::OwnerContextRequired`]
    /// before mutation. Mounted callers use
    /// [`CompositeEditorOwnerContext::set_tag_policy`](crate::core::composite_text_edit::CompositeEditorOwnerContext::set_tag_policy)
    /// inside [`ScreenContext::with_composite_editors`](crate::core::app::ScreenContext::with_composite_editors);
    /// that owner retains current-relation checks and delegation retirement.
    pub fn set_policy(&mut self, policy: TagInputPolicy) -> Result<(), CompositeEditOutcome> {
        if self.inline_input.id.is_some() {
            return Err(CompositeEditOutcome::OwnerContextRequired);
        }

        self.composite_set_policy(policy);

        Ok(())
    }

    // ── Selection API ──

    /// Allocates predefined item IDs from committed order, omitting every custom entry.
    ///
    /// Performs no sorting, callback, refilter or text-child operation.
    pub fn committed_ids(&self) -> Vec<u64> {
        self.committed_order
            .iter()
            .filter_map(|e| if let TagEntry::Item(id) = e { Some(*id) } else { None })
            .collect()
    }

    /// Borrows the complete committed ordered selection, including custom entries.
    ///
    /// Does not allocate or deduplicate repeated ordered custom values.
    pub fn committed_entries(&self) -> &[TagEntry] {
        &self.committed_order
    }

    // ── Internal ──

    /// Creates owned left-aligned/unrestricted initial props, not a TextField widget.
    fn make_inline_input() -> CompositeEditorState {
        CompositeEditorState::new(TextAlign::Left, CompositeEditorFilter::Any)
    }

    /// Rebuilds filter, group rows, highlight and source-associated ghost from owned text.
    fn refilter_from_input(&mut self) {
        self.inline_layout_dirty = true;
        let query = self.inline_input.text().to_lowercase();
        self.filtered_ids = if query.is_empty() {
            self.items.iter().map(|i| i.id).collect()
        } else {
            self.items.iter().filter(|i| i.label.to_lowercase().contains(&query)).map(|i| i.id).collect()
        };

        // Sort by group
        let items_ref = &self.items;
        self.filtered_ids.sort_by(|a, b| {
            let ga = items_ref.iter().find(|it| it.id == *a).and_then(|it| it.group.as_deref());
            let gb = items_ref.iter().find(|it| it.id == *b).and_then(|it| it.group.as_deref());
            ga.cmp(&gb)
        });

        // Rebuild popup display rows
        self.popup_rows = self.build_popup_rows();

        // Reset highlight to first enabled match
        self.highlighted_index = None;
        for (i, &id) in self.filtered_ids.iter().enumerate() {
            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                if item.enabled {
                    self.highlighted_index = Some(i);
                    break;
                }
            }
        }

        self.recompute_ghost();

        // Clamp scroll
        let max = self.max_scroll_row();
        if self.popup_scroll_row > max {
            self.popup_scroll_row = max;
        }
    }

    /// Projects a case-insensitive prefix suffix from the highlighted source without editing text.
    fn recompute_ghost(&mut self) {
        let query = self.inline_input.text();
        if query.is_empty() {
            self.set_ghost_completion(None);
            return;
        }

        if let Some(idx) = self.highlighted_index {
            if idx < self.filtered_ids.len() {
                let id = self.filtered_ids[idx];
                if let Some(item) = self.items.iter().find(|it| it.id == id) {
                    if item.label.to_lowercase().starts_with(&query.to_lowercase()) {
                        let suffix: String = item.label.chars().skip(query.chars().count()).collect();
                        self.set_ghost_completion(if suffix.is_empty() { None } else { Some(suffix) });
                        return;
                    }
                }
            }
        }

        self.set_ghost_completion(None);
    }

    /// Toggles one item and publishes immediately; enabled/max checks apply to additions.
    fn toggle_item(&mut self, id: u64) -> bool {
        let entry = TagEntry::Item(id);

        if self.working_set.contains(&entry) {
            self.working_set.remove(&entry);
            self.working_order.retain(|x| *x != entry);
        } else {
            if let Some(max) = self.max_selections {
                if self.working_set.len() >= max {
                    return false;
                }
            }

            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                if !item.enabled {
                    return false;
                }
            }
            self.working_set.insert(entry.clone());
            self.working_order.push(entry);
        }

        // Immediate commit — each toggle is an explicit user action
        self.committed_set = self.working_set.clone();
        self.committed_order = self.working_order.clone();
        self.fire_on_change();

        true
    }

    /// Removes all equal ordered occurrences and synchronizes membership before notifying.
    fn remove_chip(&mut self, entry: &TagEntry) {
        self.committed_set.remove(entry);
        self.committed_order.retain(|x| x != entry);
        self.working_set = self.committed_set.clone();
        self.working_order = self.committed_order.clone();
        self.fire_on_change();
    }

    /// Marks host layout demand and notifies with the current committed ordered slice.
    fn fire_on_change(&mut self) {
        self.inline_layout_dirty = true;
        if let Some(ref mut cb) = self.on_change {
            cb(&self.committed_order);
        }
    }

    /// Opens an enabled permitted list popup, cloning the already committed selection.
    fn open_popup(&mut self) {
        // An open list needs enabled list-mode and a permitted operation policy.
        if !self.enabled || self.tag_creation_mode == TagCreationMode::FreeFormOnly {
            return;
        }

        if matches!(self.policy, TagInputPolicy::Locked | TagInputPolicy::ReadOnly) {
            return;
        }

        self.working_set = self.committed_set.clone();
        self.working_order = self.committed_order.clone();
        self.refilter_from_input();
        self.popup_open = true;
        self.popup_scroll_row = 0;
    }

    /// Closes popup presentation and ghost only; selections were already committed.
    fn close_popup_commit(&mut self) {
        self.inline_layout_dirty = true;
        // Toggle/create already committed immediately — nothing extra to commit
        self.popup_open = false;
        self.set_ghost_completion(None);
    }

    /// Counts group-aware display rows, capped at eight.
    fn visible_rows(&self) -> usize {
        let max_rows = 8;
        self.popup_rows.len().min(max_rows)
    }

    /// Derives an open popup surface when rows or nonempty query require one.
    fn popup_geometry(&self, rect: RectF) -> Option<PopupGeometry> {
        if !self.popup_open {
            return None;
        }

        let rows = self.visible_rows();
        if rows == 0 && self.inline_input.text().is_empty() {
            return None;
        }

        Some(PopupGeometry::from_rects(rect, RectF::new(rect.x, rect.bottom(), rect.width, rows.max(1) as f32 * ROW_HEIGHT)))
    }

    /// Computes the existing scroll bound from filtered-item count, not header-row count.
    fn max_scroll_row(&self) -> usize {
        self.filtered_ids.len().saturating_sub(self.visible_rows())
    }

    /// Adjusts popup offset around the highlighted filtered-item index.
    fn ensure_highlight_visible(&mut self) {
        let Some(idx) = self.highlighted_index else {
            return;
        };

        let visible = self.visible_rows();
        if idx < self.popup_scroll_row {
            self.popup_scroll_row = idx;
        } else if idx >= self.popup_scroll_row + visible {
            self.popup_scroll_row = idx + 1 - visible;
        }
    }

    /// Moves forward to an enabled filtered item, without wrapping at the end.
    fn highlight_next_enabled(&mut self) {
        if self.filtered_ids.is_empty() {
            return;
        }

        let start = self.highlighted_index.map(|i| i + 1).unwrap_or(0);
        for i in start..self.filtered_ids.len() {
            let id = self.filtered_ids[i];
            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                if item.enabled {
                    self.highlighted_index = Some(i);
                    return;
                }
            }
        }
    }

    /// Moves backward to an enabled filtered item, without wrapping at the start.
    fn highlight_prev_enabled(&mut self) {
        if self.filtered_ids.is_empty() {
            return;
        }
        let start = match self.highlighted_index {
            Some(0) | None => return,
            Some(i) => i - 1,
        };

        for i in (0..=start).rev() {
            let id = self.filtered_ids[i];
            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                if item.enabled {
                    self.highlighted_index = Some(i);
                    return;
                }
            }
        }
    }

    /// Maps a local display-row hit back to a filtered-item index; headers return none.
    fn popup_row_hit(&self, local_x: f32, local_y: f32) -> Option<usize> {
        let popup_top = self.control_height;
        let popup_bottom = popup_top + self.visible_rows() as f32 * ROW_HEIGHT;
        if !(local_x >= 0.0 && local_x < self.last_layout_width && local_y >= popup_top && local_y < popup_bottom) {
            return None;
        }

        let local_row = ((local_y - popup_top) / ROW_HEIGHT) as usize;
        let display_idx = self.popup_scroll_row + local_row;
        if display_idx >= self.popup_rows.len() {
            return None;
        }

        match &self.popup_rows[display_idx] {
            PopupRow::Item(id) => self.filtered_ids.iter().position(|fid| fid == id),
            PopupRow::GroupHeader(_) => None,
        }
    }

    /// Compares filtered-item count with the visible display-row count.
    fn needs_scrollbar(&self) -> bool {
        self.filtered_ids.len() > self.visible_rows()
    }

    /// Allocates an entry label, using `?` when a predefined ID is no longer present.
    fn label_for_entry(&self, entry: &TagEntry) -> String {
        match entry {
            TagEntry::Item(id) => self
                .items
                .iter()
                .find(|it| it.id == *id)
                .map(|it| it.label.clone())
                .unwrap_or_else(|| "?".to_string()),
            TagEntry::Custom(s) => s.clone(),
        }
    }

    /// Attempts direct trimmed custom creation with validator, duplicate and membership-limit checks.
    ///
    /// Rejection keeps the current draft. Success publishes before the caller's
    /// named child clear; the bulk split path does not call this helper.
    fn try_create_tag(&mut self) -> bool {
        let text = self.inline_input.text().trim().to_string();
        // Direct creation first rejects an empty trimmed value.
        if text.is_empty() {
            return false;
        }

        // Only this direct path applies the configured function-pointer validator.
        if let Some(validator) = self.tag_validator {
            if !validator(&text) {
                self.validation_error = true;
                return false;
            }
        }

        let entry = TagEntry::Custom(text);
        // Duplicate admission uses membership; ordered output may retain repeated values when allowed.
        if !self.allow_duplicate_tags {
            let set = &self.working_set;
            if set.contains(&entry) {
                self.chip_flash = Some((entry, self.last_frame_ms));
                return false;
            }
        }

        // The individual creation bound counts unique working membership.
        if let Some(max) = self.max_selections {
            if self.working_set.len() >= max {
                return false;
            }
        }

        // Publish working and committed selections before notifying.
        self.working_set.insert(entry.clone());
        self.working_order.push(entry);
        self.committed_set = self.working_set.clone();
        self.committed_order = self.working_order.clone();
        self.fire_on_change();
        self.validation_error = false;

        true
    }

    /// Resolves Enter against the current highlight/query, then names any required child clear.
    fn handle_enter(&mut self, cx: &mut EventContext) -> CompositeHostStep {
        let input_text = self.inline_input.text().trim().to_string();

        if let Some(idx) = self.highlighted_index {
            // Highlighted item → toggle it
            let emitted = if idx < self.filtered_ids.len() {
                let id = self.filtered_ids[idx];
                self.toggle_item(id)
            } else {
                false
            };

            return Self::final_clear(true, emitted);
        } else if !input_text.is_empty() {
            // No highlight — check case-insensitive exact match against items
            let exact = self
                .items
                .iter()
                .find(|item| item.label.eq_ignore_ascii_case(&input_text) && item.enabled)
                .map(|item| item.id);

            if let Some(id) = exact {
                let emitted = self.toggle_item(id);
                return Self::final_clear(true, emitted);
            } else if matches!(self.tag_creation_mode, TagCreationMode::Hybrid | TagCreationMode::FreeFormOnly) {
                if self.try_create_tag() {
                    return Self::final_clear(true, true);
                }

                self.refilter_from_input();
            }
        } else {
            // Empty input closes popup presentation; selection was already committed.
            if self.popup_open {
                self.close_popup_commit();
            }
            cx.release_keyboard_capture();
        }

        CompositeHostStep::Done { handled: true }
    }

    /// Builds ordered popup item/header rows from the group-sorted filtered IDs.
    fn build_popup_rows(&self) -> Vec<PopupRow> {
        let mut rows = Vec::new();
        let mut last_group: Option<&str> = None;

        for &id in &self.filtered_ids {
            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                let current_group = item.group.as_deref();
                if current_group != last_group && current_group.is_some() {
                    rows.push(PopupRow::GroupHeader(current_group.unwrap().to_string()));
                    last_group = current_group;
                }
                rows.push(PopupRow::Item(id));
            }
        }

        rows
    }

    /// Admits bulk icons only above the item threshold, in Full and non-FreeForm mode.
    fn show_action_icons(&self) -> bool {
        self.items.len() > self.select_all_threshold && matches!(self.policy, TagInputPolicy::Full) && self.tag_creation_mode != TagCreationMode::FreeFormOnly
    }

    /// Adds all enabled predefined items through the bulk path, then notifies once.
    fn select_all_enabled(&mut self) {
        for item in &self.items {
            if item.enabled {
                let entry = TagEntry::Item(item.id);
                if !self.working_set.contains(&entry) {
                    self.working_set.insert(entry.clone());
                    self.working_order.push(entry);
                }
            }
        }

        self.committed_set = self.working_set.clone();
        self.committed_order = self.working_order.clone();
        self.fire_on_change();
    }

    /// Removes all predefined entries, retaining custom order, then notifies once.
    fn clear_all(&mut self) {
        // Remove only Item entries (preserve Custom tags)
        self.working_order.retain(|e| matches!(e, TagEntry::Custom(_)));
        self.working_set = self.working_order.iter().cloned().collect();
        self.committed_set = self.working_set.clone();
        self.committed_order = self.working_order.clone();
        self.fire_on_change();
    }

    /// Tests the cached control-height and right-side affordance regions.
    fn hit_test_affordance(&self, local_x: f32, local_y: f32) -> Option<AffordanceIcon> {
        // Affordances require the control band and a mode that exposes them.
        if local_y < 0.0 || local_y >= self.control_height {
            return None;
        }

        if self.tag_creation_mode == TagCreationMode::FreeFormOnly {
            return None;
        }

        let aff_right = self.last_layout_width;
        let icon_slot = 22.0;

        // Dropdown region (rightmost, always present)
        let combo_aw = if self.show_action_icons() {
            self.affordance_width - icon_slot * 2.0
        } else {
            self.affordance_width
        };
        let dd_start = aff_right - combo_aw;
        if local_x >= dd_start && local_x < aff_right {
            return Some(AffordanceIcon::Dropdown);
        }

        // Select All / Clear All (only when icons shown)
        if self.show_action_icons() {
            let clr_start = aff_right - combo_aw - icon_slot;
            if local_x >= clr_start && local_x < clr_start + icon_slot {
                return Some(AffordanceIcon::ClearAll);
            }

            let sel_start = aff_right - combo_aw - icon_slot * 2.0;
            if local_x >= sel_start && local_x < sel_start + icon_slot {
                return Some(AffordanceIcon::SelectAll);
            }
        }

        None
    }

    /// Combines the enabled flag with Full/ToggleOnly interaction admission.
    fn can_interact(&self) -> bool {
        self.enabled && matches!(self.policy, TagInputPolicy::Full | TagInputPolicy::ToggleOnly)
    }

    /// Selects inline presentation from enabled/capture/mode/query facts.
    fn shows_inline_input(&self) -> bool {
        self.enabled && (self.in_capture || self.tag_creation_mode != TagCreationMode::SelectOnly || !self.inline_input.text().is_empty())
    }

    /// Selects placeholder presentation only for an empty selection under its current mode.
    fn shows_placeholder(&self, selection_empty: bool) -> bool {
        selection_empty && (!self.enabled || (!self.in_capture && self.tag_creation_mode == TagCreationMode::SelectOnly))
    }
}

impl WidgetDowncast for TagInput {
    /// Provides immutable downcasting to the tag-selection host.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Provides mutable downcasting without borrowing the registered text child.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TagInput {
    /// Computes shell/chip/overflow regions and lays out the real inline child by relation.
    ///
    /// An explicit inline span is prepared only in Chips under the current placeholder
    /// and input conditions. Without a span, the existing child layout uses the host
    /// width. Clears host layout demand and synchronizes scrollbar metrics.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let tf = &cx.theme.geometry.text_field;
        let height = cx.theme.field_control_fit().map_or(tf.height, |fit| {
            let typography = &cx.theme.typography;
            let metrics = cx.theme.ui_body(typography.input_font_size).metrics(cx.text_engine);
            let line = crate::core::text_engine::compute_control_line_height(typography.line_height, &metrics, typography.baseline_offset);
            fit.natural_height(line)
        });
        let size = constraints.constrain(Size::new(constraints.max_width, height));
        self.control_height = size.height;
        self.last_layout_width = size.width;

        let icon_slot = 22.0;
        if self.tag_creation_mode == TagCreationMode::FreeFormOnly {
            self.affordance_width = 0.0;
        } else if self.show_action_icons() {
            self.affordance_width = icon_slot * 2.0 + cx.theme.geometry.combo_box.affordance_width;
        } else {
            self.affordance_width = cx.theme.geometry.combo_box.affordance_width;
        }

        let selection = if self.popup_open { &self.working_order } else { &self.committed_order };
        let placeholder = self.shows_placeholder(selection.is_empty());
        let show_inline = self.shows_inline_input();

        self.inline_span = None;
        self.inline_cursor_rect = None;
        self.visible_chip_count = 0;
        self.overflow_badge_span = None;

        if self.display_mode == TagDisplayMode::Chips && !placeholder {
            let ms = &cx.theme.geometry.tag_input;
            let padding = cx.theme.geometry.text_field.padding_x;
            let right = (self.last_layout_width - self.affordance_width).max(0.0);
            let available = (right - 2.0 * padding).max(0.0);
            // INV-276-ARCH3: the existing 60px typing allowance is bounded by
            // actual allocation; neither chips nor the child may overrun it.
            let typing_width = if show_inline { 60.0_f32.min(available) } else { 0.0 };
            let max_x = (right - padding - typing_width).max(padding);
            let font = cx.theme.ui_body(cx.theme.typography.font_size);
            let number = cx.theme.ui_value(font.size);
            let badge_width = if selection.is_empty() {
                0.0
            } else {
                number.shape(cx.text_engine, &format!("+{}", selection.len())).width
            };
            let mut chip_x = padding;
            let mut chip_end = 0.0;
            let mut count = 0;

            for entry in selection {
                let label = self.label_for_entry(entry);
                let width = font.shape(cx.text_engine, &label).width + ms.chip_padding_x * 2.0 + ms.chip_close_size;
                let remaining = selection.len() - count - 1;
                let reserve = if remaining > 0 { ms.chip_gap + badge_width } else { 0.0 };
                if chip_x + width + reserve > max_x {
                    break;
                }

                chip_end = chip_x + width;
                chip_x = chip_end + ms.chip_gap;
                count += 1;
            }

            self.visible_chip_count = count;
            if count < selection.len() {
                let width = number.shape(cx.text_engine, &format!("+{}", selection.len() - count)).width;
                let width = width.min((max_x - chip_x).max(0.0));
                self.overflow_badge_span = Some((chip_x, width));
                chip_end = chip_x + width;
                chip_x = chip_end + ms.chip_gap;
            }

            if show_inline {
                let start = if selection.is_empty() { 0.0 } else { (chip_x - padding).max(chip_end).min(right) };
                self.inline_span = Some((start, (right - start).max(0.0)));
                self.inline_cursor_rect = Some(RectF::new(start, 0.0, (right - start).max(0.0), self.control_height));
            }
        }

        self.inline_layout_dirty = false;

        // Lay out the tree-owned child even when no active inline span exists.
        let (start, width) = self.inline_span.unwrap_or((0.0, size.width));
        self.inline_input
            .layout(cx, Constraints::tight(Size::new(width, self.control_height)), start, 0.0);

        // Sync scrollbar config
        self.scrollbar_v.config.thickness = cx.theme.scrollbar_geom.thickness;
        self.scrollbar_v.config.min_thumb_size = cx.theme.scrollbar_geom.min_thumb_size;
        self.scrollbar_v.config.corner_radius = cx.theme.scrollbar_geom.corner_radius;
        self.scrollbar_v.config.hit_expansion = cx.theme.scrollbar_geom.hit_expansion;

        LayoutResult::fit(size)
    }

    /// Paints the host shell, ordered selection, ghost suffix and affordances.
    ///
    /// Uses current qualified standalone/cell presentation and layout-prepared regions.
    /// The real child text/caret is painted by normal traversal, not by this callback.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let t = cx.theme;
        let ms = &t.geometry.tag_input;
        let aw = self.affordance_width;
        let font_size = t.typography.font_size;
        let font = t.ui_body(font_size);
        let text_padding = t.geometry.text_field.padding_x;

        let state = if !self.enabled {
            ControlChromeState::Disabled
        } else if cx.has_capture() {
            ControlChromeState::Captured
        } else if cx.has_focus_cue() {
            ControlChromeState::Focused
        } else {
            ControlChromeState::Idle
        };
        let standalone = cx.cell_editor_presentation() == crate::core::appearance::CellEditorPresentation::Standalone;
        let style = t.tag_input_chrome(state, self.validation_error, standalone);

        let no_match_creating =
            self.in_capture && self.tag_creation_mode == TagCreationMode::Hybrid && !self.inline_input.text().is_empty() && self.filtered_ids.is_empty();
        let bg_color = if no_match_creating {
            t.colors.accents.background
        } else {
            style.chrome.fill.unwrap_or(t.colors.surfaces.content)
        };

        let body_radius = ms.radius.min(rect.width.max(0.0) * 0.5).min(rect.height.max(0.0) * 0.5);
        let edge = style.chrome.border_width.min(rect.width.max(0.0) * 0.5).min(rect.height.max(0.0) * 0.5);
        let inset = (edge + cx.one_px()).min(rect.width.max(0.0) * 0.5).min(rect.height.max(0.0) * 0.5);
        let body = RectF::new(rect.x + inset, rect.y + inset, (rect.width - inset * 2.0).max(0.0), (rect.height - inset * 2.0).max(0.0));
        let joined = self.popup_geometry(rect).map(|geometry| geometry.snapped(cx.scale_factor));
        let recipe = (joined.is_none() && !no_match_creating && standalone)
            .then(|| t.input_surface_recipe(&style))
            .flatten();

        // The inline editor paints above the host face, within its own text clip.
        let shell_layer = LAYER_CONTENT;
        let face_layer = shell_layer + 2 + u32::from(recipe.is_some());
        let chip_layer = face_layer + 1;
        let detail_layer = chip_layer + 1;
        let text_layer = detail_layer + 2;
        let affordance_layer = face_layer + 1;
        let affordance_feedback_layer = affordance_layer + 1;

        let (affordance_body, affordance_radius, foreground_cue) = if let Some(geometry) = joined {
            let radius = t.chrome_radius(ControlChromeCategory::RecessedEditable, ms.radius, false);
            let edge = if standalone && t.ordinary_control_focus() && t.has_input_surface_recipe(&style) {
                crate::widgets::text_field::graphite_input_edge(cx, geometry.control.width.min(geometry.control.height))
            } else if cx.has_capture() || cx.has_focus_cue() {
                (style.chrome.border_width * cx.scale_factor).round().max(1.0) / cx.scale_factor
            } else {
                cx.one_px()
            };

            cx.scene.begin_clip(geometry.control, None);
            cx.scene.push_path(geometry.fill_outline(radius, edge), bg_color, shell_layer, None);
            cx.scene.push_stroked_path(
                geometry.outline(radius, edge),
                StrokeParams {
                    width: edge.min(geometry.popup.height),
                    ..Default::default()
                },
                style.chrome.border_color,
                shell_layer + 1,
                None,
            );

            let inner_edge = if self.validation_error { cx.one_px() } else { 0.0 };
            if inner_edge > 0.0 {
                cx.scene.push_stroked_path(
                    geometry.outline(radius, edge * 2.0 + inner_edge),
                    StrokeParams {
                        width: inner_edge,
                        ..Default::default()
                    },
                    style.inner_edge,
                    face_layer,
                    None,
                );
            }

            if let Some(divider) = geometry.input_divider(edge + inner_edge, cx.one_px()) {
                let mut path = Path::new();
                path.move_to(divider.x, divider.y);
                path.line_to(divider.right(), divider.y);
                path.line_to(divider.right(), divider.bottom());
                path.line_to(divider.x, divider.bottom());
                path.close();
                cx.scene
                    .push_path(path, t.input_chrome(ControlChromeState::Idle).chrome.border_color, detail_layer, None);
            }
            cx.scene.end_clip();
            (body, (body_radius - inset).max(0.0), None)
        } else if let Some(recipe) = &recipe {
            let emphasized = self.validation_error || matches!(state, ControlChromeState::Focused | ControlChromeState::Captured);
            let radius = t.chrome_radius(ControlChromeCategory::RecessedEditable, ms.radius, false);
            let (face, radius) = crate::widgets::text_field::paint_input_surface_impl(cx, rect, &style, emphasized, Some(radius), true, Some(recipe));
            (face, radius, None)
        } else {
            use crate::core::math::snap_to_physical;

            let scale = cx.scale_factor;
            let left = snap_to_physical(rect.x, scale);
            let top = snap_to_physical(rect.y, scale);
            let bounds =
                RectF::new(left, top, (snap_to_physical(rect.right(), scale) - left).max(0.0), (snap_to_physical(rect.bottom(), scale) - top).max(0.0));
            let max_inset = bounds.width.min(bounds.height) * 0.5;
            let radius = t.chrome_radius(ControlChromeCategory::RecessedEditable, ms.radius, false).clamp(0.0, max_inset);
            let emphasized = self.validation_error || matches!(state, ControlChromeState::Focused | ControlChromeState::Captured);
            let one_px = cx.one_px();
            let edge = if emphasized { (style.chrome.border_width * scale).round().max(1.0) / scale } else { one_px }.min(max_inset);
            let inset = (edge + one_px).min(max_inset);
            let inset_rect = |amount: f32| RectF::new(bounds.x + amount, bounds.y + amount, bounds.width - amount * 2.0, bounds.height - amount * 2.0);
            let corners = RoundedCorners::uniform(radius);
            let face = inset_rect(inset);
            let face_radius = (radius - inset).max(0.0);

            cx.scene.push_rounded_rect(bounds, style.chrome.border_color, corners, shell_layer, None);
            cx.scene
                .push_rounded_rect(inset_rect(edge), style.inner_edge, RoundedCorners::uniform((radius - edge).max(0.0)), shell_layer + 1, None);
            cx.scene
                .push_rounded_rect(face, bg_color, RoundedCorners::uniform(face_radius), face_layer, None);

            (face, face_radius, emphasized.then_some((bounds, corners, edge)))
        };

        if aw > 0.0 {
            let body = affordance_body;
            let left = (rect.right() - aw).max(body.x);
            let affordance = RectF::new(left, body.y, (body.right() - left).max(0.0), body.height);
            if affordance.width > 0.0 && affordance.height > 0.0 {
                let inner_radius = affordance_radius;
                cx.scene.begin_clip(affordance, None);
                let rounded = RectF::new(left - inner_radius, body.y, affordance.width + inner_radius, body.height);
                if let Some(recipe) = &recipe {
                    cx.scene.push_gradient_rect(rounded, inner_radius, &recipe.affordance, affordance_layer, None);
                } else {
                    cx.scene
                        .push_rounded_rect(rounded, bg_color.lerp(style.affordance, 0.25), RoundedCorners::uniform(inner_radius), affordance_layer, None);
                }
                cx.scene.end_clip();
            }
        }

        // ── Content area (left of affordance) ──
        let content_width = (rect.width - aw).max(0.0);
        let mut chip_rects_out: Vec<ChipRect> = Vec::new();
        cx.scene
            .begin_clip(RectF::new(rect.x + text_padding, body.y, (content_width - 2.0 * text_padding).max(0.0), body.height), None);

        let selection_ref = if self.popup_open { &self.working_order } else { &self.committed_order };

        if self.shows_placeholder(selection_ref.is_empty()) {
            if !self.placeholder.is_empty() {
                let run = font.shape(cx.text_engine, &self.placeholder);
                let baseline_y =
                    rect.y + crate::core::text_engine::compute_control_text_baseline_y(rect.height, run.ascent, run.descent, t.typography.baseline_offset);
                let text_y = baseline_y - run.ascent;
                cx.scene
                    .push_text_with_backgrounds(&run, rect.x + text_padding, text_y, t.colors.typography.muted, vec![], text_layer, None);
            }
        } else {
            match self.display_mode {
                TagDisplayMode::Chips => {
                    let chip_recipe = (self.enabled && !no_match_creating && standalone).then(|| t.tag_chip_recipe(&style)).flatten();
                    let chip_h = ms.chip_height.min(body.height);
                    let chip_y = rect.y + (rect.height - chip_h) / 2.0;
                    let mut chip_x = rect.x + text_padding;
                    let overflow_count = selection_ref.len().saturating_sub(self.visible_chip_count);

                    for entry in selection_ref.iter().take(self.visible_chip_count) {
                        let label = self.label_for_entry(entry);
                        let label_run = font.shape(cx.text_engine, &label);
                        let close_w = ms.chip_close_size;
                        let chip_w = ms.chip_padding_x + label_run.width + ms.chip_padding_x + close_w;

                        let chip_rect = RectF::new(chip_x, chip_y, chip_w, chip_h);
                        let flash_active = self
                            .chip_flash
                            .as_ref()
                            .map_or(false, |(fe, start)| *fe == *entry && cx.frame_time_ms() - start < 200);
                        let chip_radius = ms.chip_radius.max(0.0).min(chip_h * 0.5);
                        let raised_chip = chip_recipe.as_ref().filter(|_| !flash_active);

                        if let Some(recipe) = raised_chip {
                            let scale = cx.scale_factor;
                            let left = snap_to_physical(chip_rect.x, scale);
                            let top = snap_to_physical(chip_rect.y, scale);
                            let width = snap_to_physical(chip_rect.right(), scale) - left;
                            let height = snap_to_physical(chip_rect.bottom(), scale) - top;
                            let radius = chip_radius.min(width.min(height).max(0.0) * 0.5);

                            cx.scene
                                .push_rounded_rect(RectF::new(left, top, width, height), recipe.edge, RoundedCorners::uniform(radius), chip_layer, None);
                            for (i, gradient) in [&recipe.inner_edge, &recipe.face].into_iter().enumerate() {
                                let inset = cx.one_px() * (i as f32 + 1.0);
                                if width.min(height) > inset * 2.0 {
                                    cx.scene.push_gradient_rect(
                                        RectF::new(left + inset, top + inset, width - inset * 2.0, height - inset * 2.0),
                                        (radius - inset).max(0.0),
                                        gradient,
                                        detail_layer + i as u32,
                                        None,
                                    );
                                }
                            }
                        } else {
                            let chip_bg = if flash_active { t.colors.semantic.error } else { bg_color.lerp(style.affordance, 0.45) };
                            cx.scene.push_gradient_rect(
                                chip_rect,
                                chip_radius,
                                &GradientDef {
                                    kind:  GradientKind::Linear,
                                    stops: vec![
                                        ColorStop {
                                            offset: 0.0,
                                            color:  chip_bg.lighten(0.04),
                                        },
                                        ColorStop {
                                            offset: 1.0,
                                            color:  chip_bg.darken(0.04),
                                        },
                                    ],
                                    p0:    (0.0, 0.0),
                                    p1:    (0.0, 1.0),
                                },
                                chip_layer,
                                None,
                            );
                            cx.scene.push_border_rounded_rect(
                                chip_rect,
                                t.colors.borders.subtle,
                                cx.one_px(),
                                RoundedCorners::uniform(chip_radius),
                                detail_layer,
                                None,
                            );
                        }

                        let extra_layer = u32::from(raised_chip.is_some());

                        let baseline_y = chip_y
                            + crate::core::text_engine::compute_control_text_baseline_y(
                                chip_h,
                                label_run.ascent,
                                label_run.descent,
                                t.typography.baseline_offset,
                            );
                        let label_y = baseline_y - label_run.ascent;

                        cx.scene.push_text_with_backgrounds(
                            &label_run,
                            chip_x + ms.chip_padding_x,
                            label_y,
                            style.chrome.content_color,
                            vec![],
                            text_layer + extra_layer,
                            None,
                        );

                        // × close button
                        let close_x = chip_x + chip_w - close_w;
                        let close_rect = RectF::new(close_x, chip_y, close_w, chip_h);

                        let close_hovered = self.hovered_close.as_ref() == Some(entry);
                        let styled_close = raised_chip.is_some() && self.can_interact() && paint_chip_close(cx, close_rect, close_hovered, detail_layer + 2);

                        if !styled_close {
                            if close_hovered {
                                let bg_size = close_w.min(chip_h) - 2.0;
                                let bg_x = close_x + (close_w - bg_size) / 2.0;
                                let bg_y = chip_y + (chip_h - bg_size) / 2.0;
                                cx.scene.push_rounded_rect(
                                    RectF::new(bg_x, bg_y, bg_size, bg_size),
                                    t.colors.controls.background_hover,
                                    RoundedCorners::uniform(bg_size / 2.0),
                                    detail_layer + 1 + extra_layer,
                                    None,
                                );
                            }

                            let x_color = if close_hovered { t.colors.typography.primary } else { t.colors.typography.muted };
                            let x_run = t.ui_body(font_size.min(close_w) * 0.8).shape(cx.text_engine, "\u{00D7}");
                            let baseline_y = chip_y
                                + crate::core::text_engine::compute_control_text_baseline_y(chip_h, x_run.ascent, x_run.descent, t.typography.baseline_offset);

                            cx.scene.push_text_with_backgrounds(
                                &x_run,
                                close_x + (close_w - x_run.width) / 2.0,
                                baseline_y - x_run.ascent,
                                x_color,
                                vec![],
                                text_layer + extra_layer,
                                None,
                            );
                        }

                        let local_close_rect = RectF::new(close_rect.x - rect.x, close_rect.y - rect.y, close_rect.width, close_rect.height);
                        chip_rects_out.push(ChipRect {
                            entry:      entry.clone(),
                            close_rect: local_close_rect,
                        });
                        chip_x += chip_w + ms.chip_gap;
                    }

                    // Overflow badge
                    if overflow_count > 0 {
                        let (badge_x, badge_width) = self.overflow_badge_span.expect("overflow badge requires Layout");
                        cx.scene.begin_clip(RectF::new(rect.x + badge_x, body.y, badge_width, body.height), None);

                        let badge_text = format!("+{}", overflow_count);
                        let badge_run = t.ui_value(font_size).shape(cx.text_engine, &badge_text);
                        let baseline_y = chip_y
                            + crate::core::text_engine::compute_control_text_baseline_y(
                                chip_h,
                                badge_run.ascent,
                                badge_run.descent,
                                t.typography.baseline_offset,
                            );
                        let badge_y = baseline_y - badge_run.ascent;

                        cx.scene
                            .push_text_with_backgrounds(&badge_run, rect.x + badge_x, badge_y, t.colors.typography.muted, vec![], text_layer, None);
                        cx.scene.end_clip();
                    }

                    // The host paints only the ghost here; ordinary traversal paints the real child.
                    if self.shows_inline_input() {
                        let input_text = self.inline_input.text();

                        // Use the Layout-owned span; the real TextField applies its own text padding.
                        let (start, width) = self.inline_span.expect("inline editor geometry requires Layout");
                        let tf_start = rect.x + start;
                        let _ = width; // The ordinary child traversal paints this exact Layout-owned region.

                        // Ghost completion (muted suffix after typed text)
                        if let Some(ref ghost) = self.ghost_completion {
                            let input_font = t.ui_body(t.typography.input_font_size);
                            let input_width = if input_text.is_empty() { 0.0 } else { input_font.shape(cx.text_engine, input_text).width };
                            let ghost_run = input_font.shape(cx.text_engine, ghost);
                            let ghost_x = tf_start + text_padding + input_width;
                            // Baseline-anchored to match the embedded TextField's text
                            // (text_field.rs paint): same control-text baseline math over
                            // the same rect, so the ghost suffix sits on the typed text's
                            // baseline instead of being naively block-centered.
                            let ghost_baseline_y = rect.y
                                + crate::core::text_engine::compute_control_text_baseline_y(
                                    rect.height,
                                    ghost_run.ascent,
                                    ghost_run.descent,
                                    t.typography.baseline_offset,
                                );
                            let ghost_y = ghost_baseline_y - ghost_run.ascent;

                            cx.scene
                                .push_text_with_backgrounds(&ghost_run, ghost_x, ghost_y, t.colors.typography.muted, vec![], text_layer, None);
                        }
                    }
                }
                TagDisplayMode::CountBadge => {
                    let text = format!("{} selected", selection_ref.len());
                    let run = t.ui_value(font_size).shape(cx.text_engine, &text);
                    let baseline_y =
                        rect.y + crate::core::text_engine::compute_control_text_baseline_y(rect.height, run.ascent, run.descent, t.typography.baseline_offset);
                    let text_y = baseline_y - run.ascent;
                    cx.scene
                        .push_text_with_backgrounds(&run, rect.x + text_padding, text_y, style.chrome.content_color, vec![], text_layer, None);
                }
                TagDisplayMode::Summary => {
                    let max_show = 2;
                    let labels: Vec<String> = selection_ref.iter().take(max_show).map(|entry| self.label_for_entry(entry)).collect();
                    let remaining = selection_ref.len().saturating_sub(max_show);
                    let text = if remaining > 0 {
                        format!("{} + {} more", labels.join(", "), remaining)
                    } else {
                        labels.join(", ")
                    };
                    let run = font.shape(cx.text_engine, &text);
                    let baseline_y =
                        rect.y + crate::core::text_engine::compute_control_text_baseline_y(rect.height, run.ascent, run.descent, t.typography.baseline_offset);
                    let text_y = baseline_y - run.ascent;

                    cx.scene
                        .push_text_with_backgrounds(&run, rect.x + text_padding, text_y, style.chrome.content_color, vec![], text_layer, None);
                }
            }
        }

        cx.scene.end_clip();
        self.chip_rects.set(chip_rects_out);

        // The joined shell owns its perimeter. Only closed emphasis needs a cue above the content.
        if let Some((bounds, corners, edge)) = foreground_cue
            && edge > 0.0
        {
            cx.scene
                .push_border_rounded_rect(bounds, style.chrome.border_color, edge, corners, text_layer + 1, None);
        }

        // ── Affordance area ── (hidden in FreeFormOnly)
        if self.tag_creation_mode == TagCreationMode::FreeFormOnly {
            return;
        }

        let icon_size = 14.0;
        let icon_slot = 22.0;
        let aff_right = rect.x + rect.width;
        let indicator_color = if !self.enabled || matches!(self.policy, TagInputPolicy::Locked | TagInputPolicy::ReadOnly) {
            t.colors.typography.muted
        } else {
            t.colors.typography.primary
        };

        // Hover/press background highlights for affordance regions
        let combo_aw = t.geometry.combo_box.affordance_width;

        if self.show_action_icons() {
            let sel_rect = RectF::new(aff_right - combo_aw - icon_slot * 2.0, rect.y + 2.0, icon_slot, rect.height - 4.0);
            if self.pressed_icon == Some(AffordanceIcon::SelectAll) {
                cx.scene
                    .push_rounded_rect(sel_rect, t.colors.controls.background_pressed, RoundedCorners::uniform(2.0), affordance_feedback_layer, None);
            } else if self.hovered_icon == Some(AffordanceIcon::SelectAll) {
                cx.scene
                    .push_rounded_rect(sel_rect, t.colors.controls.background_hover, RoundedCorners::uniform(2.0), affordance_feedback_layer, None);
            }

            let clr_rect = RectF::new(aff_right - combo_aw - icon_slot, rect.y + 2.0, icon_slot, rect.height - 4.0);
            if self.pressed_icon == Some(AffordanceIcon::ClearAll) {
                cx.scene
                    .push_rounded_rect(clr_rect, t.colors.controls.background_pressed, RoundedCorners::uniform(2.0), affordance_feedback_layer, None);
            } else if self.hovered_icon == Some(AffordanceIcon::ClearAll) {
                cx.scene
                    .push_rounded_rect(clr_rect, t.colors.controls.background_hover, RoundedCorners::uniform(2.0), affordance_feedback_layer, None);
            }
        }

        let dd_rect = RectF::new(aff_right - combo_aw, rect.y + 2.0, combo_aw, rect.height - 4.0);
        if self.pressed_icon == Some(AffordanceIcon::Dropdown) {
            cx.scene
                .push_rounded_rect(dd_rect, t.colors.controls.background_pressed, RoundedCorners::uniform(2.0), affordance_feedback_layer, None);
        } else if self.hovered_icon == Some(AffordanceIcon::Dropdown) {
            cx.scene
                .push_rounded_rect(dd_rect, t.colors.controls.background_hover, RoundedCorners::uniform(2.0), affordance_feedback_layer, None);
        }

        // Dropdown affordance (rightmost, original bar indicator)
        let aff_x = aff_right - combo_aw;
        let aff_rect = RectF {
            x:      aff_x,
            y:      rect.y,
            width:  combo_aw,
            height: rect.height,
        };
        let dd_color = match (self.pressed_icon, self.hovered_icon) {
            (Some(AffordanceIcon::Dropdown), _) => indicator_color.darken(0.3),
            (_, Some(AffordanceIcon::Dropdown)) => indicator_color.lighten(0.3),
            _ => indicator_color,
        };
        let bar_width = (aff_rect.width * 0.3).round().max(cx.one_px());
        let bar_height = cx.one_px();
        let bar_x = aff_rect.x + (aff_rect.width - bar_width) / 2.0;
        let bar_radius = RoundedCorners::uniform(0.5);
        if self.popup_open {
            let bar_y = aff_rect.y + (aff_rect.height - bar_height) / 2.0;
            cx.scene
                .push_rounded_rect(RectF::new(bar_x, bar_y, bar_width, bar_height), dd_color, bar_radius, text_layer, None);
        } else {
            let gap = 3.0;
            let total_h = bar_height * 2.0 + gap;
            let start_y = aff_rect.y + (aff_rect.height - total_h) / 2.0;
            cx.scene
                .push_rounded_rect(RectF::new(bar_x, start_y, bar_width, bar_height), dd_color, bar_radius, text_layer, None);
            cx.scene
                .push_rounded_rect(RectF::new(bar_x, start_y + bar_height + gap, bar_width, bar_height), dd_color, bar_radius, text_layer, None);
        }

        // Select All + Clear All icons (only when threshold met)
        if self.show_action_icons() {
            let sel_base = if self.enabled { t.colors.accents.primary } else { indicator_color };
            let sel_color = match (self.pressed_icon, self.hovered_icon) {
                (Some(AffordanceIcon::SelectAll), _) => sel_base.darken(0.3),
                (_, Some(AffordanceIcon::SelectAll)) => sel_base.lighten(0.3),
                _ => sel_base,
            };

            let clr_base = if self.enabled { t.colors.semantic.error } else { indicator_color };
            let clr_color = match (self.pressed_icon, self.hovered_icon) {
                (Some(AffordanceIcon::ClearAll), _) => clr_base.darken(0.3),
                (_, Some(AffordanceIcon::ClearAll)) => clr_base.lighten(0.3),
                _ => clr_base,
            };

            let clr_x = aff_right - combo_aw - icon_slot + (icon_slot - icon_size) / 2.0;
            let clr_y = rect.y + (rect.height - icon_size) / 2.0;
            if let Some(def) = cx.icon_registry.get_for_size(IconId::CLEAR_ALL, icon_size) {
                cx.scene.push_icon(def, clr_x, clr_y, icon_size, clr_color, text_layer);
            }

            let sel_x = aff_right - combo_aw - icon_slot * 2.0 + (icon_slot - icon_size) / 2.0;
            let sel_y = rect.y + (rect.height - icon_size) / 2.0;
            if let Some(def) = cx.icon_registry.get_for_size(IconId::SELECT_ALL, icon_size) {
                cx.scene.push_icon(def, sel_x, sel_y, icon_size, sel_color, text_layer);
            }

            let sep_x = aff_right - combo_aw - icon_slot * 2.0 - 1.0;
            cx.scene
                .push_rect(RectF::new(sep_x, rect.y + 4.0, 1.0, rect.height - 8.0), t.colors.borders.subtle, text_layer, None);
        }
    }

    /// Paints an enabled open popup and publishes its actual overlay hit region.
    ///
    /// Rows include noninteractive group headers; checkbox/label/scrollbar/perimeter
    /// layers retain the existing order and current standalone/cell presentation.
    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        // Only an enabled host with actual popup geometry publishes an overlay.
        if !self.enabled {
            return;
        }

        let Some(hit_geometry) = self.popup_geometry(rect) else {
            return;
        };

        let visible_rows = self.visible_rows().max(1);

        let t = cx.theme;
        let font = t.ui_body(t.typography.font_size);
        let text_padding = t.geometry.text_field.padding_x;
        let ms = &t.geometry.tag_input;
        let list_colors = &t.colors.list;

        let popup_body_height = visible_rows as f32 * ROW_HEIGHT;

        let popup_rect = hit_geometry.popup;

        // Popup region
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect:       popup_rect,
            owner_abs_rect: rect,
            widget_id:      tree_widget_id,
        });

        let state = if cx.has_capture() {
            ControlChromeState::Captured
        } else if cx.has_focus_cue() {
            ControlChromeState::Focused
        } else {
            ControlChromeState::Idle
        };
        let standalone = cx.cell_editor_presentation() == crate::core::appearance::CellEditorPresentation::Standalone;
        let style = t.tag_input_chrome(state, self.validation_error, standalone);
        let checked_fill = standalone.then(|| t.tag_popup_checked_fill(&style)).flatten();
        // The refined indicator has two inset surfaces above its edge.
        // Keep the existing rails and joined perimeter above all row content.
        let popup_chrome_layer = POPUP_TEXT_LAYER + if checked_fill.is_some() { 5 } else { 1 };
        let radius = t.chrome_radius(ControlChromeCategory::RecessedEditable, ms.radius, false);
        let geometry = hit_geometry.snapped(cx.scale_factor);
        let edge = if standalone && t.ordinary_control_focus() && t.has_input_surface_recipe(&style) {
            crate::widgets::text_field::graphite_input_edge(cx, geometry.control.width.min(geometry.control.height))
        } else if cx.has_capture() || cx.has_focus_cue() {
            (style.chrome.border_width * cx.scale_factor).round().max(1.0) / cx.scale_factor
        } else {
            cx.one_px()
        };
        let corners = geometry.corners(geometry.popup, radius, edge);
        let popup_background = t.colors.surfaces.content;

        cx.scene.begin_clip(geometry.popup, Some(corners));
        cx.scene.push_path(geometry.fill_outline(radius, edge), popup_background, LAYER_OVERLAY, None);

        // Item rows
        let row_base_y = popup_rect.y;
        if self.popup_rows.is_empty() {
            let label = "No matches";
            let run = font.shape(cx.text_engine, label);
            let text_x = popup_rect.x + text_padding;
            let text_y = row_base_y
                + crate::core::text_engine::compute_control_text_baseline_y(ROW_HEIGHT, run.ascent, run.descent, t.typography.baseline_offset)
                - run.ascent;
            let bgs = vec![TextBackgroundSpan {
                x_offset: -text_padding,
                y_offset: -(text_y - row_base_y),
                width:    popup_rect.width,
                height:   ROW_HEIGHT,
                color:    popup_background,
            }];
            cx.scene
                .push_text_with_backgrounds(&run, text_x, text_y, t.colors.typography.muted, bgs, POPUP_TEXT_LAYER, None);
        } else {
            for i in 0..visible_rows {
                let display_idx = self.popup_scroll_row + i;
                if display_idx >= self.popup_rows.len() {
                    break;
                }

                let row_y = row_base_y + i as f32 * ROW_HEIGHT;

                match &self.popup_rows[display_idx] {
                    PopupRow::GroupHeader(group_name) => {
                        let run = t
                            .ui_text(font.size, crate::platform::font_manager::DesktopFont::SemiBold)
                            .shape(cx.text_engine, group_name);
                        let text_x = popup_rect.x + text_padding;
                        let text_y = row_y
                            + crate::core::text_engine::compute_control_text_baseline_y(ROW_HEIGHT, run.ascent, run.descent, t.typography.baseline_offset)
                            - run.ascent;
                        let bgs = vec![TextBackgroundSpan {
                            x_offset: -text_padding,
                            y_offset: -(text_y - row_y),
                            width:    popup_rect.width,
                            height:   ROW_HEIGHT,
                            color:    t.colors.surfaces.level1,
                        }];
                        cx.scene
                            .push_text_with_backgrounds(&run, text_x, text_y, t.colors.typography.muted, bgs, POPUP_TEXT_LAYER, None);
                    }
                    PopupRow::Item(id) => {
                        let item = self.items.iter().find(|it| it.id == *id);
                        let label = item.map(|it| it.label.as_str()).unwrap_or("?");
                        let enabled = item.map(|it| it.enabled).unwrap_or(false);
                        let checked = self.working_set.contains(&TagEntry::Item(*id));
                        let item_index = self.filtered_ids.iter().position(|fid| fid == id);
                        let highlighted = item_index.is_some() && self.highlighted_index == item_index;

                        let bg_color = if highlighted && enabled {
                            style.affordance
                        } else if checked && enabled {
                            checked_fill.unwrap_or(popup_background)
                        } else {
                            popup_background
                        };

                        let at_limit = self.max_selections.map(|m| self.working_set.len() >= m).unwrap_or(false);

                        let label_run = font.shape(cx.text_engine, label);
                        let text_x = popup_rect.x + text_padding;
                        let text_y = row_y
                            + crate::core::text_engine::compute_control_text_baseline_y(
                                ROW_HEIGHT,
                                label_run.ascent,
                                label_run.descent,
                                t.typography.baseline_offset,
                            )
                            - label_run.ascent;
                        let check_size = ms.checkbox_size.max(0.0).min(ROW_HEIGHT - 2.0 * cx.one_px());
                        let check_rect = RectF::new(text_x, row_y + (ROW_HEIGHT - check_size) / 2.0, check_size, check_size);
                        let label_x = check_rect.right() + ms.checkbox_gap;

                        let check_color = if !enabled || (at_limit && !checked) {
                            t.colors.typography.muted
                        } else if checked {
                            t.colors.accents.primary
                        } else {
                            t.colors.borders.default
                        };

                        let bgs = vec![TextBackgroundSpan {
                            x_offset: popup_rect.x - label_x,
                            y_offset: -(text_y - row_y),
                            width:    popup_rect.width,
                            height:   ROW_HEIGHT,
                            color:    bg_color,
                        }];

                        let label_color = if !enabled || (at_limit && !checked) { t.colors.typography.muted } else { list_colors.text };

                        cx.scene
                            .push_text_with_backgrounds(&label_run, label_x, text_y, label_color, bgs, POPUP_TEXT_LAYER, None);

                        // Keep checkbox state independent of the label font's symbol coverage.
                        let mark_layer = if checked_fill.is_some() {
                            let recipe = t.checkbox_recipe(u8::from(checked).into(), 0.0, 0.0, !enabled || (at_limit && !checked));
                            paint_binary_indicator(cx, check_rect, 2.0, &recipe, POPUP_TEXT_LAYER + 1);
                            POPUP_TEXT_LAYER + 4
                        } else {
                            let border_width = cx.one_px();
                            let check_radius = t.geometry.checkbox.radius.min(check_size * 0.5);
                            if checked {
                                cx.scene
                                    .push_rounded_rect(check_rect, check_color, RoundedCorners::uniform(check_radius), POPUP_TEXT_LAYER + 1, None);
                            }
                            cx.scene.push_border_rounded_rect(
                                check_rect,
                                check_color,
                                border_width,
                                RoundedCorners::uniform(check_radius),
                                POPUP_TEXT_LAYER + 1,
                                None,
                            );
                            POPUP_TEXT_LAYER + 2
                        };

                        if checked {
                            if let Some(icon) = cx.icon_registry.get(IconId::CHECK) {
                                let mark_color = if checked_fill.is_some() {
                                    if enabled { Color::WHITE } else { t.checkbox_disabled_mark() }
                                } else {
                                    t.colors.typography.inverse
                                };
                                cx.scene.push_icon(cx.icon_registry.presentation(icon, check_size), check_rect.x, check_rect.y, check_size, mark_color, mark_layer);
                            }
                        }
                    }
                }
            }
        }

        // Paint the scrollbar in group-aware display-row coordinates.
        if self.needs_scrollbar() {
            let content = self.popup_rows.len() as f32 * ROW_HEIGHT;
            let viewport = visible_rows as f32 * ROW_HEIGHT;
            let scroll_px = self.popup_scroll_row as f32 * ROW_HEIGHT;
            let border = 1.0;
            let inset_w = popup_rect.width - border;
            let inset_h = popup_body_height - 2.0 * border;
            let local_rect = RectF::new(0.0, 0.0, inset_w, inset_h);
            let sb_layout = self.scrollbar_v.layout(local_rect, inset_h, content, viewport, scroll_px);

            let sb_offset_y = popup_rect.y + border;
            cx.scene.push_rect(
                RectF::new(popup_rect.x + sb_layout.track.x, sb_offset_y + sb_layout.track.y, sb_layout.track.width, sb_layout.track.height),
                t.colors.scrollbars.track,
                popup_chrome_layer,
                None,
            );
            cx.scene.push_rect(
                RectF::new(popup_rect.x + sb_layout.thumb.x, sb_offset_y + sb_layout.thumb.y, sb_layout.thumb.width, sb_layout.thumb.height),
                self.scrollbar_v.thumb_color(&t.colors),
                popup_chrome_layer + 1,
                None,
            );
        }

        cx.scene.end_clip();
        cx.scene.begin_clip(geometry.popup, None);
        cx.scene.push_stroked_path(
            geometry.outline(radius, edge),
            StrokeParams {
                width: edge.min(geometry.popup.height),
                ..Default::default()
            },
            style.chrome.border_color,
            popup_chrome_layer + 2,
            None,
        );

        if self.validation_error {
            let inner_edge = cx.one_px();
            cx.scene.push_stroked_path(
                geometry.outline(radius, edge * 2.0 + inner_edge),
                StrokeParams {
                    width: inner_edge,
                    ..Default::default()
                },
                style.inner_edge,
                popup_chrome_layer + 3,
                None,
            );
        }
        cx.scene.end_clip();
    }

    /// Closes an actually open nonmodal popup without another selection callback.
    ///
    /// Returns whether it closed. The engine retains once-only routing of the original
    /// outside press, popup hit retirement and focus/capture ownership.
    fn dismiss_nonmodal_popup_on_outside_press(&mut self) -> bool {
        if !self.popup_open {
            return false;
        }

        self.close_popup_commit();
        true
    }

    /// Handles current host input and stages qualified real-child operations.
    ///
    /// Disabled hosts return false. Active scrollbar continuation precedes flash-time
    /// sampling; otherwise host key/text work is Target-phase. Captured Enter/create/
    /// split paths retain callback-before-child-clear ordering, using the original
    /// engine dispatch rather than a second routed event.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if !self.enabled {
            return false;
        }

        // Scrollbar drag continuation
        if self.scrollbar_v.dragging {
            if let Event::Pointer(pe) = event {
                match pe.kind {
                    PointerEventKind::Move => {
                        let (_, global_y) = pe.global_pos;
                        let scroll_px = self.scrollbar_v.update_drag(global_y);
                        let max_scroll_rows = self.filtered_ids.len().saturating_sub(self.visible_rows());

                        self.popup_scroll_row = (scroll_px / ROW_HEIGHT).round().max(0.0).min(max_scroll_rows as f32) as usize;
                        return true;
                    }
                    PointerEventKind::Up => {
                        self.scrollbar_v.end_drag();
                        return true;
                    }
                    _ => {}
                }
            }
        }

        // Sample event time and retire overdue flash state at this input boundary.
        self.last_frame_ms = cx.frame_time_ms();
        if let Some((_, start_ms)) = &self.chip_flash {
            if self.last_frame_ms - start_ms >= 200 {
                self.chip_flash = None;
            }
        }

        if phase != EventPhase::Target {
            return false;
        }

        if self.policy == TagInputPolicy::Full {
            if let Event::Pointer(pe) = event {
                if self
                    .inline_cursor_rect
                    .is_some_and(|rect| pe.local_pos.0 >= rect.x && pe.local_pos.0 < rect.right() && pe.local_pos.1 >= rect.y && pe.local_pos.1 < rect.bottom())
                {
                    cx.request_cursor(crate::core::event::CursorIcon::Text);
                }
            }
        }

        // Captured host key/text work stays within the engine's original composite dispatch.
        if self.in_capture {
            match event {
                Event::Key(ke) if ke.is_down => {
                    // Activity and the exact current draft settle before host commands.
                    return self.request_inline(cx, CompositeEditOperation::ObserveAndActivity, CompositeTagContinuation::Key { code: ke.key_code });
                }
                Event::Text(te) => {
                    let has_delimiter = (self.trigger_keys.comma && te.text.contains(',')) || (self.trigger_keys.tab && te.text.contains('\t'));
                    if has_delimiter && te.text.len() > 1 {
                        return self.request_inline(cx, CompositeEditOperation::ObserveAndActivity, CompositeTagContinuation::Split { text: te.text.clone() });
                    }

                    if self.trigger_keys.comma && te.text == "," {
                        return self.request_inline(cx, CompositeEditOperation::ObserveAndActivity, CompositeTagContinuation::Create { refilter: false });
                    }

                    return self.request_inline(
                        cx,
                        CompositeEditOperation::ForwardCurrentInput,
                        CompositeTagContinuation::Input {
                            refilter:         true,
                            clear_validation: true,
                            force_handled:    true,
                        },
                    );
                }
                _ => {}
            }
        }

        // ── Pointer events (captured and uncaptured) ──
        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }

                    let (local_x, local_y) = pe.local_pos;

                    // Dismiss popup on outside click
                    if self.popup_open {
                        let popup_height = self.visible_rows().max(1) as f32 * ROW_HEIGHT;
                        let in_bounds = local_x >= 0.0 && local_x < self.last_layout_width && local_y >= 0.0 && local_y < self.control_height + popup_height;
                        if !in_bounds {
                            self.close_popup_commit();
                            if self.tag_creation_mode == TagCreationMode::SelectOnly {
                                cx.release_keyboard_capture();
                            }
                            return true;
                        }
                    }

                    if local_y < self.control_height {
                        // Affordance icon hit test
                        if let Some(icon) = self.hit_test_affordance(local_x, local_y) {
                            self.pressed_icon = Some(icon);
                            match icon {
                                AffordanceIcon::SelectAll => self.select_all_enabled(),
                                AffordanceIcon::ClearAll => self.clear_all(),
                                AffordanceIcon::Dropdown => {
                                    if !self.in_capture {
                                        cx.request_keyboard_capture();
                                    }
                                    if self.popup_open {
                                        self.close_popup_commit();
                                    } else {
                                        self.open_popup();
                                    }
                                }
                            }
                            cx.request_focus();
                            return true;
                        }

                        // Check chip × hit
                        if self.can_interact() && matches!(self.display_mode, TagDisplayMode::Chips) {
                            let rects = self.chip_rects.take();
                            let hit = rects
                                .iter()
                                .find(|cr| cr.close_rect.contains(Point::new(local_x, local_y)))
                                .map(|cr| cr.entry.clone());
                            self.chip_rects.set(rects);

                            if let Some(entry) = hit {
                                self.remove_chip(&entry);
                                return true;
                            }
                        }

                        // Enter capture
                        if self.can_interact() {
                            cx.request_keyboard_capture();
                        }

                        cx.request_focus();
                        return true;
                    } else if self.popup_open {
                        // Click in popup area — scrollbar check
                        if self.needs_scrollbar() {
                            let visible = self.visible_rows();
                            let content = self.filtered_ids.len() as f32 * ROW_HEIGHT;
                            let viewport = visible as f32 * ROW_HEIGHT;
                            let scroll_px = self.popup_scroll_row as f32 * ROW_HEIGHT;
                            let border = 1.0;
                            let inset_w = self.last_layout_width - border;
                            let inset_h = viewport - 2.0 * border;
                            let local_rect = RectF::new(0.0, 0.0, inset_w, inset_h);
                            let sb_layout = self.scrollbar_v.layout(local_rect, inset_h, content, viewport, scroll_px);
                            let popup_local = Point::new(local_x, local_y - self.control_height - border);

                            if sb_layout.hit_rect.contains(popup_local) {
                                let max_scroll_rows = self.filtered_ids.len().saturating_sub(visible);
                                let max_scroll_px = content - viewport;
                                if sb_layout.thumb.contains(popup_local) {
                                    let global_rect = cx.widget_global_rect().unwrap_or(RectF::new(0.0, 0.0, 0.0, 0.0));
                                    let popup_global_y = global_rect.y + self.control_height + border;
                                    let track_top = popup_global_y + sb_layout.track.y;
                                    let track_bottom = track_top + sb_layout.track.height;
                                    let (_, global_y) = pe.global_pos;
                                    self.scrollbar_v
                                        .begin_drag(global_y, scroll_px, track_top, track_bottom, sb_layout.thumb.height, max_scroll_px);
                                    if let Some(button) = pe.button {
                                        cx.capture_pointer(button);
                                    }
                                } else {
                                    if popup_local.y < sb_layout.thumb.y {
                                        self.popup_scroll_row = self.popup_scroll_row.saturating_sub(visible);
                                    } else {
                                        self.popup_scroll_row = (self.popup_scroll_row + visible).min(max_scroll_rows);
                                    }
                                }

                                return true;
                            }
                        }

                        // Row hit — toggle item (preserve filter + highlight)
                        if let Some(item_index) = self.popup_row_hit(local_x, local_y) {
                            let id = self.filtered_ids[item_index];
                            self.toggle_item(id);
                            self.highlighted_index = Some(item_index);
                            return true;
                        }

                        return true;
                    }

                    false
                }
                PointerEventKind::Move => {
                    let (local_x, local_y) = pe.local_pos;

                    // Affordance icon hover tracking
                    if local_y >= 0.0 && local_y < self.control_height {
                        let new_hover = self.hit_test_affordance(local_x, local_y);
                        if new_hover != self.hovered_icon {
                            self.hovered_icon = new_hover;
                            return true;
                        }

                        // Chip × hover tracking
                        if self.can_interact() && matches!(self.display_mode, TagDisplayMode::Chips) {
                            let rects = self.chip_rects.take();
                            let new_close_hover = rects
                                .iter()
                                .find(|cr| cr.close_rect.contains(Point::new(local_x, local_y)))
                                .map(|cr| cr.entry.clone());
                            self.chip_rects.set(rects);

                            if new_close_hover != self.hovered_close {
                                self.hovered_close = new_close_hover;
                                return true;
                            }
                        }
                    } else {
                        let changed = self.hovered_icon.is_some() || self.hovered_close.is_some();
                        self.hovered_icon = None;
                        self.hovered_close = None;
                        if changed {
                            return true;
                        }
                    }

                    // Popup item hover
                    if self.popup_open {
                        if let Some(item_index) = self.popup_row_hit(local_x, local_y) {
                            if self.highlighted_index != Some(item_index) {
                                self.highlighted_index = Some(item_index);
                                self.recompute_ghost();
                            }
                            return true;
                        }
                    }

                    false
                }
                PointerEventKind::Up => {
                    if self.pressed_icon.is_some() {
                        self.pressed_icon = None;
                        return true;
                    }

                    false
                }
                PointerEventKind::Scroll { delta_y, .. } if self.popup_open => {
                    let max_scroll = self.max_scroll_row();
                    let rows = (-delta_y / ROW_HEIGHT).round() as isize;
                    let rows = if rows == 0 && delta_y != 0.0 { if delta_y > 0.0 { -1 } else { 1 } } else { rows };
                    self.popup_scroll_row = (self.popup_scroll_row as isize + rows).max(0).min(max_scroll as isize) as usize;
                    true
                }
                _ => false,
            },
            // Not captured, keyboard: Enter/Space enters capture
            Event::Key(ke) if ke.is_down && !self.in_capture => {
                if matches!(ke.key_code, KeyCode::Enter | KeyCode::Space) && self.can_interact() {
                    cx.request_keyboard_capture();
                    cx.request_focus();
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    /// Returns this host's stable identity, distinct from its real child.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Records local focus without entering capture or opening the popup.
    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
    }

    /// Clears local focus only; real capture exit is handled by its separate notification.
    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        // Do NOT set in_capture = false or close popup here.
        // Framework calls on_capture_leave separately for real capture exit.
    }

    /// Clears local affordance/close hover and pressed-icon feedback.
    fn on_hover_leave(&mut self, _cx: &mut EventContext) {
        if self.hovered_icon.is_some() || self.pressed_icon.is_some() || self.hovered_close.is_some() {
            self.hovered_icon = None;
            self.pressed_icon = None;
            self.hovered_close = None;
        }
    }

    /// Allows enabled focus except under ReadOnly; Locked is still focusable.
    fn focusable(&self) -> bool {
        self.enabled && !matches!(self.policy, TagInputPolicy::ReadOnly)
    }

    /// Returns true for the host's own hit-test declaration; effective availability remains engine-owned.
    fn hit_testable(&self) -> bool {
        true
    }

    /// Reports presence of the host-owned chip-flash option only.
    ///
    /// The option's elapsed retirement currently occurs in event handling. Real-child
    /// caret/motion demand belongs to the engine's separate traversal.
    fn needs_animation(&self) -> bool {
        self.chip_flash.is_some()
    }

    /// Reports outstanding host inline-layout demand, without sampling child animation.
    fn needs_update(&self) -> bool {
        self.inline_layout_dirty
    }

    /// Requests layout while the host flag is set; layout clears that flag.
    ///
    /// Does not advance the real child, retire flash state or perform a text transaction.
    fn update(&mut self, _dt: f32, cx: &mut crate::core::widget::UpdateContext) {
        if self.inline_layout_dirty {
            cx.invalidate_layout();
        }
    }

    /// Requests scroll routing only while this host is enabled and its popup is open.
    fn wants_scroll(&self) -> bool {
        self.enabled && self.popup_open
    }

    /// Uses the current enabled Full/ToggleOnly predicate for keyboard-capture eligibility.
    fn capture_eligible(&self) -> bool {
        self.can_interact()
    }

    /// Records local capture and requests a current-text seed through the composite owner.
    ///
    /// The continuation opens an eligible list popup. No child lifecycle is invoked directly.
    fn on_capture_enter(&mut self, _cx: &mut EventContext) {
        if !self.enabled {
            return;
        }

        self.inline_layout_dirty = true;
        self.in_capture = true;
        self.request_inline(
            _cx,
            CompositeEditOperation::SeedForEntry {
                text:       self.inline_input.text().to_owned(),
                select_all: false,
            },
            CompositeTagContinuation::Entry,
        );
    }

    /// Requests delegation retirement, closes any popup and clears ghost presentation.
    ///
    /// Preserves immediately committed selection; no second change callback is emitted.
    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        self.inline_layout_dirty = true;
        self.in_capture = false;
        self.request_inline(_cx, CompositeEditOperation::RetireDelegation, CompositeTagContinuation::Retire { handled: true });

        if self.popup_open {
            self.close_popup_commit();
        }

        self.set_ghost_completion(None);
    }

    /// Ends local scrollbar drag and pressed-icon feedback without changing selection.
    fn on_pointer_capture_cancel(&mut self, _: &mut EventContext, _: crate::core::event::PointerId, _: crate::core::event::CancellationReason) {
        self.scrollbar_v.end_drag();
        self.pressed_icon = None;
    }

    /// Identifies this host in widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "TagInput"
    }
}

#[cfg(test)]
mod pointer_hit_tests {
    use super::*;
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            event::{FusedInputEvent, InteractionDomains, Modifiers, PhysicalKeyCode, PointerButtonsState, PointerDevice, WindowId},
            event_router::EventRouter,
            icon::IconRegistry,
            layout::EdgeInsets,
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
        widgets::flex::Flex,
    };
    use std::time::Instant;

    #[test]
    fn dropdown_pointer_bounds_tag_preserves_keyboard_and_ghost() {
        fn tag(tree: &WidgetTree, node: NodeId) -> &TagInput {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn pointer(kind: PointerEventKind, pos: Point) -> FusedInputEvent {
            match kind {
                PointerEventKind::Down => FusedInputEvent::PointerDown {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pos,
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                    click_count: 1,
                },
                PointerEventKind::Up => FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pos,
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                },
                PointerEventKind::Move => FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pos,
                    delta: (0.0, 0.0),
                    device: PointerDevice::Mouse,
                    buttons: PointerButtonsState::default(),
                },
                _ => unreachable!(),
            }
        }

        let mut control = TagInput::new().with_items(
            (0..10)
                .map(|i| TagItem {
                    id:      i + 1,
                    label:   format!("Alpine {i}"),
                    group:   Some("Group".into()),
                    enabled: i != 2,
                })
                .collect(),
        );
        control.open_popup();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(Flex::column().with_padding(EdgeInsets {
                top:    12.0,
                left:   40.0,
                right:  80.0,
                bottom: 0.0,
            })),
            None,
            0,
        );
        let node = tree.add_child(root, Box::new(control), None, 0);
        let mut engine = FontManagerTextEngine::new();
        RetainedSceneTestHarness::new().frame(
            &mut tree,
            root,
            Constraints::tight(Size::new(360.0, 360.0)),
            &Theme::light(),
            &mut engine,
            &IconRegistry::new(&[]),
        );
        let rect = tree.get_absolute_paint_rect(node).unwrap();
        let popup = tag(&tree, node).popup_geometry(rect).unwrap().popup;
        let mut router = EventRouter::new();
        let mut domains = InteractionDomains::new();
        let mut bindings = BindingRegistry::new();
        let mut send = |tree: &mut WidgetTree, event| {
            router.route_input_event(tree, event, Some(root), &mut engine, None, domains.primary_state_mut(), &mut bindings);
        };
        let input = Point::new(rect.x + 3.0, rect.y + rect.height * 0.5);
        send(&mut tree, pointer(PointerEventKind::Down, input));
        send(&mut tree, pointer(PointerEventKind::Up, input));
        send(
            &mut tree,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         Instant::now(),
                key_code:     KeyCode::Character('a'),
                physical_key: PhysicalKeyCode::KeyA,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
        );
        send(
            &mut tree,
            FusedInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                text:      "a".into(),
                modifiers: Modifiers::default(),
            },
        );
        send(
            &mut tree,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         Instant::now(),
                key_code:     KeyCode::Down,
                physical_key: PhysicalKeyCode::ArrowDown,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
        );
        assert_eq!(tag(&tree, node).highlighted_index, Some(1));
        assert_eq!(tag(&tree, node).ghost_completion.as_deref(), Some("lpine 1"));
        let target = Point::new(popup.x + 20.0, popup.y + ROW_HEIGHT * 4.5);
        for outside in [
            Point::new(popup.x - 1.0, target.y),
            Point::new(popup.right(), target.y),
            Point::new(target.x, popup.y - 1.0),
            Point::new(target.x, popup.bottom()),
        ] {
            send(&mut tree, pointer(PointerEventKind::Move, outside));
            assert_eq!(tag(&tree, node).highlighted_index, Some(1));
            assert_eq!(tag(&tree, node).ghost_completion.as_deref(), Some("lpine 1"));
            assert!(tag(&tree, node).committed_set.is_empty());
        }
        let header = Point::new(target.x, popup.y + ROW_HEIGHT * 0.5);
        send(&mut tree, pointer(PointerEventKind::Down, header));
        let disabled = Point::new(target.x, popup.y + ROW_HEIGHT * 3.5);
        send(&mut tree, pointer(PointerEventKind::Down, disabled));
        assert!(tag(&tree, node).committed_set.is_empty());
        send(&mut tree, pointer(PointerEventKind::Move, target));
        assert_eq!(tag(&tree, node).highlighted_index, Some(3));
        assert_eq!(tag(&tree, node).ghost_completion.as_deref(), Some("lpine 3"));
        send(&mut tree, pointer(PointerEventKind::Down, target));
        assert_eq!(tag(&tree, node).committed_ids(), vec![4]);
        send(&mut tree, pointer(PointerEventKind::Up, Point::new(popup.right(), target.y)));
        assert_eq!(tag(&tree, node).committed_ids(), vec![4]);
        assert!(tag(&tree, node).popup_open);
        send(&mut tree, pointer(PointerEventKind::Down, Point::new(popup.right(), target.y)));
        assert_eq!(tag(&tree, node).committed_ids(), vec![4]);
        assert!(!tag(&tree, node).popup_open);
    }

    struct OutsidePressFixture {
        tree:     WidgetTree,
        root:     NodeId,
        name:     NodeId,
        button:   NodeId,
        tags:     NodeId,
        engine:   FontManagerTextEngine,
        retained: RetainedSceneTestHarness,
        router:   EventRouter,
        domains:  InteractionDomains,
        bindings: BindingRegistry,
        changes:  std::rc::Rc<Cell<usize>>,
        clicks:   std::rc::Rc<Cell<usize>>,
    }

    impl OutsidePressFixture {
        fn new(mode: TagCreationMode, policy: crate::core::event::UiInteractionPolicy) -> Self {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Flex::column().with_spacing(12.0).with_padding(EdgeInsets {
                    top:    12.0,
                    left:   12.0,
                    right:  12.0,
                    bottom: 12.0,
                })),
                None,
                0,
            );
            let name = tree.add_child(root, Box::new(crate::widgets::text_field::TextField::new().with_text("Name seed")), None, 0);
            let clicks = std::rc::Rc::new(Cell::new(0));
            let clicked = clicks.clone();
            let button =
                tree.add_child(root, Box::new(crate::widgets::button::Button::with_text("Act").on_click(move || clicked.set(clicked.get() + 1))), None, 0);
            let changes = std::rc::Rc::new(Cell::new(0));
            let changed = changes.clone();
            let tags = tree.add_child(
                root,
                Box::new(
                    TagInput::new()
                        .with_items(vec![
                            TagItem {
                                id:      1,
                                label:   "Alpha".into(),
                                group:   None,
                                enabled: true,
                            },
                            TagItem {
                                id:      2,
                                label:   "Beta".into(),
                                group:   None,
                                enabled: true,
                            },
                        ])
                        .with_selection(&[1])
                        .with_tag_creation(mode)
                        .on_change(move |_| changed.set(changed.get() + 1)),
                ),
                None,
                0,
            );
            let mut fixture = Self {
                tree,
                root,
                name,
                button,
                tags,
                engine: FontManagerTextEngine::new(),
                retained: RetainedSceneTestHarness::new(),
                router: EventRouter::new(),
                domains: InteractionDomains::with_ui_interaction_policy(policy),
                bindings: BindingRegistry::new(),
                changes,
                clicks,
            };
            fixture.frame();
            fixture
        }

        fn frame(&mut self) -> crate::core::app::RetainedSceneTestFrame {
            self.retained.frame_with_appearance(
                &mut self.tree,
                self.root,
                Constraints::tight(Size::new(420.0, 360.0)),
                &Theme::light(),
                &mut self.engine,
                &IconRegistry::new(&[]),
                &self.domains,
                WindowId::PRIMARY,
            )
        }

        fn owner(&self, node: NodeId) -> TreeWidgetId {
            self.tree.node(node).unwrap().id
        }

        fn tag(&self) -> &TagInput {
            self.tree.node(self.tags).unwrap().widget.as_any().downcast_ref().unwrap()
        }

        fn text(&self, node: NodeId) -> &str {
            self.tree
                .node(node)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<crate::widgets::text_field::TextField>()
                .unwrap()
                .text()
        }

        fn send(&mut self, event: FusedInputEvent, root: NodeId) {
            self.router.route_input_event(
                &mut self.tree,
                event,
                Some(root),
                &mut self.engine,
                Some(self.retained.animation_context()),
                self.domains.primary_state_mut(),
                &mut self.bindings,
            );
        }

        fn click_point(&mut self, pos: Point, root: NodeId) {
            self.send(
                FusedInputEvent::PointerDown {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pos,
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                    click_count: 1,
                },
                root,
            );
            self.send(
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pos,
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                },
                root,
            );
        }

        fn click(&mut self, node: NodeId, root: NodeId) {
            let rect = self.tree.get_absolute_paint_rect(node).unwrap();
            self.click_point(Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5), root);
        }

        fn type_text(&mut self, text: &str) {
            self.send(
                FusedInputEvent::TextInput {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    text:      text.into(),
                    modifiers: Modifiers::default(),
                },
                self.root,
            );
        }

        fn open_and_edit_tags(&mut self) -> (NodeId, RectF) {
            let children = self.tree.children(self.tags);
            assert_eq!(children.len(), 1);
            let child = children[0];
            assert!(self.tree.node(child).unwrap().widget.as_any().is::<crate::widgets::text_field::TextField>());
            self.click(self.tags, self.root);
            self.frame();
            assert_eq!(self.domains.primary_state().focus_manager.focused(), Some(self.owner(self.tags)));
            assert_eq!(self.domains.primary_state().keyboard_mode, crate::core::event::KeyboardAuthorityMode::Capture);
            assert!(self.tag().popup_open);
            let popup = self.tag().popup_geometry(self.tree.get_absolute_paint_rect(self.tags).unwrap()).unwrap().popup;
            self.click_point(Point::new(popup.x + 20.0, popup.y + ROW_HEIGHT * 1.5), self.root);
            assert_eq!(self.tag().committed_entries(), &[TagEntry::Item(1), TagEntry::Item(2)]);
            assert_eq!(self.changes.get(), 1);
            self.type_text("unfinished");
            self.frame();
            assert_eq!(self.text(child), "unfinished");
            let appearance = crate::core::appearance::FrameworkAppearanceSnapshot::capture(&self.domains, WindowId::PRIMARY, &self.tree).unwrap();
            assert!(self.tree.composite_delegation(self.owner(child), &appearance).is_some());
            assert!(
                self.retained
                    .overlay_fragment(self.owner(self.tags))
                    .is_some_and(|fragment| !fragment.is_empty())
            );
            let popup = self.tag().popup_geometry(self.tree.get_absolute_paint_rect(self.tags).unwrap()).unwrap().popup;
            let point = Point::new(popup.x + 8.0, popup.y + 8.0);
            assert_eq!(self.tree.hit_test_for_routing_in_root(point.x, point.y, Some(self.root)).unwrap().0.widget_id, self.owner(self.tags));
            (child, popup)
        }

        fn assert_dismissed(&mut self, child: NodeId, popup: RectF) {
            assert!(!self.tag().popup_open);
            assert!(!self.tag().in_capture);
            assert!(!self.tag().composite_active());
            assert_eq!(self.tree.children(self.tags), vec![child]);
            let appearance = crate::core::appearance::FrameworkAppearanceSnapshot::capture(&self.domains, WindowId::PRIMARY, &self.tree).unwrap();
            assert!(self.tree.composite_delegation(self.owner(child), &appearance).is_none());
            assert_eq!(self.tag().committed_entries(), &[TagEntry::Item(1), TagEntry::Item(2)]);
            assert_eq!(self.changes.get(), 1, "dismissal must not emit another selection change");
            assert_eq!(self.tag().inline_input.text(), "unfinished");
            assert_eq!(self.text(child), "unfinished", "dismissal must not create or replace a tag draft");
            let point = Point::new(popup.x + 8.0, popup.y + 8.0);
            assert!(
                self.tree
                    .hit_test_for_routing_in_root(point.x, point.y, Some(self.root))
                    .is_none_or(|(hit, _)| hit.widget_id != self.owner(self.tags)),
                "popup input sidecars must retire before paint"
            );
            assert!(self.tree.node(self.tags).unwrap().dirty_paint);
            assert!(self.frame().visual_changed);
            assert!(self.retained.overlay_fragment(self.owner(self.tags)).is_none_or(|fragment| fragment.is_empty()), "retained output must remove the popup");
        }
    }

    #[test]
    fn retained_property_projection_tag_input_preserves_inline_owner() {
        use crate::core::event::UiInteractionPolicy;

        let mut f = OutsidePressFixture::new(TagCreationMode::Hybrid, UiInteractionPolicy::NavigationAndCapture);
        let handle = f.tree.widget_handle::<TagInput>(f.tags).unwrap();
        let relation = f.tree.composite_editor_id(f.owner(f.tags)).unwrap();
        let child = f.tree.children(f.tags)[0];
        let child_handle = f.tree.widget_handle::<crate::widgets::text_field::TextField>(child).unwrap();
        f.tree
            .update_widget(&handle, |tags, effects| {
                tags.items.push(TagItem {
                    id:      3,
                    label:   "Gamma".into(),
                    group:   None,
                    enabled: false,
                });
                tags.max_selections = Some(1);
                effects.invalidate_layout();
            })
            .unwrap();
        f.frame();
        let snapshot = f.tree.composite_editor_snapshot(&relation).unwrap();
        assert!(!f.tree.node(f.tags).unwrap().dirty_layout);
        assert!(
            f.tree
                .update_widget(&handle, |tags, effects| tags.set_selection(&[3, 2, 3, 999, 1], effects))
                .unwrap()
        );
        assert_eq!(f.tag().committed_entries(), &[TagEntry::Item(3), TagEntry::Item(2), TagEntry::Item(1)]);
        assert_eq!(f.tag().committed_order, f.tag().working_order);
        assert_eq!(f.tag().committed_set, f.tag().working_set);
        assert!(!f.tag().popup_open);
        assert!(f.tree.node(f.tags).unwrap().dirty_layout);
        assert_eq!(f.tree.composite_editor_snapshot(&relation).unwrap(), snapshot);
        assert_eq!(f.changes.get(), 0);
        f.frame();
        assert!(!f.tree.node(f.tags).unwrap().dirty_layout);
        let inline_dirty = f.tag().inline_layout_dirty;
        assert!(
            !f.tree
                .update_widget(&handle, |tags, effects| tags.set_selection(&[3, 2, 1, 2, 999], effects))
                .unwrap()
        );
        assert!(!f.tree.node(f.tags).unwrap().dirty_layout);
        assert_eq!(f.tag().inline_layout_dirty, inline_dirty);
        assert!(f.tree.update_widget(&handle, |tags, effects| tags.set_selection(&[], effects)).unwrap());
        assert!(f.tag().committed_entries().is_empty());
        f.frame();

        f.click(f.tags, f.root);
        f.frame();
        assert!(f.tag().popup_open);
        f.type_text("a");
        f.send(
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         Instant::now(),
                key_code:     KeyCode::Left,
                physical_key: PhysicalKeyCode::ArrowLeft,
                reservation:  None,
                modifiers:    Modifiers {
                    shift: true,
                    ..Modifiers::default()
                },
                repeat:       false,
            },
            f.root,
        );
        let snapshot = f.tree.composite_editor_snapshot(&relation).unwrap();
        assert_eq!(snapshot.text, "a");
        assert_ne!(snapshot.selection_anchor, snapshot.selection_focus);
        let popup = (f.tag().popup_open, f.tag().highlighted_index, f.tag().popup_scroll_row);
        let filtered = f.tag().filtered_ids.clone();
        let keyboard = (f.domains.primary_state().focus_manager.focused(), f.domains.primary_state().keyboard_mode);
        assert!(
            f.tree
                .update_widget(&handle, |tags, effects| tags.set_selection(&[3, 1, 3, 999], effects))
                .unwrap()
        );
        assert_eq!(f.tag().committed_entries(), &[TagEntry::Item(3), TagEntry::Item(1)]);
        assert_eq!(f.tree.composite_editor_snapshot(&relation).unwrap(), snapshot);
        assert_eq!((f.tag().popup_open, f.tag().highlighted_index, f.tag().popup_scroll_row), popup);
        assert_eq!(f.tag().filtered_ids, filtered);
        assert_eq!((f.domains.primary_state().focus_manager.focused(), f.domains.primary_state().keyboard_mode), keyboard);
        f.frame();
        assert_eq!(f.tree.composite_editor_snapshot(&relation).unwrap(), snapshot);
        assert!(!f.tree.node(f.tags).unwrap().dirty_layout);
        assert!(!f.tree.update_widget(&handle, |tags, effects| tags.set_selection(&[3, 1], effects)).unwrap());
        assert!(!f.tree.node(f.tags).unwrap().dirty_layout);
        assert_eq!(f.tree.composite_editor_id(f.owner(f.tags)).unwrap(), relation);
        assert_eq!(f.tree.resolve_widget(&child_handle), Ok(child));
        assert_eq!(f.changes.get(), 0);
        let command = Modifiers {
            meta: cfg!(target_os = "macos"),
            ctrl: !cfg!(target_os = "macos"),
            ..Modifiers::default()
        };
        f.send(
            FusedInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                text:      "z".into(),
                modifiers: command,
            },
            f.root,
        );
        assert_eq!(f.tree.composite_editor_snapshot(&relation).unwrap().text, "", "programmatic selection must retain inline undo history");
        assert_eq!(f.changes.get(), 0);

        assert!(f.tree.update_widget(&handle, |tags, effects| tags.set_selection(&[], effects)).unwrap());
        assert!(f.tag().committed_entries().is_empty());
        f.frame();
        assert!(!f.tree.node(f.tags).unwrap().dirty_layout);
        assert!(!f.tree.update_widget(&handle, |tags, effects| tags.set_selection(&[], effects)).unwrap());
        assert!(!f.tree.node(f.tags).unwrap().dirty_layout);
        assert_eq!(f.tree.composite_editor_id(f.owner(f.tags)).unwrap(), relation);
        assert_eq!(f.tree.resolve_widget(&child_handle), Ok(child));
        assert_eq!(f.changes.get(), 0);
        assert!(f.tag().enabled);
        let popup = f.tag().popup_geometry(f.tree.get_absolute_paint_rect(f.tags).unwrap()).unwrap().popup;
        f.click_point(Point::new(popup.x + 20.0, popup.y + ROW_HEIGHT * 0.5), f.root);
        assert_eq!(f.tag().committed_entries(), &[TagEntry::Item(1)]);
        assert_eq!(f.changes.get(), 1, "ordinary selection still uses the installed callback once");
        assert_eq!(f.tree.resolve_widget(&handle), Ok(f.tags));
        assert_eq!(f.tree.resolve_widget(&child_handle), Ok(child));

        let changes = std::rc::Rc::new(Cell::new(0));
        let observed = changes.clone();
        let items = f.tag().items.clone();
        let disabled = f.tree.add_child(
            f.root,
            Box::new(
                TagInput::new()
                    .with_items(items)
                    .with_selection(&[1])
                    .with_enabled(false)
                    .on_change(move |_| observed.set(observed.get() + 1)),
            ),
            None,
            0,
        );
        let disabled_handle = f.tree.widget_handle::<TagInput>(disabled).unwrap();
        let disabled_relation = f.tree.composite_editor_id(f.owner(disabled)).unwrap();
        let disabled_child = f.tree.children(disabled)[0];
        let disabled_child_handle = f.tree.widget_handle::<crate::widgets::text_field::TextField>(disabled_child).unwrap();
        f.frame();
        let disabled_snapshot = f.tree.composite_editor_snapshot(&disabled_relation).unwrap();
        assert!(
            f.tree
                .update_widget(&disabled_handle, |tags, effects| tags.set_selection(&[3, 2, 1, 3, 999], effects))
                .unwrap()
        );
        assert_eq!(f.tree.read_widget(&disabled_handle, TagInput::committed_ids).unwrap(), [3, 2, 1]);
        assert!(!f.tree.read_widget(&disabled_handle, |tags| tags.enabled).unwrap());
        assert_eq!(f.tree.composite_editor_snapshot(&disabled_relation).unwrap(), disabled_snapshot);
        f.frame();
        assert!(!f.tree.node(disabled).unwrap().dirty_layout);
        assert!(
            !f.tree
                .update_widget(&disabled_handle, |tags, effects| tags.set_selection(&[3, 2, 1], effects))
                .unwrap()
        );
        assert!(!f.tree.node(disabled).unwrap().dirty_layout);
        assert_eq!(f.tree.composite_editor_id(f.owner(disabled)).unwrap(), disabled_relation);
        assert_eq!(f.tree.resolve_widget(&disabled_child_handle), Ok(disabled_child));
        assert_eq!(changes.get(), 0);
    }

    #[test]
    fn outside_primary_press_reaches_text_field_on_first_click() {
        for policy in [
            crate::core::event::UiInteractionPolicy::NavigationAndCapture,
            crate::core::event::UiInteractionPolicy::PointerDriven,
        ] {
            for mode in [TagCreationMode::SelectOnly, TagCreationMode::Hybrid] {
                let mut fixture = OutsidePressFixture::new(mode, policy);
                let (child, popup) = fixture.open_and_edit_tags();
                let name = fixture.tree.get_absolute_paint_rect(fixture.name).unwrap();
                assert!(name.bottom() < popup.y, "the real Name target must be above the popup");
                fixture.click(fixture.name, fixture.root);
                assert_eq!(
                    fixture.domains.primary_state().focus_manager.focused(),
                    Some(fixture.owner(fixture.name)),
                    "{mode:?}/{policy:?}: the first outside press must focus Name"
                );
                assert_eq!(fixture.domains.primary_state().keyboard_mode, crate::core::event::KeyboardAuthorityMode::Capture);
                assert!(!fixture.tree.node(fixture.button).unwrap().dirty_paint, "unrelated sibling paint must remain clean");
                assert!(!fixture.tree.node(fixture.button).unwrap().dirty_layout);
                fixture.assert_dismissed(child, popup);
                fixture.type_text("name-only-marker");
                assert_eq!(fixture.text(fixture.name).replace("name-only-marker", ""), "Name seed");
                assert!(fixture.text(fixture.name).contains("name-only-marker"));
                assert_eq!(fixture.text(child), "unfinished");
                assert_eq!(fixture.changes.get(), 1);
                fixture.frame();
                assert_eq!(fixture.domains.primary_state().focus_manager.focused(), Some(fixture.owner(fixture.name)));
            }
        }
    }

    #[test]
    fn outside_primary_press_reaches_button_once_without_bypassing_root() {
        for policy in [
            crate::core::event::UiInteractionPolicy::NavigationAndCapture,
            crate::core::event::UiInteractionPolicy::PointerDriven,
        ] {
            let mut fixture = OutsidePressFixture::new(TagCreationMode::Hybrid, policy);
            let (child, popup) = fixture.open_and_edit_tags();
            fixture.click(fixture.button, fixture.root);
            assert_eq!(fixture.clicks.get(), 1);
            assert_eq!(fixture.domains.primary_state().focus_manager.focused(), Some(fixture.owner(fixture.button)));
            assert_eq!(fixture.domains.primary_state().keyboard_mode, crate::core::event::KeyboardAuthorityMode::Navigation);
            fixture.assert_dismissed(child, popup);
            assert_eq!(fixture.clicks.get(), 1);

            let mut bounded = OutsidePressFixture::new(TagCreationMode::Hybrid, policy);
            bounded.open_and_edit_tags();
            let point = bounded.tree.get_absolute_paint_rect(bounded.button).unwrap();
            assert!(
                bounded
                    .tree
                    .hit_test_for_routing_in_root(point.x + 2.0, point.y + 2.0, Some(bounded.tags))
                    .is_none()
            );
            bounded.click(bounded.button, bounded.tags);
            assert_eq!(bounded.clicks.get(), 0, "an excluded sibling must not receive the original press");
            assert_ne!(bounded.domains.primary_state().focus_manager.focused(), Some(bounded.owner(bounded.button)));
            assert_eq!(bounded.text(bounded.name), "Name seed");
            assert_eq!(bounded.tag().committed_entries(), &[TagEntry::Item(1), TagEntry::Item(2)]);
            assert_eq!(bounded.changes.get(), 1);
        }
    }
}
