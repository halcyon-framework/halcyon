use crate::core::event::KeyCode;
// SPEC-HAL-011: Button (Interactive Control)
// SPEC-HAL-021: Hover animation support

use std::cell::Cell;

pub use crate::core::appearance::{ButtonTone, ToolbarButtonTone};

use crate::{
    core::{
        animation::{Animation, AnimationSample, Easing, TransitionHandle},
        appearance::{
            AppearanceConfigurationId, AppearanceConfigurationOwner, AppearanceFallbackPolicy, AppearancePrimitive, AppearanceProblem,
            AppearanceResolutionInput, AppearanceRole, AppearanceSelector, AppearanceSurface, AppearanceValueResolution, ButtonAppearanceConfiguration,
            ButtonAppearanceContract, ButtonAppearanceDefinition, ButtonAppearanceFacts, ButtonAppearanceMetrics, ButtonInstanceAppearance,
            ButtonMaterialPolicy, FocusCueModality, PreparedButtonStyle, ProductSelectionFact, ResolvedButtonAppearance, UnresolvedAppearance,
            UnresolvedButtonStyle,
        },
        event::{CursorIcon, Event, EventPhase, PointerEventKind, PointerType},
        icon::{IconId, IconSize},
        layout::{Borders, Constraints, LayoutResult, Margins, Padding, compute_box_model, shrink_constraints},
        math::{RectF, Size},
        paint::{Color, LAYER_CONTENT, LAYER_FOCUS, RoundedCorners, SurfaceFill, ZIndex},
        paragraph::TextAlign,
        scene_identity::SceneNodeKey,
        text_engine::{compute_control_line_height, compute_control_text_baseline_y, draw_text_debug_overlay},
        theme::Theme,
        widget::{
            DiscreteActivationRetirement, DiscreteActivationState, DiscretePointerTransition, EventContext, LayoutContext, PaintContext, UpdateContext, Widget,
            WidgetDowncast,
        },
        widget_tree::{NodeId, WidgetHandle, WidgetInvalidation},
    },
    model::form_binder::{BindingKey, ChangeWriter},
    platform::font_manager::DesktopFont,
    renderer::{
        image_binding::{ImageBindingFailure, ImageBindingIdentity, ImageBindingSampling},
        sdf_material_status::{CHAMPAGNE_V4_RADIUS, ChampagneV4Basis, SdfMaterialRevision, SdfMaterialSource},
    },
    runtime::actions::{ActionActivationToken, ActionMark, ActionProjection},
    utils::id::WidgetInternalId,
};

/// Legacy visual interaction state of a [`Button`].
///
/// Activation eligibility belongs to the shared activation lifetime, not this value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonState {
    /// Resting feedback without hover or press emphasis.
    Normal,

    /// Hover feedback while no eligible press takes precedence.
    Hovered,

    /// Press feedback; this value alone does not authorize an activation.
    Pressed,
}

/// Visible standalone content; the ordinary action and descriptive name stay unchanged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonPresentation {
    /// Show standalone text without the action's icon.
    Text,

    /// Show the available icon while retaining a nonblank authored name.
    Icon,

    /// Allow both text and icon content; the default presentation.
    #[default]
    TextAndIcon,
}

/// Rejection of a standalone content choice in [`Button::try_with_presentation`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonPresentationError {
    /// A nondefault presentation was requested for an explicit child-backed button.
    ChildBacked,

    /// Icon-only presentation was requested without a nonblank authored text name.
    MissingName,
}

#[derive(Debug, Clone, PartialEq)]
enum RequestedButtonAppearance {
    Prepared(PreparedButtonStyle, Option<ProductSelectionFact>),
    InlineChrome,
    ToolbarChrome(ToolbarButtonTone, Option<ProductSelectionFact>),
    Tone(ButtonTone),
}

impl std::fmt::Display for ButtonPresentationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ChildBacked => "nondefault Button presentation requires standalone content",
            Self::MissingName => "icon Button presentation requires a nonblank authored name",
        })
    }
}
impl std::error::Error for ButtonPresentationError {}

/// Failure to admit or resolve a Button appearance at its existing owner.
#[derive(Debug, Clone, PartialEq)]
pub enum ButtonAppearanceError {
    /// The appearance configuration could not prepare the requested style.
    UnresolvedStyle(UnresolvedButtonStyle),

    /// The prepared style could not resolve the supplied appearance facts.
    UnresolvedRequest(UnresolvedAppearance),

    /// The instance or selection input violates the appearance contract.
    InvalidInput(AppearanceProblem),

    /// A surface requires a capability not admitted by this Button paint path.
    PendingCapabilityAdmission {
        /// The surface whose requested lowering is unavailable.
        surface: AppearanceSurface,
    },

    /// An admitted image generation is no longer available for the request.
    ImageResourceUnavailable {
        /// The exact image generation that failed the resource check.
        identity: crate::renderer::image_binding::ImageBindingIdentity,

        /// The typed resource-availability failure for that generation.
        failure: crate::renderer::image_binding::ImageBindingFailure,
    },

    /// Required framework appearance facts have not been published for resolution.
    MissingFrameworkPublication,
}

/// The consumer inherits its paint owner's surface, canonical clips and
/// main/overlay scope; appearance cannot select or escape them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAppearanceScope {
    /// Use the widget's existing paint owner, surface, clips and main/overlay scope.
    InheritedWidget,
}

/// Supported Button lowering, not evidence of Compile, submission or presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAppearancePrimitiveProfile {
    /// A solid surface handled by the rounded-rectangle paint path.
    SolidRoundedRect,

    /// A gradient surface handled by the rounded-rectangle paint path.
    GradientRoundedRect,

    /// A stroke handled by the rounded-rectangle border path.
    BorderRoundedRect,

    /// An admitted image surface handled by the ordinary Image rectangle path.
    ImageRect {
        /// The published image generation used by this layer.
        identity: ImageBindingIdentity,

        /// The sampling policy retained by that image binding.
        sampling: ImageBindingSampling,

        /// CPU resource observation taken when inspection is requested. Failure
        /// does not change the published values or select a fallback.
        availability: Result<(), ImageBindingFailure>,
    },

    /// SPEC-R-019 material lowered to ordinary Image cells, without cell identity.
    NinePatchImageCells {
        /// The underlying published image generation shared by the cells.
        identity: ImageBindingIdentity,

        /// The sampling policy retained by that image binding.
        sampling: ImageBindingSampling,

        /// Current CPU availability observation, not a resource lease or output receipt.
        availability: Result<(), ImageBindingFailure>,
    },
}

/// One published appearance layer and the Button paint path that consumes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonAppearanceLayerInspection {
    /// The layer's semantic composition role.
    pub role: AppearanceRole,

    /// The Z index used by the Button within its inherited paint scope.
    pub z_index: ZIndex,

    /// The primitive path and, for images, the current availability observation.
    pub profile: ButtonAppearancePrimitiveProfile,
}

/// An on-demand copy of the coherent last Update publication and its consumer
/// profile. It does not resolve a pending replacement or refresh framework facts.
/// Image availability is a separate observation, not execution evidence or a lease.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonAppearanceInspection {
    /// The last Update's resolved appearance or its typed resolution failure.
    pub resolution: Result<ResolvedButtonAppearance, ButtonAppearanceError>,

    /// The existing paint scope inherited by this Button.
    pub scope: ButtonAppearanceScope,

    /// The Button content's Z index within that scope.
    pub content_z_index: ZIndex,

    /// Published composition layers in order; empty when resolution failed.
    pub layers: Vec<ButtonAppearanceLayerInspection>,
}

const BUTTON_CONTENT_Z_INDEX: ZIndex = LAYER_CONTENT + 2;

fn appearance_layer_z_index(role: AppearanceRole) -> ZIndex {
    match role {
        AppearanceRole::Underlay => LAYER_CONTENT - 1,
        AppearanceRole::Surface => LAYER_CONTENT,
        AppearanceRole::Border => LAYER_CONTENT + 1,
        AppearanceRole::Overlay => LAYER_FOCUS,
        AppearanceRole::FocusCue => LAYER_FOCUS + 1,
    }
}

/// Explicit SDF appearance selected through [`Button::request_sdf_material`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSdfRestingProfile {
    /// Light palette of the original SDF material profile.
    Light,

    /// Dark palette of the original SDF material profile.
    Dark,

    /// Light palette of the second SDF material profile, with press input.
    LightV2,

    /// Dark palette of the second SDF material profile, with press input.
    DarkV2,

    /// Light palette of the third SDF material profile, using a stable basis revision.
    LightV3,

    /// Dark palette of the third SDF material profile, using a stable basis revision.
    DarkV3,

    /// Rounded gold face with four enabled interaction cells and a static disabled face.
    /// Supports scales from 0.5× through 4× for faces at least 16 logical units on each axis.
    ChampagneV4,
}

impl ButtonSdfRestingProfile {
    fn is_v3(self) -> bool {
        matches!(self, Self::LightV3 | Self::DarkV3)
    }

    fn uses_basis_revision(self) -> bool {
        self.is_v3() || self == Self::ChampagneV4
    }

    fn follows_press(self) -> bool {
        !matches!(self, Self::Light | Self::Dark)
    }
}

/// Failure to replace an explicit SDF material request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSdfRequestError {
    /// A required checked material or basis revision cannot advance further.
    RevisionOverflow,
}

impl std::fmt::Display for ButtonSdfRequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Button SDF material revision exhausted")
    }
}

impl std::error::Error for ButtonSdfRequestError {}

/// Prospective owner input for later engine K admission, never committed paint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ButtonSdfRequestSnapshot {
    pub(crate) profile:        ButtonSdfRestingProfile,
    pub(crate) pressed:        bool,
    pub(crate) hovered:        bool,
    pub(crate) revision:       SdfMaterialRevision,
    pub(crate) basis_revision: SdfMaterialRevision,
    pub(crate) source:         SdfMaterialSource,
}

#[derive(Default)]
pub(crate) struct ButtonSdfRequestState {
    prospective:       Option<ButtonSdfRestingProfile>,
    published:         Option<ButtonSdfRestingProfile>,
    published_basis:   Option<ChampagneV4Basis>,
    published_pressed: bool,
    published_hovered: bool,
    revision:          Option<SdfMaterialRevision>,
    basis_revision:    Option<SdfMaterialRevision>,
    pending:           bool,
    suppressed:        bool,
}

impl ButtonSdfRequestState {
    fn request(&mut self, profile: Option<ButtonSdfRestingProfile>) -> Result<(), ButtonSdfRequestError> {
        if profile == self.prospective {
            return Ok(());
        }
        if profile != self.published {
            if let Some(revision) = self.revision {
                // Pure preflight only. Revision publication remains in Update.
                revision.checked_increment().map_err(|_| ButtonSdfRequestError::RevisionOverflow)?;
            }
            if profile.is_some_and(ButtonSdfRestingProfile::uses_basis_revision) || self.published.is_some_and(ButtonSdfRestingProfile::uses_basis_revision) {
                if let Some(basis) = self.basis_revision {
                    basis.checked_increment().map_err(|_| ButtonSdfRequestError::RevisionOverflow)?;
                }
            }
        }
        self.prospective = profile;
        self.pending = true;
        Ok(())
    }

    fn publish(&mut self, prepared_style_controls: bool, facts: ButtonAppearanceFacts) -> Result<(), ButtonSdfRequestError> {
        self.publish_inputs(prepared_style_controls, facts.enabled, facts.pressed, facts.hovered)
    }

    /// Closed additional V3 consumer: no Button appearance facts or selector.
    pub(crate) fn publish_v3(&mut self, enabled: bool, dark: bool) -> Result<(), ButtonSdfRequestError> {
        self.request(Some(if dark { ButtonSdfRestingProfile::DarkV3 } else { ButtonSdfRestingProfile::LightV3 }))?;
        self.publish_inputs(false, enabled, false, false)
    }

    fn publish_inputs(
        &mut self,
        prepared_style_controls: bool,
        enabled: bool,
        physical_pressed: bool,
        hovered_input: bool,
    ) -> Result<(), ButtonSdfRequestError> {
        let champagne = self.prospective == Some(ButtonSdfRestingProfile::ChampagneV4);
        let basis = champagne.then_some(if enabled { ChampagneV4Basis::Enabled } else { ChampagneV4Basis::Disabled });
        let suppressed = prepared_style_controls || (!enabled && !champagne);
        let stable_basis = self.prospective.is_some_and(ButtonSdfRestingProfile::uses_basis_revision)
            || self.published.is_some_and(ButtonSdfRestingProfile::uses_basis_revision);
        let basis_changed = stable_basis && (self.prospective != self.published || suppressed != self.suppressed || basis != self.published_basis);
        let pressed = !suppressed && enabled && self.prospective.is_some_and(ButtonSdfRestingProfile::follows_press) && physical_pressed;
        let hovered = !suppressed && champagne && enabled && hovered_input;
        let interaction_changed = pressed != self.published_pressed || hovered != self.published_hovered;
        if !self.pending && !interaction_changed && !basis_changed {
            self.suppressed = suppressed;
            return Ok(());
        }
        if self.prospective != self.published || interaction_changed || basis_changed {
            let revision = match self.revision {
                Some(revision) => revision.checked_increment().map_err(|_| ButtonSdfRequestError::RevisionOverflow),
                None => Ok(SdfMaterialRevision::initial()),
            };
            let revision = match revision {
                Ok(revision) => revision,
                Err(error) => {
                    self.prospective = self.published;
                    self.pending = false;
                    return Err(error);
                }
            };
            let basis_revision = if stable_basis {
                match self.basis_revision {
                    Some(basis) if !basis_changed => basis,
                    Some(basis) => basis.checked_increment().map_err(|_| ButtonSdfRequestError::RevisionOverflow)?,
                    None => SdfMaterialRevision::initial(),
                }
            } else {
                revision
            };
            self.revision = Some(revision);
            self.basis_revision = Some(basis_revision);
            self.published = self.prospective;
            self.published_basis = basis;
            self.published_pressed = pressed;
            self.published_hovered = hovered;
        }
        self.suppressed = suppressed;
        self.pending = false;
        Ok(())
    }

    pub(crate) fn snapshot(&self) -> Option<ButtonSdfRequestSnapshot> {
        if self.suppressed {
            return None;
        }
        let profile = self.published?;
        let source = match profile {
            ButtonSdfRestingProfile::Light | ButtonSdfRestingProfile::Dark => SdfMaterialSource::V1 {
                dark: profile == ButtonSdfRestingProfile::Dark,
            },
            ButtonSdfRestingProfile::LightV2 | ButtonSdfRestingProfile::DarkV2 => SdfMaterialSource::V2 {
                dark: profile == ButtonSdfRestingProfile::DarkV2,
            },
            ButtonSdfRestingProfile::LightV3 | ButtonSdfRestingProfile::DarkV3 => SdfMaterialSource::V3 {
                dark: profile == ButtonSdfRestingProfile::DarkV3,
            },
            ButtonSdfRestingProfile::ChampagneV4 => SdfMaterialSource::ChampagneV4(self.published_basis.expect("published ChampagneV4 basis")),
        };
        Some(ButtonSdfRequestSnapshot {
            profile,
            pressed: self.published_pressed,
            hovered: self.published_hovered,
            revision: self.revision?,
            basis_revision: self.basis_revision?,
            source,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonMaterialSelection {
    Theme,
    Explicit,
}

/// A retained control with ordinary pointer and keyboard activation.
///
/// Use [`Self::new`] for an existing content node or [`Self::with_text`] for
/// standalone text. Constructors use enabled policy, theme padding, centered
/// captions and no local callback or binding. Managed action enrollment uses
/// the same activation owner and requires authored local effects to be absent.
///
/// For a handler over View state, declare the button with
/// [`ViewBuilder::button`](crate::core::composition::ViewBuilder::button) and
/// [`ViewButton::on_click`](crate::core::composition::ViewButton::on_click).
/// View stores `Fn(&mut M)` and calls it during existing command delivery and
/// settlement. In this path the real Button captures only the weak command
/// emitter and immutable mapping identity. An explicit custom Screen ordinarily
/// uses [`Self::on_click`] to forward intent through
/// [`LocalCommands`](crate::model::local_commands::LocalCommands).
pub struct Button {
    id:               WidgetInternalId,
    enabled:          bool,
    pointer_cursor:   bool,
    dialog_neighbors: Option<[WidgetHandle<Button>; 2]>,

    /// Explicit content node owned by the widget tree.
    /// `None` for standalone construction with [`Self::with_text`].
    pub child: Option<NodeId>,

    /// Standalone caption and authored name, stored without a child node.
    /// Used by [`Self::with_text`]; an action projection may supply visible content.
    pub text: Option<String>,

    presentation:      ButtonPresentation,
    typography:        Option<crate::core::paragraph::TextStyle>,
    text_offset_y:     f32,
    caption_alignment: TextAlign,

    /// Per-instance logical padding; `None` uses the theme geometry tokens.
    /// [`Self::with_padding`] sets the same amount on all four sides.
    pub padding: Option<Padding>,

    /// Legacy visual projection; activation eligibility is stored separately.
    pub state: ButtonState,

    activation: DiscreteActivationState,

    /// Context-free local activation callback, absent by default.
    /// It runs before a configured boolean binding emission. Managed action
    /// enrollment requires this callback and the local binding to be absent.
    pub on_click: Option<Box<dyn FnMut()>>,

    /// SPEC-HAL-141: Layout-computed bounds for hit-testing.
    /// NOT authoritative geometry - WidgetNode owns that.
    /// Written: layout phase only. Read: event handlers.
    pub layout_bounds: Size,

    // Resolved in Layout for the standalone icon content clip.
    stock_icon_inset: Option<f32>,

    /// Button-owned hover lifecycle fact; pressing does not erase hover.
    hovered: bool,

    /// SPEC-HAL-021: Cached hover animation value in `[0.0, 1.0]`.
    /// Sampled during update; never semantic truth for appearance resolution.
    /// Exposed for testing.
    pub hover_t: Cell<f32>,

    /// SPEC-HAL-021: Handle to active hover animation (if any)
    /// Completed handles are cleared during update.
    /// Exposed for testing.
    pub hover_anim: Cell<Option<TransitionHandle>>,

    /// SPEC-HAL-021-A: Cached pressed animation value in `[0.0, 1.0]`.
    /// Visual-only, no semantic coupling. Exposed for testing.
    pub pressed_t: Cell<f32>,

    /// SPEC-HAL-021-A: Handle to active pressed animation (if any)
    /// Exposed for testing.
    pub pressed_anim: Cell<Option<TransitionHandle>>,

    // Preserve the event's existing animation admission; Timeline writes occur
    // only in update. A false admission publishes the instant terminal value.
    pending_hover_animation:   Option<(Animation<f32>, bool)>,
    pending_pressed_animation: Option<(Animation<f32>, bool)>,
    requested_appearance:      Option<RequestedButtonAppearance>,
    focus_cue_modality:        FocusCueModality,
    material_selection:        ButtonMaterialSelection,
    sdf_request:               ButtonSdfRequestState,
    appearance_pending:        bool,

    /// Padding published before layout, with no interaction facts.
    appearance_metrics: Option<ButtonAppearanceMetrics>,

    /// The explicit tone settled alongside paint and caption metrics in Update.
    published_tone: Option<ButtonTone>,

    /// Immutable last update result; paint cannot publish or mutate it.
    resolved_appearance: Result<ResolvedButtonAppearance, ButtonAppearanceError>,

    /// Ordinary chrome retained while a prospective material has no commitment.
    pending_ordinary_appearance: Option<Box<Result<ResolvedButtonAppearance, ButtonAppearanceError>>>,

    /// Geometry qualification published with the resolved values.
    default_relief_published: bool,

    /// SPEC-HAL-207: Binding for click emission via ChangeWriter.
    binding: Option<(BindingKey, ChangeWriter)>,
}

impl Button {
    /// Select visible standalone content at construction, retaining the resolved action name.
    ///
    /// Returns [`ButtonPresentationError::ChildBacked`] for a nondefault choice
    /// with an explicit child, or [`ButtonPresentationError::MissingName`] for
    /// icon-only content without a nonblank authored text name.
    pub fn try_with_presentation(mut self, presentation: ButtonPresentation) -> Result<Self, ButtonPresentationError> {
        if presentation != ButtonPresentation::TextAndIcon && self.child.is_some() {
            return Err(ButtonPresentationError::ChildBacked);
        }

        if presentation == ButtonPresentation::Icon && self.text.as_ref().is_none_or(|name| name.trim().is_empty()) {
            return Err(ButtonPresentationError::MissingName);
        }

        self.presentation = presentation;

        Ok(self)
    }

    /// Adds an explicit caption placement offset in logical pixels.
    /// Negative moves text up; zero preserves the theme baseline. Layout and hit bounds are unchanged.
    ///
    /// Rejects a nonfinite offset with [`crate::core::text_engine::TextInputError::PositionOverflow`].
    pub fn with_text_offset_y(mut self, offset: f32) -> Result<Self, crate::core::text_engine::TextInputError> {
        if !offset.is_finite() {
            return Err(crate::core::text_engine::TextInputError::PositionOverflow);
        }

        self.text_offset_y = offset;

        Ok(self)
    }

    /// Replace the caption's vertical offset during an update, invalidating paint only.
    ///
    /// Returns `Ok(false)` when equal and `Ok(true)` when changed. A nonfinite
    /// offset returns [`crate::core::text_engine::TextInputError::PositionOverflow`]
    /// without changing the prior offset. Units and direction match [`Self::with_text_offset_y`].
    pub fn set_text_offset_y(&mut self, offset: f32, cx: &mut UpdateContext) -> Result<bool, crate::core::text_engine::TextInputError> {
        if !offset.is_finite() {
            return Err(crate::core::text_engine::TextInputError::PositionOverflow);
        }

        if self.text_offset_y == offset {
            return Ok(false);
        }

        self.text_offset_y = offset;
        cx.invalidate_paint();

        Ok(true)
    }

    /// Select standalone caption alignment during construction; the default is center.
    ///
    /// This changes paint placement within the content allocation, not layout or hit bounds.
    pub fn with_caption_alignment(mut self, alignment: TextAlign) -> Self {
        self.caption_alignment = alignment;
        self
    }

    /// Select how this Button shows its navigation focus cue.
    /// Pointer and keyboard activation still use the normal focus lifecycle.
    /// This construction-time choice defaults to [`FocusCueModality::Default`].
    pub fn with_focus_cue_modality(mut self, modality: FocusCueModality) -> Self {
        self.focus_cue_modality = modality;
        self
    }

    /// Replace caption alignment during an update, invalidating paint only when changed.
    ///
    /// Returns `false` for equal alignment and `true` after a change. Layout and
    /// input geometry are unchanged, as with [`Self::with_caption_alignment`].
    pub fn set_caption_alignment(&mut self, alignment: TextAlign, cx: &mut UpdateContext) -> bool {
        if self.caption_alignment == alignment {
            return false;
        }

        self.caption_alignment = alignment;
        cx.invalidate_paint();

        true
    }

    /// Install a validated explicit style for standalone text during construction.
    ///
    /// Child-backed buttons return [`crate::core::text_engine::TextInputError::UnsupportedTypography`];
    /// configure their content widget instead. Invalid styles return their validation error.
    pub fn with_typography(mut self, style: crate::core::paragraph::TextStyle) -> Result<Self, crate::core::text_engine::TextInputError> {
        if self.child.is_some() {
            return Err(crate::core::text_engine::TextInputError::UnsupportedTypography);
        }

        style.validate()?;

        self.typography = Some(style);

        Ok(self)
    }

    /// Replace standalone typography during a checked update; `None` restores theme typography.
    ///
    /// Returns `Ok(false)` for an equal style, or `Ok(true)` after changing it
    /// and invalidating layout. `Some` is unsupported for child-backed buttons.
    /// Unsupported or invalid input leaves the existing style unchanged.
    pub fn set_typography(
        &mut self,
        style: Option<crate::core::paragraph::TextStyle>,
        cx: &mut UpdateContext,
    ) -> Result<bool, crate::core::text_engine::TextInputError> {
        if self.child.is_some() && style.is_some() {
            return Err(crate::core::text_engine::TextInputError::UnsupportedTypography);
        }

        if let Some(style) = &style {
            style.validate()?;
        }

        if self.typography == style {
            return Ok(false);
        }

        self.typography = style;
        cx.invalidate_layout();

        Ok(true)
    }

    /// Create an enabled button around an existing content node.
    ///
    /// This stores the ID without mounting or validating the child. The widget
    /// tree owns its lifetime and layout. Padding and material follow the theme;
    /// no local callback or binding is installed.
    pub fn new(child: NodeId) -> Self {
        Self::new_explicit_child(Some(child))
    }

    pub(crate) fn new_explicit_child(explicit_child: Option<NodeId>) -> Self {
        Self {
            id:                          WidgetInternalId::new(),
            enabled:                     true,
            pointer_cursor:              false,
            dialog_neighbors:            None,
            child:                       explicit_child,
            text:                        None,
            presentation:                ButtonPresentation::default(),
            typography:                  None,
            text_offset_y:               0.0,
            caption_alignment:           TextAlign::Center,
            // None = use theme.geometry.button.padding_x/padding_y
            padding:                     None,
            state:                       ButtonState::Normal,
            activation:                  DiscreteActivationState::new(),
            on_click:                    None,
            layout_bounds:               Size::zero(),
            stock_icon_inset:            None,
            hovered:                     false,
            hover_t:                     Cell::new(0.0),
            hover_anim:                  Cell::new(None),
            pressed_t:                   Cell::new(0.0),
            pressed_anim:                Cell::new(None),
            pending_hover_animation:     None,
            pending_pressed_animation:   None,
            requested_appearance:        None,
            focus_cue_modality:          FocusCueModality::Default,
            material_selection:          ButtonMaterialSelection::Theme,
            sdf_request:                 ButtonSdfRequestState::default(),
            appearance_pending:          true,
            appearance_metrics:          None,
            resolved_appearance:         Err(ButtonAppearanceError::MissingFrameworkPublication),
            pending_ordinary_appearance: None,
            default_relief_published:    false,
            published_tone:             None,
            binding:                     None,
        }
    }

    /// SPEC-HAL-319: Standalone constructor for runtime composition.
    /// No child node — text is rendered directly from the stored String.
    ///
    /// Creates an enabled button with theme padding/material, centered caption,
    /// zero text offset and no explicit typography, callback or binding.
    pub fn with_text(text: impl Into<String>) -> Self {
        Self {
            id:                          WidgetInternalId::new(),
            enabled:                     true,
            pointer_cursor:              false,
            dialog_neighbors:            None,
            child:                       None,
            text:                        Some(text.into()),
            presentation:                ButtonPresentation::default(),
            typography:                  None,
            text_offset_y:               0.0,
            caption_alignment:           TextAlign::Center,
            padding:                     None,
            state:                       ButtonState::Normal,
            activation:                  DiscreteActivationState::new(),
            on_click:                    None,
            layout_bounds:               Size::zero(),
            stock_icon_inset:            None,
            hovered:                     false,
            hover_t:                     Cell::new(0.0),
            hover_anim:                  Cell::new(None),
            pressed_t:                   Cell::new(0.0),
            pressed_anim:                Cell::new(None),
            pending_hover_animation:     None,
            pending_pressed_animation:   None,
            requested_appearance:        None,
            focus_cue_modality:          FocusCueModality::Default,
            material_selection:          ButtonMaterialSelection::Theme,
            sdf_request:                 ButtonSdfRequestState::default(),
            appearance_pending:          true,
            appearance_metrics:          None,
            resolved_appearance:         Err(ButtonAppearanceError::MissingFrameworkPublication),
            pending_ordinary_appearance: None,
            default_relief_published:    false,
            published_tone:             None,
            binding:                     None,
        }
    }

    // NOTE: Dialog installs these concrete neighbors once for its fresh, complete action group.
    pub(crate) fn set_dialog_neighbors(&mut self, previous: WidgetHandle<Button>, next: WidgetHandle<Button>) {
        self.dialog_neighbors = Some([previous, next]);
    }

    /// Select the initial enabled policy; the constructor default is `true`.
    /// Mounted changes use the widget tree's deferred availability requests.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Request a hand cursor for in-bounds mouse input. Disabled by default.
    /// Only qualifying enabled, routed mouse input can request this visual affordance.
    pub fn with_pointer_cursor(mut self, enabled: bool) -> Self {
        self.pointer_cursor = enabled;
        self
    }

    /// Return this Button's current enabled policy flag.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub(crate) fn action_gate_revision(&self) -> Option<u64> {
        self.activation.owner_gate_revision()
    }

    /// HAL-424 binds a concrete ordinary Button to the existing widget-origin
    /// activation channel, without introducing a second click implementation.
    pub(crate) fn bind_window_command_activation(&mut self, activation: ActionActivationToken) -> bool {
        if self.on_click.is_some() || self.binding.is_some() {
            return false;
        }
        let Some(retired) = self.activation.enroll_owner_activation(activation) else {
            return false;
        };
        if retired.changed() {
            self.on_discrete_activation_retired(retired);
        }
        true
    }

    /// Existing isolated appearance fixtures inject presentation only.
    #[cfg(test)]
    pub(crate) fn set_action_projection(&mut self, projection: Option<ActionProjection>) -> bool {
        let retired = self.activation.enroll_managed();
        if retired.changed() {
            self.on_discrete_activation_retired(retired);
        }
        self.activation
            .replace_action_projection(projection)
            .is_some_and(|previous| self.action_content_changed(previous.as_ref()))
    }

    fn action_content_changed(&self, previous: Option<&ActionProjection>) -> bool {
        self.content_from_projection(previous) != self.action_content()
    }

    fn activate_local(&mut self) {
        if let Some(callback) = &mut self.on_click {
            callback();
        }
        if let Some((key, writer)) = &self.binding {
            writer.set_bool(*key, true);
        }
    }

    fn action_content(&self) -> (ActionMark, Option<IconId>, Option<&str>) {
        self.content_from_projection(self.activation.action_projection())
    }

    fn content_from_projection<'a>(&self, projection: Option<&'a ActionProjection>) -> (ActionMark, Option<IconId>, Option<&'a str>) {
        let Some(projection) = projection else {
            return (ActionMark::None, None, None);
        };
        let caption = projection
            .facts
            .label
            .as_deref()
            .or_else(|| self.text.as_ref().is_some_and(String::is_empty).then_some(projection.label.as_str()));
        (projection.facts.mark, projection.icon, caption)
    }

    fn uses_square_icon(&self, theme: &Theme, padding: Padding) -> bool {
        self.uses_stock_padding(theme, padding) && theme.desktop_square_icon_button()
    }

    fn uses_stock_padding(&self, theme: &Theme, padding: Padding) -> bool {
        let geometry = theme.geometry.button;
        self.padding.is_none() && padding == Padding::symmetric(geometry.padding_x, geometry.padding_y)
    }

    fn requested_tone(&self) -> Option<ButtonTone> {
        match self.requested_appearance {
            Some(RequestedButtonAppearance::Tone(tone)) => Some(tone),
            _ => None,
        }
    }

    fn caption_role(tone: Option<ButtonTone>) -> DesktopFont {
        if tone == Some(ButtonTone::Primary) { DesktopFont::SemiBold } else { DesktopFont::Medium }
    }

    fn paint_icon_content(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        text: &str,
        font: crate::core::text_engine::UiText,
        typography: Option<&crate::core::paragraph::TextStyle>,
        appearance: &ResolvedButtonAppearance,
        color: Color,
    ) {
        let mut padding = appearance.metrics().padding;
        if self.uses_square_icon(cx.theme, padding) {
            padding.left = padding.top;
            padding.right = padding.bottom;
        }
        if let Some(inset) = self.stock_icon_inset {
            padding.top = inset;
            padding.bottom = inset;
        }
        let content = RectF::new(
            rect.x + padding.left,
            rect.y + padding.top,
            (rect.width - padding.left - padding.right).max(0.0),
            (rect.height - padding.top - padding.bottom).max(0.0),
        );
        let (mark, icon, _) = self.action_content();
        let glyph = IconSize::S.logical_px();
        let mark_slot = if mark == ActionMark::None { 0.0 } else { glyph + cx.theme.spacing.s };
        let available_width = (content.width - mark_slot).max(0.0);
        if available_width <= 0.0 || content.height <= 0.0 {
            return;
        }
        let registered = icon.and_then(|id| cx.icon_registry.get(id));
        let mut fitted_style = typography.cloned();
        let mut fitted_font = font;
        fitted_font.size = typography.map_or(font.size, |style| style.font_size);
        let mut fallback = None;
        let ink_width = if registered.is_some() {
            glyph.min(available_width).min(content.height)
        } else {
            // Keep the existing baseline/offset owner and bound its actual glyph box.
            let center_y = rect.center().y + cx.theme.typography.baseline_offset + self.text_offset_y;
            let available_height = (2.0 * (center_y - content.y).min(content.bottom() - center_y)).max(0.0);
            if available_height <= 0.0 {
                return;
            }
            let mut run = fitted_font
                .shape_styled(cx.text_engine, text, fitted_style.as_ref())
                .expect("Button descriptive content");
            let metrics = fitted_font
                .run_metrics(cx.text_engine, &run, fitted_style.as_ref())
                .expect("Button descriptive metrics");
            let glyph_height = metrics.ascent + metrics.descent;
            let height = if self.stock_icon_inset.is_some() { glyph_height } else { run.height.max(glyph_height) };
            let scale = (available_width / run.width.max(f32::MIN_POSITIVE))
                .min(available_height / height.max(f32::MIN_POSITIVE))
                .min(1.0);
            if scale < 1.0 {
                let original_size = fitted_font.size;
                fitted_font.size = (fitted_font.size * scale).next_down();
                if !fitted_font.size.is_finite() || fitted_font.size <= 0.0 {
                    return;
                }
                if let Some(style) = &mut fitted_style {
                    style.font_size = fitted_font.size;
                    style.cluster_gap = crate::core::text_shaper::ClusterGap::new(style.cluster_gap.value() * (fitted_font.size / original_size))
                        .expect("proportional validated cluster gap");
                }
                run = fitted_font
                    .shape_styled(cx.text_engine, text, fitted_style.as_ref())
                    .expect("Button fitted descriptive content");
            }
            let width = run.width;
            fallback = Some(run);
            width
        };
        let block_width = mark_slot + ink_width;
        let x = match self.caption_alignment {
            TextAlign::Center => rect.center().x - block_width * 0.5,
            TextAlign::Left => content.x,
            TextAlign::Right => content.right() - block_width,
        }
        .max(content.x)
        .min((content.right() - block_width).max(content.x));
        cx.scene.begin_clip(content, None);
        let mark_icon = match mark {
            ActionMark::On => Some(IconId::CHECK),
            ActionMark::Mixed => Some(IconId::MINUS),
            ActionMark::Off | ActionMark::None => None,
        };
        if let Some(mark) = mark_icon.and_then(|id| cx.icon_registry.get(id)) {
            let size = glyph.min(content.height);
            let mark = cx.icon_registry.presentation(mark, size);
            cx.scene
                .push_icon(mark, x, content.center().y - size * 0.5, size, color, BUTTON_CONTENT_Z_INDEX);
        }
        if let Some(icon) = registered {
            let icon = cx.icon_registry.presentation(icon, ink_width);
            cx.scene
                .push_icon(icon, x + mark_slot, content.center().y - ink_width * 0.5, ink_width, color, BUTTON_CONTENT_Z_INDEX);
        } else if let Some(run) = fallback {
            let metrics = fitted_font
                .run_metrics(cx.text_engine, &run, fitted_style.as_ref())
                .expect("Button fitted descriptive metrics");
            let baseline = rect.y
                + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset)
                + self.text_offset_y;
            cx.text_engine
                .draw(&run, x + mark_slot, baseline - metrics.ascent, color, BUTTON_CONTENT_Z_INDEX, cx.scene);
            draw_text_debug_overlay(cx.scene, rect, baseline - metrics.ascent, baseline, &metrics, 100);
        }
        cx.scene.end_clip();
    }

    fn contains_local_point(&self, (x, y): (f32, f32)) -> bool {
        x >= 0.0 && x <= self.layout_bounds.width && y >= 0.0 && y <= self.layout_bounds.height
    }

    /// Return the common keyboard lifetime's held fact used for press feedback.
    /// This is not a receipt for a completed semantic activation.
    pub fn keyboard_pulse_active(&self) -> bool {
        self.activation.keyboard_armed()
    }

    fn animate_press(&mut self, to: f32, duration: f32, easing: Easing, admitted: bool) {
        let animation = Animation {
            from: self.pressed_t.get(),
            to,
            duration,
            easing,
        };
        self.pressed_t.set(to);
        self.pending_pressed_animation = Some((animation, admitted));
    }

    fn reconcile_retired_press(&mut self, admitted: bool) {
        let pressed = self.activation.pointer_eligible() || self.activation.keyboard_armed();
        self.state = if pressed {
            ButtonState::Pressed
        } else if self.hovered {
            ButtonState::Hovered
        } else {
            ButtonState::Normal
        };
        self.animate_press(if pressed { 1.0 } else { 0.0 }, 0.08, Easing::EaseIn, admitted);
    }

    pub(crate) fn apply_availability_policy(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.appearance_pending = true;
        if !enabled {
            self.hovered = false;
            self.state = ButtonState::Normal;
            self.pending_hover_animation = None;
            self.pending_pressed_animation = Some((
                Animation {
                    from:     self.pressed_t.get(),
                    to:       0.0,
                    duration: 0.0,
                    easing:   Easing::EaseIn,
                },
                false,
            ));
        }
    }

    /// Set construction-time padding on all four sides in logical units.
    ///
    /// The value is stored without validation here. Without an override, the
    /// Button uses the theme's horizontal and vertical padding tokens.
    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = Some(Padding::all(padding));
        self
    }

    /// Install a context-free callback for ordinary local activation.
    ///
    /// If a boolean binding is also configured, the callback runs before its
    /// emission. Managed action enrollment requires both local effects to be absent.
    ///
    /// In a View, use [`ViewBuilder::button`](crate::core::composition::ViewBuilder::button)
    /// and [`ViewButton::on_click`](crate::core::composition::ViewButton::on_click)
    /// for an `Fn(&mut M)` handler at command delivery during settlement.
    /// This primitive method installs `FnMut()` for local activation. Explicit
    /// Screens ordinarily forward intent through
    /// [`LocalCommands`](crate::model::local_commands::LocalCommands).
    pub fn on_click<F>(mut self, callback: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_click = Some(Box::new(callback));
        self
    }

    /// SPEC-HAL-207: Configure binding for click emission.
    /// On each local activation, writes `true` through [`ChangeWriter::set_bool`].
    ///
    /// The key is interned by the writer; an existing callback is retained and
    /// runs first. This latest-value binding is distinct from managed action enrollment.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) -> &mut Self {
        let binding_key = writer.intern(key);
        self.binding = Some((binding_key, writer));
        self
    }

    /// Configure the same local boolean binding as [`Self::set_binding`] during construction.
    pub fn with_binding(mut self, key: &str, writer: ChangeWriter) -> Self {
        self.set_binding(key, writer);
        self
    }

    /// Select a complete programmatic style through the existing widget update
    /// path. Rejection leaves the previous selection and publication intact.
    /// Admits rounded Solid/Gradient paths and square Image surfaces with renderer evidence.
    ///
    /// Selection validation, unavailable image resources or an unsupported
    /// surface return a typed error before replacing the request. Even equal
    /// requests recheck required image resources. Success records prospective
    /// input for Update; it is not resolution, submission or presentation success.
    /// Acceptance replaces any inline or toolbar-chrome request.
    pub fn set_appearance(&mut self, style: PreparedButtonStyle, selection: Option<ProductSelectionFact>) -> Result<(), ButtonAppearanceError> {
        style.validate_selection(selection).map_err(ButtonAppearanceError::InvalidInput)?;

        for paint in style.paint_values() {
            for surface in [Some(&paint.surface), paint.underlay.as_ref()].into_iter().flatten() {
                let source = match surface {
                    AppearanceSurface::Image(image) => &image.source,
                    AppearanceSurface::NinePatch(material) => material.source(),
                    _ => continue,
                };
                if let crate::core::appearance::AppearanceImageSource::Admitted(binding) = source {
                    binding.availability().map_err(|failure| ButtonAppearanceError::ImageResourceUnavailable {
                        identity: binding.identity(),
                        failure,
                    })?;

                    if paint.radius == 0.0 {
                        continue;
                    }
                }

                return Err(ButtonAppearanceError::PendingCapabilityAdmission { surface: surface.clone() });
            }
        }

        // Equivalent input still requires the resource admission checked above.
        if self
            .requested_appearance
            .as_ref()
            .is_some_and(|request| matches!(request, RequestedButtonAppearance::Prepared(current, current_selection) if current == &style && *current_selection == selection))
            && (self.appearance_pending || self.appearance_instance_is_published())
        {
            return Ok(());
        }

        self.requested_appearance = Some(RequestedButtonAppearance::Prepared(style, selection));
        self.appearance_pending = true;

        Ok(())
    }

    /// Explicit quiet, theme-resolved ordinary chrome (HAL-420 §6).
    /// Existing prepared appearance replacement and default restoration still apply.
    /// This records the inline choice for ordinary Update and takes priority over
    /// SDF material publication while installed.
    /// This replaces any previous appearance request.
    pub fn with_inline_chrome(mut self) -> Self {
        self.requested_appearance = Some(RequestedButtonAppearance::InlineChrome);
        self.appearance_pending = true;
        self
    }

    /// Select quiet ordinary Button chrome without a product-selection fact.
    ///
    /// This records prospective input for ordinary Update, not a toolbar role or
    /// a new activation path. See [`Self::set_toolbar_chrome`] for replacement,
    /// metrics, focus and material ownership.
    pub fn with_toolbar_chrome(mut self, tone: ToolbarButtonTone) -> Self {
        self.set_toolbar_chrome(tone, None);
        self
    }

    /// Replace the requested appearance with quiet Theme chrome and an optional
    /// owner-qualified product-selection projection (HAL405 section 15).
    ///
    /// Returns `true` exactly when the requested tone/selection changed, `false`
    /// for the same request. Publication occurs at ordinary Update; this is not
    /// resolution or presentation success and emits no callback or frame request.
    /// The supplied fact retains its exact owner and does not become a mode model.
    ///
    /// This replaces any previous appearance request. Ordinary Theme Button metrics and
    /// explicit padding remain authoritative. Content, bindings, availability and
    /// focus-cue modality are unchanged; choose [`FocusCueModality::KeyboardOnly`]
    /// explicitly when required. SDF publication is suppressed while this request
    /// is installed, without changing its stored preference. [`Self::use_default_appearance`]
    /// restores ordinary material selection.
    pub fn set_toolbar_chrome(&mut self, tone: ToolbarButtonTone, selection: Option<ProductSelectionFact>) -> bool {
        self.set_appearance_request(RequestedButtonAppearance::ToolbarChrome(tone, selection))
    }

    /// Request explicit action presentation on the ordinary Button.
    ///
    /// For example, [`ButtonTone::Primary`] emphasizes a Save action. It leaves
    /// activation, authorization and focus with their existing owners.
    pub fn with_tone(mut self, tone: ButtonTone) -> Self {
        self.set_tone(tone);
        self
    }

    /// Replace the previous appearance request and publish it during ordinary Update.
    ///
    /// Returns `true` for a changed request. The stored material preference
    /// remains available when [`Self::use_default_appearance`] restores ordinary
    /// appearance. This request schedules no frame and invokes no callback.
    pub fn set_tone(&mut self, tone: ButtonTone) -> bool {
        self.set_appearance_request(RequestedButtonAppearance::Tone(tone))
    }

    fn set_appearance_request(&mut self, request: RequestedButtonAppearance) -> bool {
        if self.requested_appearance.as_ref() == Some(&request) {
            return false;
        }

        self.requested_appearance = Some(request);
        self.appearance_pending = true;
        true
    }

    /// Remove the explicit appearance override for the next ordinary Update.
    ///
    /// Material selection is unchanged; use [`Self::use_theme_material`] to
    /// restore the theme's material policy as well. The last published result
    /// remains observable until Update replaces it.
    pub fn use_default_appearance(&mut self) {
        if self.requested_appearance.is_none() && (self.appearance_pending || self.appearance_instance_is_published()) {
            return;
        }

        self.requested_appearance = None;
        self.appearance_pending = true;
    }

    /// Select an explicit SDF profile for the next Update. Pass `None` to
    /// withdraw the request and opt out of Theme material. Explicit appearance
    /// requests retain priority without replacing this preference.
    ///
    /// Revision exhaustion returns [`ButtonSdfRequestError::RevisionOverflow`]
    /// without replacing the existing request or material selection. Acceptance
    /// is prospective input, not a renderer or native presentation receipt.
    pub fn request_sdf_material(&mut self, profile: Option<ButtonSdfRestingProfile>) -> Result<(), ButtonSdfRequestError> {
        self.sdf_request.request(profile)?;

        if self.material_selection != ButtonMaterialSelection::Explicit {
            self.material_selection = ButtonMaterialSelection::Explicit;
            self.appearance_pending = true;
        }

        Ok(())
    }

    /// Restore selection from the Theme on the next ordinary Update.
    /// This changes material preference, not an installed prepared or inline override.
    pub fn use_theme_material(&mut self) {
        if self.material_selection != ButtonMaterialSelection::Theme {
            self.material_selection = ButtonMaterialSelection::Theme;
            self.appearance_pending = true;
        }
    }

    /// Immutable Update result captured by WidgetTree for the canonical App bridge.
    /// App qualifies the live mount and final target before the renderer admits
    /// and publishes the material.
    pub(crate) fn sdf_request_snapshot(&self) -> Option<ButtonSdfRequestSnapshot> {
        self.sdf_request.snapshot()
    }

    fn appearance_instance_is_published(&self) -> bool {
        self.resolved_appearance
            .as_ref()
            .is_ok_and(|current| current.request().instance == ButtonInstanceAppearance { padding: self.padding })
    }

    /// Last immutable semantic result. Its generic admission status remains
    /// pipeline-neutral; this Button admits its Solid/Gradient/border paint paths.
    ///
    /// Returns [`ButtonAppearanceError::MissingFrameworkPublication`] before the
    /// first required publication. It does not resolve a pending replacement or
    /// establish that any output was compiled, submitted or presented.
    pub fn resolved_appearance(&self) -> Result<&ResolvedButtonAppearance, &ButtonAppearanceError> {
        self.resolved_appearance.as_ref()
    }

    /// Describes the published request, values, coverage and actual finite Button
    /// paint profile without changing input, layout, retained validity or Timeline.
    /// Each Image generation is observed once per description. Storage is
    /// allocated only by this call, never by ordinary frame processing.
    ///
    /// A failed resolution produces no layer descriptions. Image availability
    /// belongs to this inspection call and grants no resource lease or output guarantee.
    pub fn inspect_appearance(&self) -> ButtonAppearanceInspection {
        let resolution = self.resolved_appearance.clone();
        let mut layers = Vec::new();

        if let Ok(appearance) = &resolution {
            layers.reserve(appearance.composition().len());
            for layer in appearance.composition() {
                let profile = match &layer.primitive {
                    AppearancePrimitive::Surface(AppearanceSurface::Solid(_)) => ButtonAppearancePrimitiveProfile::SolidRoundedRect,
                    AppearancePrimitive::Surface(AppearanceSurface::Gradient(_)) => ButtonAppearancePrimitiveProfile::GradientRoundedRect,
                    AppearancePrimitive::Stroke(_) => ButtonAppearancePrimitiveProfile::BorderRoundedRect,
                    AppearancePrimitive::Surface(surface @ (AppearanceSurface::Image(_) | AppearanceSurface::NinePatch(_))) => {
                        let source = match surface {
                            AppearanceSurface::Image(image) => &image.source,
                            AppearanceSurface::NinePatch(material) => material.source(),
                            _ => unreachable!(),
                        };

                        let crate::core::appearance::AppearanceImageSource::Admitted(binding) = source else {
                            unreachable!("Button rejects unadmitted Image before publication");
                        };

                        let identity = binding.identity();
                        let (sampling, availability) = layers
                            .iter()
                            .find_map(|layer: &ButtonAppearanceLayerInspection| match layer.profile {
                                ButtonAppearancePrimitiveProfile::ImageRect {
                                    identity: previous,
                                    sampling,
                                    availability,
                                }
                                | ButtonAppearancePrimitiveProfile::NinePatchImageCells {
                                    identity: previous,
                                    sampling,
                                    availability,
                                } if previous == identity => Some((sampling, availability)),
                                _ => None,
                            })
                            .unwrap_or_else(|| (binding.sampling(), binding.availability()));

                        if matches!(surface, AppearanceSurface::NinePatch(_)) {
                            ButtonAppearancePrimitiveProfile::NinePatchImageCells {
                                identity,
                                sampling,
                                availability,
                            }
                        } else {
                            ButtonAppearancePrimitiveProfile::ImageRect {
                                identity,
                                sampling,
                                availability,
                            }
                        }
                    }
                };

                layers.push(ButtonAppearanceLayerInspection {
                    role: layer.role,
                    z_index: appearance_layer_z_index(layer.role),
                    profile,
                });
            }
        }

        ButtonAppearanceInspection {
            resolution,
            scope: ButtonAppearanceScope::InheritedWidget,
            content_z_index: BUTTON_CONTENT_Z_INDEX,
            layers,
        }
    }

    fn appearance_style(&self, theme: &Theme) -> Result<PreparedButtonStyle, ButtonAppearanceError> {
        self.appearance_style_for_material(theme, self.sdf_request.published.is_some())
    }

    fn appearance_style_for_material(&self, theme: &Theme, material: bool) -> Result<PreparedButtonStyle, ButtonAppearanceError> {
        let instance = ButtonInstanceAppearance { padding: self.padding };
        if let Some(RequestedButtonAppearance::Prepared(style, _)) = &self.requested_appearance {
            return style.clone().with_instance(instance).map_err(ButtonAppearanceError::InvalidInput);
        }
        let contract = match &self.requested_appearance {
            Some(RequestedButtonAppearance::ToolbarChrome(_, selection)) => {
                ButtonAppearanceContract::new(vec![AppearanceSelector::button()], selection.map(|fact| fact.owner))
                    .map_err(ButtonAppearanceError::InvalidInput)?
            }
            _ => ButtonAppearanceContract::standard(),
        };
        let selector = AppearanceSelector::button();
        let configuration = ButtonAppearanceConfiguration::new(
            AppearanceConfigurationId {
                owner:      AppearanceConfigurationOwner::Framework,
                generation: 0,
            },
            contract.clone(),
            vec![ButtonAppearanceDefinition {
                selector: selector.clone(),
                values:   match &self.requested_appearance {
                    Some(RequestedButtonAppearance::InlineChrome) => theme.button_inline_appearance_values(&contract),
                    Some(RequestedButtonAppearance::ToolbarChrome(tone, selection)) => {
                        theme.button_toolbar_appearance_values(&contract, *tone, selection.is_some_and(|fact| fact.selected))
                    }
                    Some(RequestedButtonAppearance::Tone(tone)) => theme.button_tone_appearance_values(&contract, *tone),
                    _ if material => theme.button_material_appearance_values(&contract),
                    _ => theme.button_appearance_values(&contract),
                },
            }],
            Vec::new(),
        )
        .map_err(ButtonAppearanceError::InvalidInput)?;
        configuration
            .prepare_style(selector, AppearanceFallbackPolicy::Reject)
            .map_err(ButtonAppearanceError::UnresolvedStyle)?
            .with_instance(instance)
            .map_err(ButtonAppearanceError::InvalidInput)
    }

    fn appearance_facts(&self) -> ButtonAppearanceFacts {
        ButtonAppearanceFacts {
            enabled: self.enabled,
            hovered: self.hovered,
            pressed: self.activation.pointer_eligible() || self.activation.keyboard_armed(),
        }
    }

    fn sample_presentation(&mut self, cx: &mut UpdateContext) {
        if !self.hovered {
            self.pending_hover_animation = None;
            if let Some(handle) = self.hover_anim.replace(None) {
                cx.cancel_animation(handle);
            }
            self.hover_t.set(0.0);
        }
        for (pending, handle, value) in [
            (&mut self.pending_hover_animation, &self.hover_anim, &self.hover_t),
            (&mut self.pending_pressed_animation, &self.pressed_anim, &self.pressed_t),
        ] {
            if let Some((animation, admitted)) = pending.take() {
                if let Some(previous) = handle.replace(None) {
                    cx.cancel_animation(previous);
                }
                let terminal = animation.to;
                if let Some(started) = admitted.then(|| cx.start_animation(animation)).flatten() {
                    handle.set(Some(started));
                } else {
                    value.set(terminal);
                }
            }
            let Some(active) = handle.get() else { continue };
            match cx.sample_animation::<f32>(active) {
                Some(AnimationSample::Active(sample)) => value.set(sample),
                Some(AnimationSample::Completed(sample)) => {
                    value.set(sample);
                    handle.set(None);
                }
                Some(AnimationSample::Cancelled | AnimationSample::Missing) | None => {
                    handle.set(None);
                }
                Some(AnimationSample::TypeMismatch) => {
                    panic!("Button presentation handle must contain f32");
                }
            }
        }
    }
}

impl WidgetDowncast for Button {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Button {
    fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
        !previous.same_control_metrics(next)
    }

    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        let previous_sdf = self.sdf_request.snapshot();
        if self.material_selection == ButtonMaterialSelection::Theme {
            let profile = match cx.theme().map(|theme| (theme.button_material_policy, theme.is_dark())) {
                Some((ButtonMaterialPolicy::Standard, _)) => None,
                Some((ButtonMaterialPolicy::SdfV3, true)) => Some(ButtonSdfRestingProfile::DarkV3),
                Some((ButtonMaterialPolicy::SdfV3, false)) => Some(ButtonSdfRestingProfile::LightV3),
                // Without Theme input, keep the last published profile. Any
                // pending explicit input belongs to the previous selection.
                None => self.sdf_request.published,
            };
            if let Err(error) = self.sdf_request.request(profile) {
                tracing::error!(?error, "Button SDF theme request rejected; prior request retained");
            }
        }
        let facts = self.appearance_facts();
        if let Err(error) = self.sdf_request.publish(self.requested_appearance.is_some(), facts) {
            tracing::error!(?error, "Button SDF prospective request rejected; prior request retained");
        }
        let next_sdf = self.sdf_request.snapshot();
        if previous_sdf != next_sdf && [previous_sdf, next_sdf].into_iter().flatten().any(|input| input.profile.follows_press()) {
            cx.invalidate_paint();
        }
        self.sample_presentation(cx);
        let Some(theme) = cx.theme() else { return };
        let next_tone = self.requested_tone();
        let caption_changed = (self.child.is_some() || self.typography.is_none()) && Self::caption_role(self.published_tone) != Self::caption_role(next_tone);
        let style = self.appearance_style(theme);
        let ordinary_style = next_sdf.map(|_| self.appearance_style_for_material(theme, false));
        if let Ok(style) = &style {
            let metrics = style.metrics();
            if self.appearance_metrics != Some(metrics) {
                self.appearance_metrics = Some(metrics);
                cx.invalidate_layout();
            }
        }
        let resolve = |style: Result<PreparedButtonStyle, ButtonAppearanceError>| {
            style.and_then(|style| {
                let framework = cx.appearance_facts().ok_or(ButtonAppearanceError::MissingFrameworkPublication)?;
                let selection = self.requested_appearance.as_ref().and_then(|request| match request {
                    RequestedButtonAppearance::Prepared(_, selection) | RequestedButtonAppearance::ToolbarChrome(_, selection) => *selection,
                    RequestedButtonAppearance::InlineChrome | RequestedButtonAppearance::Tone(_) => None,
                });
                let input = AppearanceResolutionInput::new(framework, self.appearance_facts(), selection).with_focus_cue_modality(self.focus_cue_modality);
                match style.resolve(input) {
                    AppearanceValueResolution::Resolved(value) => Ok(value),
                    AppearanceValueResolution::Unresolved(failure) => Err(ButtonAppearanceError::UnresolvedRequest(failure)),
                }
            })
        };
        let next = resolve(style);
        let next_ordinary = ordinary_style.map(resolve);
        if caption_changed {
            cx.invalidate_layout();
        }
        self.published_tone = next_tone;
        let projection_changed = |before: &Result<ResolvedButtonAppearance, ButtonAppearanceError>,
                                  after: &Result<ResolvedButtonAppearance, ButtonAppearanceError>| {
            match (before, after) {
                (Ok(before), Ok(after)) => {
                    before.radius() != after.radius() || before.content_color() != after.content_color() || before.composition() != after.composition()
                }
                (Err(before), Err(after)) => before != after,
                _ => true,
            }
        };
        let next_default_relief = self.requested_appearance.is_none() && self.sdf_request_snapshot().is_none();
        let ordinary_before = self.pending_ordinary_appearance.as_deref().unwrap_or(&self.resolved_appearance);
        let ordinary_after = next_ordinary.as_ref().unwrap_or(&next);
        let paint_changed = (self.default_relief_published || self.pending_ordinary_appearance.is_some()) != (next_default_relief || next_ordinary.is_some())
            || projection_changed(ordinary_before, ordinary_after)
            || (self.pending_ordinary_appearance.is_some() && next_ordinary.is_some() && projection_changed(&self.resolved_appearance, &next));
        self.resolved_appearance = next;
        match (&mut self.pending_ordinary_appearance, next_ordinary) {
            (Some(slot), Some(next)) => **slot = next,
            (slot, Some(next)) => *slot = Some(Box::new(next)),
            (slot, None) => *slot = None,
        }
        self.default_relief_published = next_default_relief;
        self.appearance_pending = false;
        if paint_changed {
            cx.invalidate_paint();
        }
    }

    fn needs_update(&self) -> bool {
        self.appearance_pending
            || self.sdf_request.pending
            || self.pending_hover_animation.is_some()
            || self.pending_pressed_animation.is_some()
            || self.hover_anim.get().is_some()
            || self.pressed_anim.get().is_some()
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        // The frame's update publishes padding before measurement. A standalone
        // first layout may prepare these same pure inputs without interaction facts.
        let padding = self
            .appearance_metrics
            .unwrap_or_else(|| self.appearance_style(cx.theme).expect("Button layout requires complete style inputs").metrics())
            .padding;

        let standard_child_caption = self.child.and_then(|id| cx.tree.node(id)).is_some_and(|node| {
            node.widget
                .as_any()
                .downcast_ref::<crate::widgets::label::Label>()
                .is_some_and(|label| label.size.is_none())
                && node.widget.text_presentation().is_some_and(|caption| caption.typography.is_none())
        });
        let stock_fit = cx
            .theme
            .button_control_fit()
            .filter(|_| self.uses_stock_padding(cx.theme, padding) && self.typography.is_none() && (self.child.is_none() || standard_child_caption));
        self.stock_icon_inset = None;
        let mut layout_padding = padding;
        if stock_fit.is_some() {
            layout_padding.top = 0.0;
            layout_padding.bottom = 0.0;
        }

        // SPEC-HAL-010: Use canonical box model
        let child_constraints = shrink_constraints(constraints, Margins::zero(), Borders::none(), layout_padding);
        let mut child_layout = None;
        let tone = if self.appearance_metrics.is_some() { self.published_tone } else { self.requested_tone() };
        let caption_role = Self::caption_role(tone);
        let caption_font = cx.theme.ui_text(cx.theme.typography.font_size, caption_role);
        let child_size = if let Some(child_id) = self.child {
            let font_changed = cx
                .tree
                .node_mut(child_id)
                .and_then(|node| node.widget.as_any_mut().downcast_mut::<crate::widgets::label::Label>())
                .is_some_and(|label| label.set_caption_font(caption_role));
            if font_changed {
                cx.tree.mark_layout_dirty(child_id);
            }
            // SPEC-HAL-026 §8: descend via cx.layout_child. Engine handles
            // dirty-bit clear, pre_layout, deferred_wiring, current_node,
            // cached_size, last_constraints, layout_epoch. Missing-child
            // structural corruption surfaces as the engine's INV-ZERO-2 panic.
            let size = cx.layout_child(child_id, child_constraints);

            // Disable child Label painting — Button handles text rendering
            // with explicit caption placement. Mutates the restored widget through the tree.
            if let Some(node) = cx.tree.node_mut(child_id) {
                node.widget.set_paint_disabled(true);
            }

            child_layout = Some((child_id, size));
            if standard_child_caption {
                let metrics = caption_font.metrics(cx.text_engine);
                Size::new(
                    size.width,
                    size.height
                        .max(compute_control_line_height(cx.theme.typography.line_height, &metrics, cx.theme.typography.baseline_offset)),
                )
            } else {
                size
            }
        } else {
            // SPEC-HAL-319: Standalone button (no child) — size from stored text.
            let metrics = caption_font.metrics(cx.text_engine);
            let line_height = compute_control_line_height(cx.theme.typography.line_height, &metrics, cx.theme.typography.baseline_offset);
            if let Some(text) = self.action_content().2.or(self.text.as_deref()) {
                let run = caption_font
                    .shape_styled(cx.text_engine, text, self.typography.as_ref())
                    .expect("UI-TYPOGRAPHY-INPUT: Button measurement failed");
                if self.typography.is_some() {
                    Size::new(run.width, run.height)
                } else {
                    let height = if stock_fit.is_some() { line_height.max(run.height) } else { line_height };
                    Size::new(run.width.max(40.0), height)
                }
            } else {
                Size::new(40.0, line_height)
            }
        };

        // SPEC-HAL-010: Final size from box model
        let (mark, icon, caption) = self.action_content();
        let icon = if self.presentation == ButtonPresentation::Text { None } else { icon };
        let glyph_width = IconSize::S.logical_px() + cx.theme.spacing.s;
        if self.child.is_none() && self.presentation == ButtonPresentation::Icon {
            let ph = padding.left + padding.right;
            let pv = padding.top + padding.bottom;
            let glyph = IconSize::S.logical_px();
            let content_height = child_size.height.max(glyph);
            let height = stock_fit.map_or(content_height + pv, |fit| fit.natural_height(content_height));
            let square = self.uses_square_icon(cx.theme, padding);
            let width = if square { height } else { (child_size.height + pv).max(glyph + ph) };
            let natural = Size::new(width + if mark == ActionMark::None { 0.0 } else { glyph_width }, height);
            self.layout_bounds = constraints.constrain(natural);
            self.stock_icon_inset = stock_fit.map(|fit| fit.inset(self.layout_bounds.height, content_height));
            return LayoutResult::fit(self.layout_bounds);
        }
        let slots = u8::from(mark != ActionMark::None) + u8::from(icon.is_some());
        let caption_width = if self.child.is_some() {
            caption.map_or(child_size.width, |caption| {
                caption_font
                    .shape_styled(cx.text_engine, caption, self.typography.as_ref())
                    .expect("Button action caption")
                    .width
            })
        } else {
            child_size.width
        };
        let content_height = if stock_fit.is_some() && slots > 0 {
            child_size.height.max(IconSize::S.logical_px())
        } else {
            child_size.height
        };
        let content = Size::new(caption_width + f32::from(slots) * glyph_width, content_height);
        let box_model = compute_box_model(content, Margins::zero(), Borders::none(), layout_padding);
        let height = stock_fit.map_or(box_model.size.height, |fit| fit.natural_height(content_height));
        self.layout_bounds = constraints.constrain(Size::new(box_model.size.width, height));
        if let Some((child, size)) = child_layout {
            let top = stock_fit.map_or(box_model.content_offset.1, |fit| fit.inset(self.layout_bounds.height, size.height));
            cx.set_child_rect(child, RectF::new(box_model.content_offset.0, top, size.width, size.height));
        }
        // SPEC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        LayoutResult::fit(self.layout_bounds)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let request = self.sdf_request_snapshot();
        let champagne = request.is_some_and(|r| r.profile == ButtonSdfRestingProfile::ChampagneV4);
        let sdf = request.and_then(|request| cx.button_sdf_material(request.revision)).cloned();
        let palette_pending = self.material_selection == ButtonMaterialSelection::Theme && sdf.as_ref().is_some_and(|input| input.palette_pending);
        let paint_ordinary = !champagne && (sdf.is_none() || palette_pending);
        let projection = if paint_ordinary {
            self.pending_ordinary_appearance.as_deref().unwrap_or(&self.resolved_appearance)
        } else {
            &self.resolved_appearance
        };
        let Ok(appearance) = projection else {
            tracing::error!(error = ?projection.as_ref().err(), "Button appearance is unresolved");
            return;
        };
        assert_eq!(cx.appearance_facts(), Some(appearance.request().input.framework()), "Button paint must consume its update's framework publication");
        let ordinary = paint_ordinary && (self.default_relief_published || self.pending_ordinary_appearance.is_some());
        let desktop = (ordinary && cx.theme.desktop_button()) || self.published_tone.is_some();
        let scale = cx.scale_factor;
        let snap = |value| crate::core::math::snap_to_physical(value, scale);
        let paint_rect = if desktop {
            let (left, top) = (snap(rect.x), snap(rect.y));
            RectF::new(left, top, snap(rect.right()) - left, snap(rect.bottom()) - top)
        } else {
            rect
        };
        let default_relief = ordinary && !desktop;
        let radius = if ordinary || desktop {
            appearance.radius().min(paint_rect.width.max(0.0) * 0.5).min(paint_rect.height.max(0.0) * 0.5)
        } else {
            appearance.radius()
        };
        // SPEC-HAL-012 INV-012-GRAPHITE-PIXELS. Only the stock material has a
        // physical seam and bevel. Keep supplied logical widths authoritative.
        let graphite = default_relief && cx.theme.borders.b1 == crate::core::theme::BorderSpec::default().b1;
        let pixel = cx.one_px().min(rect.width.min(rect.height).max(0.0) * 0.25);
        let bevel = if default_relief {
            appearance
                .composition()
                .iter()
                .find_map(|layer| match (&layer.role, &layer.primitive) {
                    (AppearanceRole::Border, AppearancePrimitive::Stroke(stroke)) => Some(if graphite { 2.0 * pixel } else { stroke.width * 3.0 }),
                    _ => None,
                })
                .unwrap_or(0.0)
                .min(rect.width.max(0.0) * 0.25)
                .min(rect.height.max(0.0) * 0.25)
        } else {
            0.0
        };
        let key = SceneNodeKey::from(self.id.0);
        let outline_radius = if champagne {
            CHAMPAGNE_V4_RADIUS
        } else if !paint_ordinary && sdf.is_some() && request.is_some_and(|r| r.profile.is_v3()) {
            3.0
        } else {
            radius
        };
        let material_image = sdf
            .as_ref()
            .filter(|input| input.key.metrics().final_logical_rect == rect)
            .and_then(|input| input.image.as_ref());
        let content_color = if champagne && material_image.is_some() {
            Color::from_hex(0x0A1117)
        } else {
            appearance.content_color()
        };
        cx.with_scene_key(key, |cx| {
            // All five roles occupy distinct ordinary-paint Z values. Text stays
            // at its existing layer; decoration cannot enter overlay scope.
            for layer in appearance.composition() {
                let z = appearance_layer_z_index(layer.role);
                if layer.role == AppearanceRole::Surface && !paint_ordinary {
                    if let Some(image) = material_image {
                        cx.scene
                            .push_admitted_image(image.coverage, &image.binding, image.uv, Color::from_hex(0xFFFFFF), z, Some(key));
                    }
                    continue;
                }
                if champagne && layer.role == AppearanceRole::Border {
                    // ChampagneV4's inset edge is part of the SDF face.
                    continue;
                }
                // Only the framework default exposes its underlay as a bevel.
                // Prepared product surfaces and material images retain their full face.
                let (surface_rect, surface_radius) = if layer.role == AppearanceRole::Surface && default_relief {
                    (RectF::new(rect.x + bevel, rect.y + bevel, rect.width - bevel * 2.0, rect.height - bevel * 2.0), (radius - bevel).max(0.0))
                } else {
                    (paint_rect, radius)
                };
                match &layer.primitive {
                    AppearancePrimitive::Surface(AppearanceSurface::Solid(color)) => {
                        cx.scene.push_rounded_rect(
                            surface_rect,
                            *color,
                            RoundedCorners::uniform(surface_radius),
                            z,
                            (layer.role == AppearanceRole::Surface).then_some(key),
                        );
                    }
                    AppearancePrimitive::Surface(AppearanceSurface::Gradient(gradient)) => {
                        cx.scene.push_gradient_rect(
                            surface_rect,
                            surface_radius,
                            gradient.definition(),
                            z,
                            (layer.role == AppearanceRole::Surface).then_some(key),
                        );
                    }
                    AppearancePrimitive::Surface(AppearanceSurface::NinePatch(material)) => {
                        let crate::core::appearance::AppearanceImageSource::Admitted(binding) = material.source() else {
                            unreachable!("Button rejects unadmitted NinePatch before publication");
                        };
                        cx.scene.push_admitted_surface_fill(
                            rect,
                            &SurfaceFill::NinePatch(material.with_source(binding.clone())),
                            z,
                            (layer.role == AppearanceRole::Surface).then_some(key),
                        );
                    }
                    AppearancePrimitive::Stroke(stroke) => {
                        let radius = if matches!(layer.role, AppearanceRole::Border | AppearanceRole::FocusCue) {
                            outline_radius
                        } else {
                            appearance.radius()
                        };
                        let width = match layer.role {
                            AppearanceRole::Border if desktop => snap(stroke.width).max(cx.one_px()),
                            AppearanceRole::Border if graphite => pixel,
                            AppearanceRole::FocusCue if graphite && cx.theme.ordinary_control_focus() => pixel,
                            _ => stroke.width,
                        };
                        if desktop && layer.role == AppearanceRole::FocusCue && cx.theme.ordinary_control_focus() {
                            // SPEC-HAL-012 INV-012-DESKTOP-STATE. Keep the offset
                            // inside this control's allocation and away from adjacent edges.
                            let inset = 1.0_f32.min(paint_rect.width.min(paint_rect.height) * 0.125);
                            let cue = paint_rect.expand(-inset);
                            let width = width.min(cue.width.min(cue.height).max(0.0) * 0.5);
                            cx.scene
                                .push_border_rounded_rect(cue, stroke.color, width, RoundedCorners::uniform((radius - inset).max(0.0)), z, None);
                        } else {
                            cx.scene
                                .push_border_rounded_rect(paint_rect, stroke.color, width, RoundedCorners::uniform(radius), z, None);
                        }
                    }
                    AppearancePrimitive::Surface(AppearanceSurface::Image(image)) => {
                        let crate::core::appearance::AppearanceImageSource::Admitted(binding) = &image.source else {
                            unreachable!("Button rejects unadmitted Image before publication");
                        };
                        cx.scene
                            .push_admitted_image(rect, binding, image.uv_rect, image.tint, z, (layer.role == AppearanceRole::Surface).then_some(key));
                    }
                }
            }

            let button = appearance.request().input.button();
            if desktop && button.enabled {
                let inset = radius.max(1.0);
                let edge = snap(1.0).max(cx.one_px());
                let depth = snap(if button.pressed { 2.0 } else { 1.0 }).max(cx.one_px());
                if paint_rect.width > 2.0 * inset && paint_rect.height > depth + 2.0 * edge {
                    let color = if button.pressed { Color::BLACK.with_alpha(0.5) } else { Color::WHITE.with_alpha(0.06) };
                    cx.scene.push_rect(
                        RectF::new(paint_rect.x + inset, paint_rect.y + edge, paint_rect.width - 2.0 * inset, depth),
                        color,
                        LAYER_CONTENT + 1,
                        None,
                    );
                }
            }

            // Existing content paths retain their text and typography owners.
            let (mark, icon, caption) = self.action_content();
            let icon = if self.presentation == ButtonPresentation::Text { None } else { icon };
            let label_text = if let Some(text) = caption.or(self.text.as_deref()) {
                let font = cx.theme.ui_text(cx.theme.typography.font_size, Self::caption_role(self.published_tone));
                Some((text.to_owned(), font, self.typography.clone()))
            } else if let Some(child_id) = self.child {
                cx.tree.node(child_id).and_then(|node| {
                    node.widget.text_presentation().map(|presentation| {
                        let font = node
                            .widget
                            .as_any()
                            .downcast_ref::<crate::widgets::label::Label>()
                            .map_or(crate::core::text_engine::UiText::new(presentation.font_size, None), |label| {
                                label.caption_font(cx.theme, presentation.font_size)
                            });
                        (presentation.text.to_owned(), font, presentation.typography.cloned())
                    })
                })
            } else {
                None
            };

            if let Some((text, font, typography)) = label_text {
                if self.child.is_none() && self.presentation == ButtonPresentation::Icon {
                    self.paint_icon_content(cx, rect, &text, font, typography.as_ref(), appearance, content_color);
                    return;
                }
                let run = font
                    .shape_styled(cx.text_engine, &text, typography.as_ref())
                    .expect("UI-TYPOGRAPHY-INPUT: Button paint input failed");
                let glyph_size = IconSize::S.logical_px();
                let glyph_width = glyph_size + cx.theme.spacing.s;
                let slots = u8::from(mark != ActionMark::None) + u8::from(icon.is_some());
                let content_width = run.width + f32::from(slots) * glyph_width;
                let mut label_x = rect.x
                    + match self.caption_alignment {
                        TextAlign::Center => (rect.width - content_width) * 0.5,
                        TextAlign::Left => appearance.metrics().padding.left,
                        TextAlign::Right => rect.width - appearance.metrics().padding.right - content_width,
                    };
                let metrics = font
                    .run_metrics(cx.text_engine, &run, typography.as_ref())
                    .expect("UI-TYPOGRAPHY-INPUT: Button metrics failed");
                let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset);
                let label_y = baseline_y - metrics.ascent + self.text_offset_y;
                let mark_icon = match mark {
                    ActionMark::On => Some(IconId::CHECK),
                    ActionMark::Mixed => Some(IconId::MINUS),
                    ActionMark::Off | ActionMark::None => None,
                };
                for (reserved, glyph) in [(mark != ActionMark::None, mark_icon), (icon.is_some(), icon)] {
                    if let Some(glyph) = glyph.and_then(|id| cx.icon_registry.get_for_size(id, glyph_size)) {
                        cx.scene
                            .push_icon(glyph, label_x, rect.center().y - glyph_size * 0.5, glyph_size, content_color, BUTTON_CONTENT_Z_INDEX);
                    }
                    if reserved {
                        label_x += glyph_width;
                    }
                }
                cx.text_engine.draw(&run, label_x, label_y, content_color, BUTTON_CONTENT_Z_INDEX, cx.scene);
                draw_text_debug_overlay(cx.scene, rect, label_y, baseline_y + self.text_offset_y, &metrics, 100);
            }
        });
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // SPEC-HAL-011 Section 3.6: Full state machine with pointer capture
        // Cancellation semantics: click fires only if pointer is inside on Up

        // Only handle events in Target phase
        if phase != EventPhase::Target {
            return false;
        }

        if let Event::Key(key) = event
            && !key.is_down
        {
            let Some(activated) = self.activation.release_keyboard_with_context(cx, key, phase, self.enabled) else {
                return false;
            };
            self.animate_press(0.0, 0.08, Easing::EaseIn, cx.has_animation());
            if activated {
                self.activate_local();
            }
            return true;
        }

        if !self.enabled {
            return false;
        }

        if let Event::Key(key) = event
            && key.is_down
            && let Some(neighbors) = &self.dialog_neighbors
        {
            let neighbor = match key.key_code {
                KeyCode::Left | KeyCode::Up => Some(&neighbors[0]),
                KeyCode::Right | KeyCode::Down => Some(&neighbors[1]),
                _ => None,
            };
            if let Some(neighbor) = neighbor {
                cx.redirect_focus_to(neighbor);
                return true;
            }
        }

        if self.pointer_cursor
            && let Event::Pointer(pointer) = event
            && pointer.pointer_type == PointerType::Mouse
            && matches!(
                pointer.kind,
                PointerEventKind::Move | PointerEventKind::Down | PointerEventKind::Up | PointerEventKind::DoubleClick | PointerEventKind::TripleClick
            )
            && self.contains_local_point(pointer.local_pos)
        {
            cx.request_cursor(CursorIcon::Pointer);
        }

        let Event::Pointer(pointer) = event else {
            return false;
        };
        // Button's original Down admission is the routed target. Movement
        // and release use its existing inclusive allocation.
        let inside = matches!(pointer.kind, PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick)
            || self.contains_local_point(pointer.local_pos);
        match self.activation.pointer_event(cx, pointer, phase, self.enabled, inside) {
            DiscretePointerTransition::Armed => {
                self.state = ButtonState::Pressed;
                self.animate_press(1.0, 0.035, Easing::EaseOut, cx.has_animation());
                true
            }
            DiscretePointerTransition::OwnedMotion => {
                self.state = ButtonState::Pressed;
                true
            }
            DiscretePointerTransition::Disarmed => {
                self.state = ButtonState::Normal;
                self.animate_press(0.0, 0.06, Easing::EaseIn, cx.has_animation());
                true
            }
            DiscretePointerTransition::Released { activated } => {
                if activated {
                    self.activate_local();
                }
                self.state = ButtonState::Normal;
                self.animate_press(0.0, 0.08, Easing::EaseIn, cx.has_animation());
                true
            }
            DiscretePointerTransition::DisarmedMotion | DiscretePointerTransition::Unrelated => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn accepts_touch_pointer_input(&self) -> bool {
        true
    }

    fn has_unfinished_touch_press(&self, pointer: crate::core::event::PointerId) -> bool {
        self.enabled && self.activation.owns_pointer(pointer)
    }

    fn discrete_activation_state(&self) -> Option<&DiscreteActivationState> {
        Some(&self.activation)
    }

    fn discrete_activation_state_mut(&mut self) -> Option<&mut DiscreteActivationState> {
        Some(&mut self.activation)
    }

    fn on_discrete_activation_retired(&mut self, _: DiscreteActivationRetirement) {
        self.reconcile_retired_press(false);
    }

    fn supports_managed_action_presentation(&self) -> bool {
        self.on_click.is_none() && self.binding.is_none() && !self.activation.is_owner_bound()
    }

    fn on_action_projection_changed(&mut self, previous: Option<&ActionProjection>, effects: &mut WidgetInvalidation) {
        if self.action_content_changed(previous) {
            effects.invalidate_layout();
        }
    }

    // ========================================================================
    // SPEC-HAL-038: Focus System
    // ========================================================================

    fn focusable(&self) -> bool {
        self.enabled
    }

    fn paints_own_focus_indicator(&self) -> bool {
        // SPEC-HAL-012/328: the complete appearance already includes the cue.
        true
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        tracing::debug!("Button {:?}: lost focus", self.id.0);

        // SPEC-HAL-112 INV-H2: Focus loss cancels either activation lifetime.
        let pressed = self.activation.pointer_eligible() || self.activation.keyboard_armed();
        self.activation.retire();
        if pressed {
            self.reconcile_retired_press(cx.has_animation());
        }
    }

    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, pointer_id: crate::core::event::PointerId, _reason: crate::core::event::CancellationReason) {
        let Some(eligible) = self.activation.cancel_pointer(pointer_id) else {
            return;
        };
        // INV-H2: Cancel only the pointer lifetime; a held keyboard press is
        // independent and must still activate on its own valid release.
        if eligible {
            self.reconcile_retired_press(cx.has_animation());
        }
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 6: Keyboard Activation
    // ========================================================================

    fn accepts_keyboard_activation(&self) -> bool {
        self.enabled
    }

    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        if !self.activation.arm_keyboard(cx, self.enabled) {
            return;
        }
        // SPEC-HAL-021-A: Mirror mouse PointerDown press-in animation
        // (35ms EaseOut, pressed_t 0→1). After completion pressed_t stays
        // at 1.0 (held); update sampling cannot clear the common keyboard pulse.
        self.animate_press(1.0, 0.035, Easing::EaseOut, cx.has_animation());
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 7: Hover Lifecycle
    // SPEC-HAL-021: Hover animation integration
    // ========================================================================

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        if !self.enabled {
            return;
        }
        self.hovered = true;
        // Only enter hover if not currently pressed (pressed state takes priority)
        if self.state != ButtonState::Pressed {
            tracing::debug!("Button {:?}: hover enter", self.id.0);
            self.state = ButtonState::Hovered;

            // SPEC-HAL-021: Queue the existing hover transition for update.
            let anim = Animation {
                from:     self.hover_t.get(),
                to:       1.0,
                duration: 0.12,
                easing:   Easing::EaseOut,
            };
            // PRE-STAGE-8 FIX: When animation unavailable, set value directly.
            // Without this, hover_t could stay at 0 forever if capability is None.
            self.hover_t.set(anim.to);
            self.pending_hover_animation = Some((anim, cx.has_animation()));
        }
    }

    fn on_hover_leave(&mut self, _cx: &mut EventContext) {
        self.hovered = false;
        if self.state != ButtonState::Pressed {
            self.state = ButtonState::Normal;
            self.hover_t.set(0.0);
            self.pending_hover_animation = None;
        }
    }

    // ========================================================================
    // SPEC-HAL-021 Stage 7: Mount-Time Animation Reset
    // ANIM-INV-10: All animation-backed visual state MUST be initialized
    // to neutral values at widget mount time.
    // ========================================================================

    fn on_mount(&mut self) {
        self.activation = DiscreteActivationState::new();
        // Reset all animation caches to neutral (zero) values.
        // This ensures no visual contamination from prior state or
        // uninitialized memory on first paint.
        self.hover_t.set(0.0);
        self.hover_anim.set(None);
        self.pressed_t.set(0.0);
        self.pressed_anim.set(None);
        self.pending_hover_animation = None;
        self.pending_pressed_animation = None;
        self.hovered = false;
    }

    fn debug_type_name(&self) -> &'static str {
        "Button"
    }
}

#[cfg(test)]
mod pointer_cursor_tests;

#[cfg(test)]
mod sdf_request_tests {
    use super::*;
    use crate::core::appearance::ProductAppearanceOwner;

    #[test]
    fn button_material_policy_defaults_to_standard_and_survives_theme_changes() {
        use crate::core::{
            app::{AppContext, ModalStack, ScreenContext, ScreenStack},
            theme::DensityMode,
        };

        for density in [
            DensityMode::Compact,
            DensityMode::Regular,
            DensityMode::Intermediate30,
            DensityMode::Comfortable,
        ] {
            for mut theme in [Theme::light_with_density(density), Theme::dark_with_density(density)] {
                assert_eq!(theme.button_material_policy, ButtonMaterialPolicy::Standard);
                let dark = theme.is_dark();
                for policy in [ButtonMaterialPolicy::Standard, ButtonMaterialPolicy::SdfV3] {
                    let mut screen_theme = theme.clone();
                    screen_theme.button_material_policy = policy;
                    let mut app = AppContext::new(screen_theme);
                    let mut screens = ScreenStack::new();
                    let mut modals = ModalStack::new();
                    let mut screen = ScreenContext::new(&mut app, &mut screens, &mut modals, None);

                    assert_eq!(screen.app.theme.is_dark(), dark);
                    assert_eq!(screen.app.theme.density, density);
                    assert_eq!(screen.app.theme.button_material_policy, policy);
                    assert!(!screen.app.take_theme_changed());

                    for expected_dark in [!dark, dark] {
                        screen.toggle_theme();
                        assert_eq!(screen.app.theme.is_dark(), expected_dark);
                        assert_eq!(screen.app.theme.density, density);
                        assert_eq!(screen.app.theme.button_material_policy, policy);
                        assert!(screen.app.take_theme_changed());
                        assert!(!screen.app.take_theme_changed());
                    }
                }

                theme.button_material_policy = ButtonMaterialPolicy::SdfV3;
                theme.toggle();
                assert_eq!(theme.is_dark(), !dark);
                assert_eq!(theme.density, density);
                assert_eq!(theme.button_material_policy, ButtonMaterialPolicy::SdfV3);
                theme.set_density(DensityMode::Regular);
                assert_eq!(theme.button_material_policy, ButtonMaterialPolicy::SdfV3);
            }
        }
        assert_eq!(Theme::default().button_material_policy, ButtonMaterialPolicy::Standard);
        assert_eq!(ButtonMaterialPolicy::default(), ButtonMaterialPolicy::Standard);
    }

    #[test]
    fn button_material_policy_resolves_in_update_and_respects_overrides() {
        use ButtonSdfRestingProfile::{Dark, DarkV3, LightV3};

        let mut theme = Theme::light();
        let mut button = Button::with_text("Apply");
        let mut sibling = Button::new(NodeId(0));
        let mut cx = UpdateContext::with_theme(None, &theme);
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), None);

        theme.button_material_policy = ButtonMaterialPolicy::SdfV3;
        let mut cx = UpdateContext::with_theme(None, &theme);
        for control in [&mut button, &mut sibling] {
            control.update(0.0, &mut cx);
            assert_eq!(control.sdf_request_snapshot().unwrap().profile, LightV3);
        }
        let initial = button.sdf_request_snapshot().unwrap();
        assert!(!button.needs_update());
        button.request_sdf_material(Some(LightV3)).unwrap();
        assert!(button.needs_update());
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), Some(initial));
        assert!(!button.needs_update());

        theme.toggle();
        let mut cx = UpdateContext::with_theme(None, &theme);
        button.update(0.0, &mut cx);
        sibling.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), Some(initial));
        assert_eq!(sibling.sdf_request_snapshot().unwrap().profile, DarkV3);

        button.request_sdf_material(None).unwrap();
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), None);
        button.use_default_appearance();
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), None);
        button.use_theme_material();
        assert!(button.needs_update());
        button.update(0.0, &mut cx);
        let inherited = button.sdf_request_snapshot().unwrap();
        assert_eq!(inherited.profile, DarkV3);

        button.request_sdf_material(Some(DarkV3)).unwrap();
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), Some(inherited));
        button.use_theme_material();
        assert!(button.needs_update());
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), Some(inherited));
        assert!(!button.needs_update());

        // Restoring inheritance before Update cancels an unpublished explicit
        // selection. Without a Theme, the effective profile stays published.
        button.request_sdf_material(Some(Dark)).unwrap();
        button.use_theme_material();
        sibling = Button::with_text("Rollback");
        let mut missing = UpdateContext::new(None);
        button.update(0.0, &mut missing);
        sibling.update(0.0, &mut missing);
        assert_eq!(button.sdf_request_snapshot(), Some(inherited));
        assert_eq!(sibling.sdf_request_snapshot(), None);
        theme.button_material_policy = ButtonMaterialPolicy::Standard;
        let mut cx = UpdateContext::with_theme(None, &theme);
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), None);
    }

    #[test]
    fn button_material_policy_keeps_prepared_style_priority_and_disabled_suppression() {
        let mut theme = Theme::light();
        theme.button_material_policy = ButtonMaterialPolicy::SdfV3;
        let mut button = Button::with_text("Stage");
        let mut cx = UpdateContext::with_theme(None, &theme);
        let style = button.appearance_style(&theme).unwrap();
        button.set_appearance(style.clone(), None).unwrap();
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), None);
        assert_eq!(button.appearance_style(&theme).unwrap(), style);

        button.use_default_appearance();
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot().unwrap().profile, ButtonSdfRestingProfile::LightV3);
        button.apply_availability_policy(false);
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), None);
    }

    #[test]
    fn button_sdf_request_publishes_only_in_update_and_preserves_prepared_priority() {
        let theme = Theme::light();
        let mut button = Button::with_text("Stage");
        let mut cx = UpdateContext::with_theme(None, &theme);
        button.update(0.0, &mut cx);
        cx.take_widget_invalidations();
        let original_projection = button.resolved_appearance.clone();
        let original_bounds = button.layout_bounds;
        let default_style = button.appearance_style(&theme).unwrap();
        assert_eq!(button.sdf_request_snapshot(), None);
        assert_eq!(button.sdf_request.revision, None);
        assert!(button.pending_ordinary_appearance.is_none());
        assert!(!button.needs_update());

        button.request_sdf_material(Some(ButtonSdfRestingProfile::Light)).unwrap();
        assert!(button.needs_update());
        assert_eq!(button.sdf_request_snapshot(), None);
        assert_eq!(button.sdf_request.revision, None);
        button.update(0.0, &mut cx);
        let first = button.sdf_request_snapshot().unwrap();
        let material_style = button.appearance_style(&theme).unwrap();
        assert_eq!(first.profile, ButtonSdfRestingProfile::Light);
        assert_eq!(first.revision, crate::renderer::sdf_material_status::SdfMaterialRevision::initial());
        assert_eq!(cx.take_widget_invalidations(), (false, false, false));
        assert!(!button.needs_update());
        assert!(button.pending_ordinary_appearance.is_some());
        assert_eq!(button.resolved_appearance, original_projection);

        button.request_sdf_material(Some(ButtonSdfRestingProfile::Light)).unwrap();
        assert!(!button.needs_update());
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), Some(first));
        assert_eq!(cx.take_widget_invalidations(), (false, false, false));
        button.request_sdf_material(Some(ButtonSdfRestingProfile::Dark)).unwrap();
        button.request_sdf_material(Some(ButtonSdfRestingProfile::Light)).unwrap();
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), Some(first));
        assert_eq!(cx.take_widget_invalidations(), (false, false, false));
        button.request_sdf_material(Some(ButtonSdfRestingProfile::Dark)).unwrap();
        assert_eq!(button.sdf_request_snapshot(), Some(first));
        button.update(0.0, &mut cx);
        let dark = button.sdf_request_snapshot().unwrap();
        assert_eq!(dark.profile, ButtonSdfRestingProfile::Dark);
        assert_eq!(dark.revision, first.revision.checked_increment().unwrap());
        assert_eq!(cx.take_widget_invalidations(), (false, false, false));

        let product = ProductAppearanceOwner(7);
        let selector = AppearanceSelector::button();
        let contract = ButtonAppearanceContract::new(vec![selector.clone()], Some(product)).unwrap();
        let configuration = ButtonAppearanceConfiguration::new(
            AppearanceConfigurationId {
                owner:      AppearanceConfigurationOwner::Product(product),
                generation: 1,
            },
            contract.clone(),
            vec![ButtonAppearanceDefinition {
                selector: selector.clone(),
                values:   theme.button_appearance_values(&contract),
            }],
            Vec::new(),
        )
        .unwrap();
        let style = configuration.prepare_style(selector, AppearanceFallbackPolicy::Reject).unwrap();
        let selection = Some(ProductSelectionFact {
            owner:    product,
            selected: true,
        });
        button.set_appearance(style.clone(), selection).unwrap();
        assert_eq!(button.sdf_request_snapshot(), Some(dark));
        button.update(0.0, &mut cx);
        cx.take_widget_invalidations();
        assert_eq!(button.sdf_request_snapshot(), None);
        assert!(button.pending_ordinary_appearance.is_none());
        assert_eq!(button.appearance_style(&theme).unwrap(), style);
        assert!(matches!(button.requested_appearance.as_ref(), Some(RequestedButtonAppearance::Prepared(_, fact)) if *fact == selection));
        button.request_sdf_material(Some(ButtonSdfRestingProfile::Light)).unwrap();
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), None);
        assert_eq!(button.appearance_style(&theme).unwrap(), style);
        assert!(matches!(button.requested_appearance.as_ref(), Some(RequestedButtonAppearance::Prepared(_, fact)) if *fact == selection));
        assert_eq!(cx.take_widget_invalidations(), (false, false, false));
        assert!(!button.needs_update());

        button.use_default_appearance();
        button.update(0.0, &mut cx);
        cx.take_widget_invalidations();
        let light = button.sdf_request_snapshot().unwrap();
        assert_eq!(light.profile, ButtonSdfRestingProfile::Light);
        assert_eq!(light.revision, dark.revision.checked_increment().unwrap());
        assert_eq!(button.appearance_style(&theme).unwrap(), material_style);
        button.request_sdf_material(None).unwrap();
        assert_eq!(button.sdf_request_snapshot(), Some(light));
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot(), None);
        assert!(button.pending_ordinary_appearance.is_none());
        assert_eq!(cx.take_widget_invalidations(), (false, false, false));
        assert_eq!(button.appearance_style(&theme).unwrap(), default_style);
        let withdrawn_revision = button.sdf_request.revision.unwrap();
        assert_eq!(withdrawn_revision, light.revision.checked_increment().unwrap());
        button.request_sdf_material(None).unwrap();
        assert!(!button.needs_update());
        button.request_sdf_material(Some(ButtonSdfRestingProfile::Light)).unwrap();
        button.update(0.0, &mut cx);
        assert_eq!(button.sdf_request_snapshot().unwrap().revision, withdrawn_revision.checked_increment().unwrap());
        assert_eq!(button.resolved_appearance, original_projection);
        assert_eq!(button.layout_bounds, original_bounds);
        assert_eq!(cx.take_widget_invalidations(), (false, false, false));
        assert!(!button.needs_update());
        // No framework facts were fabricated: this is local Update request proof,
        // not an admitted resource, App-frame, rendered-Button or Focus proof.
    }
}

#[cfg(test)]
mod dialog_navigation_tests {
    use super::*;
    use crate::{
        core::{
            event::{KeyEvent, KeyboardAuthorityMode, Modifiers, PhysicalKeyCode},
            widget_tree::WidgetTree,
        },
        utils::id::TreeWidgetId,
        widgets::label::Label,
    };

    fn arrow(tree: &mut WidgetTree, source: NodeId, key: KeyCode) -> (bool, Option<TreeWidgetId>) {
        let owner = tree.widget_id_for_node(source).unwrap();
        let tree_ptr = tree as *mut WidgetTree;
        let mut cx = EventContext::new(owner, tree_ptr, 0, std::ptr::null_mut(), None, None, false, false, KeyboardAuthorityMode::Navigation);
        let event = Event::Key(KeyEvent {
            key_code:     key,
            physical_key: PhysicalKeyCode::Unknown,
            is_down:      true,
            is_repeat:    false,
            modifiers:    Modifiers::default(),
            text:         None,
        });
        let handled = tree.node_mut(source).unwrap().widget.handle_event(&mut cx, &event, EventPhase::Target);
        let redirect = cx.focus_redirect();

        (handled, redirect)
    }

    #[test]
    fn ordinary_buttons_do_not_acquire_dialog_arrow_navigation() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Label::new("Root")), None, 0);
        let source = tree.add_child(root, Box::new(Button::with_text("Ordinary")), None, 0);
        for key in [KeyCode::Left, KeyCode::Up, KeyCode::Right, KeyCode::Down] {
            assert_eq!(arrow(&mut tree, source, key), (false, None));
        }
        assert!(Button::new(root).dialog_neighbors.is_none());
        assert!(Button::with_text("Ordinary").dialog_neighbors.is_none());
    }

    #[test]
    fn dialog_neighbors_resolve_current_mounts_and_refuse_retired_wrong_tree_or_leased_targets() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Label::new("Root")), None, 0);
        let source = tree.add_child(root, Box::new(Button::with_text("Current")), None, 0);
        let previous = tree.add_child(root, Box::new(Button::with_text("Previous")), None, 0);
        let next = tree.add_child(root, Box::new(Button::with_text("Next")), None, 0);
        let source_handle = tree.widget_handle::<Button>(source).unwrap();
        let previous_handle = tree.widget_handle::<Button>(previous).unwrap();
        let next_handle = tree.widget_handle::<Button>(next).unwrap();
        tree.update_widget(&source_handle, |button, _| button.set_dialog_neighbors(previous_handle.clone(), next_handle.clone()))
            .unwrap();
        for key in [KeyCode::Left, KeyCode::Up] {
            assert_eq!(arrow(&mut tree, source, key), (true, tree.widget_id_for_node(previous)));
        }
        for key in [KeyCode::Right, KeyCode::Down] {
            assert_eq!(arrow(&mut tree, source, key), (true, tree.widget_id_for_node(next)));
        }

        let (leased, _, rect) = tree.take_widget(next).unwrap();
        assert_eq!(arrow(&mut tree, source, KeyCode::Right), (true, None));
        {
            let _layout = crate::core::rect_authority::LayoutAuthorityGuard::enter();
            tree.restore_widget(next, leased, rect);
        }
        tree.replace_widget_only(next, Box::new(Button::with_text("Replacement")));
        assert!(tree.resolve_widget(&next_handle).is_err());
        assert_eq!(arrow(&mut tree, source, KeyCode::Right), (true, None), "a replacement cannot inherit the retired membership");

        let mut other = WidgetTree::new();
        let foreign = other.create_root(Box::new(Button::with_text("Other tree")), None, 0);
        let foreign_handle = other.widget_handle::<Button>(foreign).unwrap();
        tree.update_widget(&source_handle, |button, _| button.set_dialog_neighbors(foreign_handle.clone(), foreign_handle))
            .unwrap();
        assert_eq!(arrow(&mut tree, source, KeyCode::Left), (true, None));
        assert_eq!(arrow(&mut tree, source, KeyCode::Right), (true, None));
    }
}
