//! Appearance declarations and semantic resolution for retained controls.
//!
//! The module provides checked control appearances, exact Button selectors and
//! discrete application component parts. A resolution combines declared values
//! with separately supplied framework, local and product facts.
//!
//! Use [`ButtonAppearanceConfiguration`] for an ordinary Button and
//! [`ComponentAppearanceConfiguration`] for a product component. Preparation
//! returns owned values. The consuming widget retains layout, publication,
//! resource admission and rendering responsibility.

use crate::{
    core::{
        event::{InteractionDomainId, InteractionDomains, KeyboardAuthorityMode, WindowId},
        focus_authority::FocusDomainId,
        layout::Padding,
        paint::{Color, SurfaceGradient},
        widget_tree::WidgetTree,
    },
    utils::id::TreeWidgetId,
};
use std::collections::{HashMap, HashSet};

/// Paint a resolved legacy cue, after its caller qualifies ownership or authors an inert illustration.
pub(crate) fn paint_focus_geometry(scene: &mut dyn crate::core::paint::PaintSink, rect: crate::core::math::RectF, radius: f32, width: f32, color: Color) {
    if radius > 0.0 {
        scene.push_border_rounded_rect(rect, color, width, crate::core::paint::RoundedCorners::uniform(radius), crate::core::paint::LAYER_FOCUS, None);
    } else {
        scene.push_border_rect(rect, color, width, crate::core::paint::LAYER_FOCUS, None);
    }
}

mod contrast;
#[cfg(test)]
pub(crate) use contrast::contrast_ratio;
pub(crate) use contrast::contrasted_color;
mod readout;
pub use readout::{ReadoutAppearance, ReadoutMetrics, ReadoutPaintValues, ReadoutRegionPaint};
mod component;
pub use component::{
    ComponentAppearanceConfiguration, ComponentAppearanceContract, ComponentAppearanceDefinition, ComponentAppearanceFallback, ComponentAppearancePart,
    ComponentStylePreparationFailure, ComponentStyleRequest, PreparedComponentStyle,
};

/// Material selected by the Theme for Buttons that inherit its policy.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ButtonMaterialPolicy {
    /// Use the standard painted Button material.
    #[default]
    Standard,

    /// Select the version-three SDF Button material when the material path admits it.
    SdfV3,
}

/// Explicit action appearance for an ordinary [`Button`](crate::widgets::button::Button).
///
/// The application chooses this presentation independently of command policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonTone {
    /// Prominent action.
    Primary,
    /// Destructive action.
    Destructive,
    /// Emphatic destructive confirmation.
    Danger,
}

/// Explicit quiet appearance intent for an ordinary Button (HAL405 section 15).
///
/// Tone selects Theme paint values, not action policy, confirmation or product
/// selection. It is never inferred from a parent, caption, icon or action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarButtonTone {
    /// Transparent rest with neutral ink and a perimeter revealed on interaction.
    Neutral,

    /// Transparent rest with readable danger ink and a restrained danger perimeter.
    /// The authored operation name and its execution policy remain caller-owned.
    Destructive,
}

/// Immutable checked palette for one Switch's authored rounded track and thumb.
///
/// HAL-012 admits four stored linear RGBA colors for OFF/ON presentation. This
/// value owns paint inputs, not geometry, theme publication, input/state, cadence
/// or lifecycle. Construction validates every component without converting or
/// normalizing the supplied colors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchAppearance {
    /// Authored track color selected by the actual OFF value.
    off_track: Color,

    /// Authored track color selected by the actual ON value.
    on_track: Color,

    /// Authored thumb color selected by the actual OFF value.
    off_thumb: Color,

    /// Authored thumb color selected by the actual ON value.
    on_thumb: Color,
}

/// Failure to construct a checked Switch palette from the supplied colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchAppearanceError {
    /// At least one linear R/G/B/A component is nonfinite or outside inclusive `0..=1`.
    ///
    /// The error carries no per-color or per-channel payload.
    InvalidColor,
}

impl std::fmt::Display for SwitchAppearanceError {
    /// Describe the allowed linear RGBA range for Switch colors.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Switch colors must be finite linear RGBA in 0..=1")
    }
}

impl std::error::Error for SwitchAppearanceError {}

impl SwitchAppearance {
    /// Retain the supplied OFF/ON track and thumb colors after checked validation.
    ///
    /// Every existing linear R/G/B/A component must be finite and in inclusive
    /// `0..=1`. Values are stored unchanged: no clamping, normalization or color-space
    /// conversion occurs here.
    ///
    /// # Errors
    ///
    /// Returns [`SwitchAppearanceError::InvalidColor`] if any component fails.
    pub fn try_new(off_track: Color, on_track: Color, off_thumb: Color, on_thumb: Color) -> Result<Self, SwitchAppearanceError> {
        if ![off_track, on_track, off_thumb, on_thumb].into_iter().all(valid_color) {
            return Err(SwitchAppearanceError::InvalidColor);
        }

        Ok(Self {
            off_track,
            on_track,
            off_thumb,
            on_thumb,
        })
    }

    /// Return a copy of the stored OFF track color.
    pub const fn off_track(&self) -> Color {
        self.off_track
    }

    /// Return a copy of the stored ON track color.
    pub const fn on_track(&self) -> Color {
        self.on_track
    }

    /// Return a copy of the stored OFF thumb color.
    pub const fn off_thumb(&self) -> Color {
        self.off_thumb
    }

    /// Return a copy of the stored ON thumb color.
    pub const fn on_thumb(&self) -> Color {
        self.on_thumb
    }
}

/// Immutable product-selected input colors and corner geometry (HAL012).
///
/// Standalone `TextField` and `ComboBox` consume the surface, border, inner edge,
/// radius and optional interaction surfaces. `ComboBox` also consumes the affordance
/// and popup roles.
/// Framework Focus/Capture and qualified cell/composite presentation retain
/// their existing authority. No value changes layout, hit regions or editing.
#[derive(Debug, Clone, PartialEq)]
pub struct InputSurfaceAppearance {
    surface:         SurfaceGradient,
    border:          Color,
    inner_edge:      Color,
    affordance:      Color,
    popup_surface:   Color,
    popup_highlight: Color,
    radius:          f32,
    focus_colors:    Option<(Color, Color)>,
    state_surfaces:  Option<(SurfaceGradient, SurfaceGradient)>,
    open_surface:    Option<SurfaceGradient>,
}

/// Failure to construct or extend a checked input surface appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputSurfaceAppearanceError {
    /// A supplied base color contains a nonfinite or out-of-range linear RGBA component.
    InvalidColor,

    /// The radius is nonfinite or outside the inclusive `0..=64` range.
    InvalidRadius,

    /// A focus or capture color is invalid, or the two colors are equal while both are visible.
    InvalidFocusColors,
}

impl std::fmt::Display for InputSurfaceAppearanceError {
    /// Describe the invalid input or focus palette.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidColor => write!(f, "input surface colors must be finite linear RGBA in 0..=1"),
            Self::InvalidRadius => write!(f, "input surface radius must be finite and in 0..=64"),
            Self::InvalidFocusColors => write!(f, "focus and capture borders must be finite colors, distinct when both are visible"),
        }
    }
}

impl std::error::Error for InputSurfaceAppearanceError {}

impl InputSurfaceAppearance {
    /// Construct a base appearance with a surface, five checked colors and a corner radius.
    ///
    /// The typed gradient is retained as supplied. The remaining color components must
    /// be finite linear RGBA values in `0..=1`. Optional state and cue values start absent.
    ///
    /// # Errors
    ///
    /// Invalid colors return [`InputSurfaceAppearanceError::InvalidColor`]. A
    /// nonfinite radius or one outside `0..=64` returns `InvalidRadius`.
    pub fn try_new(
        surface: SurfaceGradient,
        border: Color,
        inner_edge: Color,
        affordance: Color,
        popup_surface: Color,
        popup_highlight: Color,
        radius: f32,
    ) -> Result<Self, InputSurfaceAppearanceError> {
        if ![border, inner_edge, affordance, popup_surface, popup_highlight].into_iter().all(valid_color) {
            return Err(InputSurfaceAppearanceError::InvalidColor);
        }

        if !radius.is_finite() || !(0.0..=64.0).contains(&radius) {
            return Err(InputSurfaceAppearanceError::InvalidRadius);
        }

        Ok(Self {
            surface,
            border,
            inner_edge,
            affordance,
            popup_surface,
            popup_highlight,
            radius,
            focus_colors: None,
            state_surfaces: None,
            open_surface: None,
        })
    }

    /// Configure colors for actual framework focus and capture.
    ///
    /// An explicit transparent color omits that ComboBox perimeter. Its
    /// caret still distinguishes focus and capture. TextField retains its
    /// required border fallback for an absent perimeter.
    ///
    /// # Errors
    ///
    /// Returns [`InputSurfaceAppearanceError::InvalidFocusColors`] if a color
    /// is outside finite linear RGBA `0..=1`, or both visible colors are equal.
    pub fn try_with_focus_colors(mut self, focused: Color, captured: Color) -> Result<Self, InputSurfaceAppearanceError> {
        if !valid_color(focused) || !valid_color(captured) || (focused.a > 0.0 && captured.a > 0.0 && focused == captured) {
            return Err(InputSurfaceAppearanceError::InvalidFocusColors);
        }

        self.focus_colors = Some((focused, captured));
        Ok(self)
    }

    /// Return the configured `(focused, captured)` colors, including explicit transparency.
    pub fn focus_colors(&self) -> Option<(Color, Color)> {
        self.focus_colors
    }

    pub(crate) fn focus_border(&self, state: crate::core::theme::ControlChromeState) -> Option<Color> {
        let (focused, captured) = self.focus_colors?;
        let color = match state {
            crate::core::theme::ControlChromeState::Focused => Some(focused),
            crate::core::theme::ControlChromeState::Captured => Some(captured),
            _ => None,
        };
        color.filter(|color| color.a > 0.0)
    }

    /// Borrow the base surface, used when no interaction-specific surface applies.
    pub fn surface(&self) -> &SurfaceGradient {
        &self.surface
    }

    /// Select Hover and Active face materials for standalone inputs.
    /// A visible Focus/Capture cue selects Active ahead of Hover. The base
    /// `surface()` is used for Idle, Disabled and any omitted state material.
    /// A ComboBox popup also uses Active while open or revealing unless
    /// `with_open_surface()` supplies a distinct trigger material.
    pub fn with_state_surfaces(mut self, hover: SurfaceGradient, active: SurfaceGradient) -> Self {
        self.state_surfaces = Some((hover, active));
        self
    }

    /// Select the ComboBox trigger material while its popup is open or revealing.
    /// This takes precedence over Hover/Active until the closing reveal settles;
    /// then the current closed interaction material returns. The popup body still
    /// uses `popup_surface()`. Omission preserves the existing Active fallback.
    pub fn with_open_surface(mut self, surface: SurfaceGradient) -> Self {
        self.open_surface = Some(surface);
        self
    }

    pub(crate) fn has_state_surfaces(&self) -> bool {
        self.state_surfaces.is_some()
    }

    pub(crate) fn surface_for_interaction(&self, hovered: bool, active: bool, popup_visible: bool) -> &SurfaceGradient {
        if popup_visible {
            if let Some(surface) = &self.open_surface {
                return surface;
            }
        }
        match &self.state_surfaces {
            Some((_, surface)) if active || popup_visible => surface,
            Some((surface, _)) if hovered => surface,
            _ => &self.surface,
        }
    }

    /// Return the base perimeter color.
    pub fn border(&self) -> Color {
        self.border
    }

    /// Return the inner-edge color.
    pub fn inner_edge(&self) -> Color {
        self.inner_edge
    }

    /// Return the ComboBox affordance color.
    pub fn affordance(&self) -> Color {
        self.affordance
    }

    /// Return the ComboBox popup body color.
    pub fn popup_surface(&self) -> Color {
        self.popup_surface
    }

    /// Return the ComboBox popup highlight color.
    pub fn popup_highlight(&self) -> Color {
        self.popup_highlight
    }

    /// Return the configured corner radius in layout units.
    pub fn radius(&self) -> f32 {
        self.radius
    }
}

/// HAL391: a qualified embedding role, never an application feature switch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum CellEditorPresentation {
    #[default]
    Standalone,
    CellIntegrated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CellEditorVisualFacts {
    pub disabled: bool,
    pub hovered:  bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CellEditorPresentationRefusal {
    UnavailableMount,
    WrongConsumer,
    UnsupportedFamily,
}

/// Immutable same-frame evidence; no geometry or editing authority is stored here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CellEdgePresentation {
    pub row:        u64,
    pub column:     crate::model::tabular::column::ColumnId,
    pub editor:     crate::core::widget_tree::WidgetMountToken,
    pub consumer:   crate::core::widget_tree::WidgetMountToken,
    pub window:     WindowId,
    pub domain:     InteractionDomainId,
    pub state:      crate::core::theme::ControlChromeState,
    pub validation: crate::core::theme::ControlValidationState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CellEditorEmbedding {
    pub row:      u64,
    pub column:   crate::model::tabular::column::ColumnId,
    pub editor:   crate::core::widget_tree::WidgetMountToken,
    pub consumer: crate::core::widget_tree::WidgetMountToken,
}

/// Closed ListView/header -> its wired ScrollArea -> its own CMS body relation.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListViewCellEdgeDeclaration {
    pub header:                    crate::core::widget_tree::WidgetMountToken,
    pub scroll:                    crate::core::widget_tree::WidgetMountToken,
    pub body:                      crate::core::widget_tree::WidgetMountToken,
    pub header_height:             f32,
    pub leading_cell_edge_at_rest: bool,
    pub exterior_edges:            bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListViewCellEdgeAllocation {
    pub row:               u64,
    pub column:            crate::model::tabular::column::ColumnId,
    pub rect:              crate::core::math::RectF,
    pub clip:              crate::core::math::RectF,
    pub selected:          bool,
    pub hovered:           bool,
    pub pinned:            bool,
    pub row_hovered:       bool,
    pub full_surface_bool: bool,
    pub display_only_date: bool,
}

pub(crate) struct ListViewCellEdgeInput {
    pub declaration:      ListViewCellEdgeDeclaration,
    pub scale_factor:     f32,
    pub allocations:      Vec<ListViewCellEdgeAllocation>,
    pub focused_row_rect: Option<crate::core::math::RectF>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListViewHeaderEdge {
    Cell(crate::core::theme::ControlChromeState),
    RowCursor,
}

impl ListViewHeaderEdge {
    pub(crate) fn priority(self) -> (u8, bool) {
        match self {
            Self::Cell(state) => (cell_edge_priority(state), false),
            Self::RowCursor => (cell_edge_priority(crate::core::theme::ControlChromeState::Selected), true),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListViewHeaderEdgeSpan {
    pub start: f32,
    pub end:   f32,
    pub edge:  ListViewHeaderEdge,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListViewLeadingEdgeSpan {
    pub position: f32,
    pub start:    f32,
    pub end:      f32,
}

/// One completed publication consumed by both retained fragments. Coordinates
/// of boundary spans are window space; allocations remain body paint space.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListViewCellEdgeProjection {
    pub declaration:   ListViewCellEdgeDeclaration,
    pub window:        WindowId,
    pub domain:        InteractionDomainId,
    pub scale_factor:  f32,
    pub body_scroll:   (f32, f32),
    pub boundary:      Option<f32>,
    pub exterior_body: Option<crate::core::math::RectF>,
    pub spans:         Vec<ListViewHeaderEdgeSpan>,

    /// The portion of the focused row's top edge owned by the fixed header.
    pub row_cursor_at_header: Option<(f32, f32)>,

    pub leading_idle_spans:  Vec<ListViewLeadingEdgeSpan>,
    pub row_hovered_editors: HashMap<TreeWidgetId, crate::core::widget_tree::WidgetMountToken>,
    pub display_only_dates:  HashSet<(u64, crate::model::tabular::column::ColumnId)>,
    pub allocations:         Vec<ListViewCellEdgeAllocation>,
}

pub(crate) fn cell_edge_state(state: crate::core::theme::ControlChromeState, selected: bool, hovered: bool) -> crate::core::theme::ControlChromeState {
    use crate::core::theme::ControlChromeState as State;
    match state {
        State::Idle if selected => State::Selected,
        State::Idle if hovered => State::Hovered,
        state => state,
    }
}

pub(crate) fn cell_edge_priority(state: crate::core::theme::ControlChromeState) -> u8 {
    use crate::core::theme::ControlChromeState as State;
    match state {
        State::Disabled => 6,
        State::Captured => 5,
        State::Focused => 4,
        State::Selected => 3,
        State::Hovered | State::Pressed => 2,
        State::Idle => 1,
    }
}

/// Maximum number of declared appearance selectors in a Button or component contract.
/// Definition and fallback collections are also bounded separately by this limit.
pub const MAX_APPEARANCE_SELECTORS: usize = 64;

/// Maximum number of product qualifiers in one selector.
pub const MAX_APPEARANCE_QUALIFIERS: usize = 8;

/// Maximum size of the explicit request batch supplied for preparation.
pub const MAX_PREPARED_APPEARANCE_REQUESTS: usize = 256;

/// Maximum number of typed layers around the control's own content.
pub const MAX_BUTTON_COMPOSITION_LAYERS: usize = 5;

/// A namespace supplied by the product owner, never an allocated runtime owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProductAppearanceOwner(
    /// Namespace identifier supplied by the product owner.
    pub u64,
);

/// Identity of the component whose appearance is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComponentAddress {
    /// The framework's ordinary Button component.
    Button,

    /// An application component identified in its product namespace.
    Product {
        /// Namespace that defines the component.
        owner: ProductAppearanceOwner,

        /// Component key within that namespace.
        key: u32,
    },
}

/// Identity of a visual part within a component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VisualPart {
    /// The component's required primary visual part.
    Body,

    /// A named application-defined visual part.
    Product {
        /// Namespace that defines the part.
        owner: ProductAppearanceOwner,

        /// Part key within that namespace.
        key: u32,
    },
}

/// Exact pair identifying a component and one of its visual parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppearanceAddress {
    /// Component whose appearance is requested.
    pub component: ComponentAddress,

    /// Visual part addressed within the component.
    pub part: VisualPart,
}

impl AppearanceAddress {
    /// Address used by ordinary Button appearance contracts.
    pub const BUTTON_BODY: Self = Self {
        component: ComponentAddress::Button,
        part:      VisualPart::Body,
    };
}

/// Named appearance variant for an exact selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AppearanceVariant {
    /// The default variant within the addressed component and part.
    Default,

    /// A named variant in a product namespace.
    Product {
        /// Namespace that defines the variant.
        owner: ProductAppearanceOwner,

        /// Variant key within that namespace.
        key: u32,
    },
}

/// Finite value supplied for a product qualifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QualifierValue {
    /// An explicitly supplied boolean choice.
    Flag(bool),

    /// A numeric choice interpreted by the product owner.
    Choice(u32),
}

/// Meaning belongs to this product's declaration. There is no framework-fact
/// qualifier namespace and no string interpretation of focus or capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppearanceQualifier {
    /// Product namespace that defines the qualifier's meaning.
    pub owner: ProductAppearanceOwner,

    /// Key for this qualifier within its owner's namespace.
    pub key: u32,

    /// Value to match exactly in the selector.
    pub value: QualifierValue,
}

/// Exact appearance address, variant and sorted qualifier set.
///
/// Lookup compares the full value. Qualifiers carry product facts independently
/// of the framework's focus and capture facts.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppearanceSelector {
    address:    AppearanceAddress,
    variant:    AppearanceVariant,
    qualifiers: Vec<AppearanceQualifier>,
}

impl AppearanceSelector {
    /// Construct an exact selector and sort its product qualifiers.
    ///
    /// # Errors
    ///
    /// Returns [`AppearanceProblem::DeclarationLimit`] when there are more than
    /// [`MAX_APPEARANCE_QUALIFIERS`] qualifiers, or `DuplicateQualifier` if the same
    /// owner and key appear twice, regardless of value.
    pub fn new(address: AppearanceAddress, variant: AppearanceVariant, mut qualifiers: Vec<AppearanceQualifier>) -> Result<Self, AppearanceProblem> {
        if qualifiers.len() > MAX_APPEARANCE_QUALIFIERS {
            return Err(AppearanceProblem::DeclarationLimit);
        }

        qualifiers.sort();
        if qualifiers.windows(2).any(|pair| pair[0].owner == pair[1].owner && pair[0].key == pair[1].key) {
            return Err(AppearanceProblem::DuplicateQualifier);
        }

        Ok(Self { address, variant, qualifiers })
    }

    /// Construct the Button body selector for the default variant with no qualifiers.
    pub fn button() -> Self {
        Self {
            address:    AppearanceAddress::BUTTON_BODY,
            variant:    AppearanceVariant::Default,
            qualifiers: Vec::new(),
        }
    }

    /// Return the component and part addressed by this selector.
    pub fn address(&self) -> AppearanceAddress {
        self.address
    }

    /// Return the exact variant of this selector.
    pub fn variant(&self) -> AppearanceVariant {
        self.variant
    }

    /// Borrow the qualifiers in their stored sorted order.
    pub fn qualifiers(&self) -> &[AppearanceQualifier] {
        &self.qualifiers
    }
}

/// Exact admitted selectors, with no wildcard, cascade or implicit qualifier
/// defaults. Optional selection is a product fact, not a new Button behavior.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonAppearanceContract {
    selectors:       Vec<AppearanceSelector>,
    selection_owner: Option<ProductAppearanceOwner>,
}

impl ButtonAppearanceContract {
    /// Declare the exact selectors admitted for the ordinary Button body.
    ///
    /// # Errors
    ///
    /// Rejects an empty or oversized selector set, any other visual address, and
    /// exact duplicate selectors. Accepted selectors are stored in sorted order.
    pub fn new(mut selectors: Vec<AppearanceSelector>, selection_owner: Option<ProductAppearanceOwner>) -> Result<Self, AppearanceProblem> {
        if selectors.is_empty() || selectors.len() > MAX_APPEARANCE_SELECTORS {
            return Err(AppearanceProblem::DeclarationLimit);
        }

        if selectors.iter().any(|s| s.address != AppearanceAddress::BUTTON_BODY) {
            return Err(AppearanceProblem::UnknownAddress);
        }

        selectors.sort();
        if selectors.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(AppearanceProblem::DuplicateSelector);
        }

        Ok(Self { selectors, selection_owner })
    }

    /// Create the standard contract with the default Button selector and no selection owner.
    pub fn standard() -> Self {
        Self {
            selectors:       vec![AppearanceSelector::button()],
            selection_owner: None,
        }
    }

    /// Borrow the admitted selectors in sorted order.
    pub fn selectors(&self) -> &[AppearanceSelector] {
        &self.selectors
    }

    /// Return the declared owner of Button selection facts, if any.
    pub fn selection_owner(&self) -> Option<ProductAppearanceOwner> {
        self.selection_owner
    }
}

/// A frame projection supplied by existing framework authorities.
/// Private fields prevent product qualifiers minting facts.
/// Booleans describe this consuming owner in the indicated active domains, not
/// whether some other owner in a window holds focus/capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameworkAppearanceFacts {
    pub(crate) window:             WindowId,
    pub(crate) interaction_domain: InteractionDomainId,

    /// Mirrors the focus authority's absent active-domain state without a sentinel.
    pub(crate) focus_domain: Option<FocusDomainId>,

    pub(crate) window_active:             bool,
    pub(crate) interaction_domain_active: bool,
    pub(crate) focused:                   bool,
    pub(crate) navigation_cue_eligible:   bool,
    keyboard_focus_cue:                   bool,
    pub(crate) keyboard_captured:         bool,
    pub(crate) pointer_captured:          bool,
    pub(crate) scroll_captured:           bool,
}

impl FrameworkAppearanceFacts {
    /// Return the window to which this projection belongs.
    pub fn window(&self) -> WindowId {
        self.window
    }

    /// Return the interaction domain for this window's consuming owner.
    pub fn interaction_domain(&self) -> InteractionDomainId {
        self.interaction_domain
    }

    /// Return the projected active focus domain, if one is present.
    pub fn focus_domain(&self) -> Option<FocusDomainId> {
        self.focus_domain
    }

    /// Return whether the projection's window is active.
    pub fn window_active(&self) -> bool {
        self.window_active
    }

    /// Return whether the projection's interaction domain is active.
    pub fn interaction_domain_active(&self) -> bool {
        self.interaction_domain_active
    }

    /// Return whether this owner holds focus in the active window and domain.
    pub fn focused(&self) -> bool {
        self.focused
    }

    /// Return navigation cue eligibility for the projected owner.
    pub fn navigation_cue_eligible(&self) -> bool {
        self.navigation_cue_eligible
    }

    /// Return basic cue visibility before applying a cue modality.
    ///
    /// Keyboard capture shows a cue. Navigation focus shows one when eligible.
    pub fn focus_cue_visible(&self) -> bool {
        self.keyboard_captured || (self.focused && self.navigation_cue_eligible)
    }

    /// Return whether this owner currently holds keyboard capture.
    pub fn keyboard_captured(&self) -> bool {
        self.keyboard_captured
    }

    /// Return whether this owner currently captures any pointer.
    pub fn pointer_captured(&self) -> bool {
        self.pointer_captured
    }

    /// Return whether this owner currently holds scroll capture.
    pub fn scroll_captured(&self) -> bool {
        self.scroll_captured
    }

    /// Caret-space identity excludes only this decorative cue.
    pub(crate) fn without_keyboard_focus_cue(self) -> Self {
        Self {
            keyboard_focus_cue: false,
            ..self
        }
    }

    /// Synthetic values for pure contract tests; not an authority receipt.
    #[cfg(feature = "test-harness")]
    pub fn for_test(
        window: WindowId,
        interaction_domain: InteractionDomainId,
        focus_domain: Option<FocusDomainId>,
        focused: bool,
        keyboard_captured: bool,
        pointer_captured: bool,
        scroll_captured: bool,
    ) -> Self {
        Self {
            window,
            interaction_domain,
            focus_domain,
            window_active: true,
            interaction_domain_active: true,
            focused,
            navigation_cue_eligible: true,
            keyboard_focus_cue: false,
            keyboard_captured,
            pointer_captured,
            scroll_captured,
        }
    }
}

/// Immutable input-owner publication shared by one window's update and paint.
/// Remembered ownership is kept distinct from active ownership. The previous
/// publication is retained only to invalidate paint, never to route input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FrameworkAppearanceSnapshot {
    window:                    WindowId,
    interaction_domain:        InteractionDomainId,
    active_window:             Option<WindowId>,
    active_interaction_domain: Option<InteractionDomainId>,
    focus_domain:              Option<FocusDomainId>,
    focused_owner:             Option<TreeWidgetId>,
    keyboard_mode:             KeyboardAuthorityMode,
    navigation_cue_eligible:   bool,
    navigation_cue_dismissed:  bool,
    keyboard_focus_cue:        bool,
    pointer_capture_owners:    Vec<TreeWidgetId>,
    scroll_capture_owner:      Option<TreeWidgetId>,
}

impl FrameworkAppearanceSnapshot {
    pub(crate) fn capture(domains: &InteractionDomains, window: WindowId, tree: &WidgetTree) -> Option<Self> {
        Self::capture_for_root(domains, window, tree, tree.root()?)
    }

    pub(crate) fn capture_for_root(domains: &InteractionDomains, window: WindowId, tree: &WidgetTree, root: crate::core::widget_tree::NodeId) -> Option<Self> {
        tree.node(root)?;
        let interaction_domain = domains.domain_for_window(window)?;
        let state = domains.state(interaction_domain)?;
        let active_window = domains.active_window();
        // Defensive read-side filtering only. Production removal cleanup and
        // focus recovery own teardown; this projection cannot repair authority.
        let live_owner = |owner| tree.find_by_id(owner).is_some_and(|node| tree.is_descendant_or_same(node, root));
        let mut pointer_capture_owners: Vec<_> = state
            .pointer_capture_manager
            .active_pointers()
            .into_iter()
            .filter_map(|pointer| state.pointer_capture_manager.current_capture(pointer))
            .filter(|owner| live_owner(*owner))
            .collect();
        pointer_capture_owners.sort_unstable_by_key(|owner| owner.0);
        pointer_capture_owners.dedup();

        Some(Self {
            window,
            interaction_domain,
            active_window,
            active_interaction_domain: active_window.and_then(|active| domains.domain_for_window(active)),
            focus_domain: state.focus_manager.active_focus_domain(),
            focused_owner: state.focus_manager.focused().filter(|owner| live_owner(*owner)),
            keyboard_mode: state.keyboard_mode,
            navigation_cue_eligible: state.ui_interaction_policy() == crate::core::event::UiInteractionPolicy::NavigationAndCapture,
            navigation_cue_dismissed: state.focus_manager.navigation_cue_dismissed(tree),
            keyboard_focus_cue: state.focus_manager.keyboard_focus_cue(tree),
            pointer_capture_owners,
            scroll_capture_owner: state.scroll_capture_owner.filter(|owner| live_owner(*owner)),
        })
    }

    pub(crate) fn active_focused_owner(&self) -> Option<TreeWidgetId> {
        self.is_active().then_some(self.focused_owner).flatten()
    }

    pub(crate) fn keyboard_mode(&self) -> KeyboardAuthorityMode {
        self.keyboard_mode
    }

    fn is_active(&self) -> bool {
        self.active_window == Some(self.window) && self.active_interaction_domain == Some(self.interaction_domain)
    }

    pub(crate) fn for_owner(&self, owner: TreeWidgetId) -> FrameworkAppearanceFacts {
        let active = self.is_active();
        let focused = active && self.focused_owner == Some(owner);
        FrameworkAppearanceFacts {
            window: self.window,
            interaction_domain: self.interaction_domain,
            focus_domain: self.focus_domain,
            window_active: self.active_window == Some(self.window),
            interaction_domain_active: self.active_interaction_domain == Some(self.interaction_domain),
            focused,
            navigation_cue_eligible: self.navigation_cue_eligible && (!focused || !self.navigation_cue_dismissed),
            keyboard_focus_cue: focused && self.keyboard_focus_cue,
            keyboard_captured: focused && self.keyboard_mode == KeyboardAuthorityMode::Capture,
            pointer_captured: active && self.pointer_capture_owners.contains(&owner),
            scroll_captured: active && self.scroll_capture_owner == Some(owner),
        }
    }

    pub(crate) fn owners(&self) -> impl Iterator<Item = TreeWidgetId> + '_ {
        self.focused_owner
            .into_iter()
            .chain(self.pointer_capture_owners.iter().copied())
            .chain(self.scroll_capture_owner)
    }
}

/// Values projected by the Button owner, independent of framework authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonAppearanceFacts {
    /// Whether the control is enabled for presentation.
    pub enabled: bool,

    /// Whether the control owner reports a hover.
    pub hovered: bool,

    /// Whether the control owner reports a press.
    pub pressed: bool,
}

impl Default for ButtonAppearanceFacts {
    /// Return the enabled, unhovered and unpressed default.
    fn default() -> Self {
        Self {
            enabled: true,
            hovered: false,
            pressed: false,
        }
    }
}

/// Selected state supplied independently by a declared product owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductSelectionFact {
    /// Namespace that owns the selection fact.
    pub owner: ProductAppearanceOwner,

    /// Whether this occurrence is selected.
    pub selected: bool,
}

/// Per-Button presentation of the navigation focus cue.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FocusCueModality {
    /// Show the cue whenever navigation focus is eligible.
    #[default]
    Default,

    /// Require accepted keyboard navigation or activation for the current focus owner.
    KeyboardOnly,
}

/// Immutable resolution input copied from separate owners for one request.
/// This is neither persistent interaction/presentation state nor a reducer;
/// resolved values retain it only as read-only provenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppearanceResolutionInput {
    framework:          FrameworkAppearanceFacts,
    button:             ButtonAppearanceFacts,
    selection:          Option<ProductSelectionFact>,
    focus_cue_modality: FocusCueModality,
}

impl AppearanceResolutionInput {
    /// Store the supplied framework facts, local facts and optional selection.
    ///
    /// Uses the default focus cue modality. The applicable style checks the facts
    /// when it resolves the request.
    pub fn new(framework: FrameworkAppearanceFacts, button: ButtonAppearanceFacts, selection: Option<ProductSelectionFact>) -> Self {
        Self {
            framework,
            button,
            selection,
            focus_cue_modality: FocusCueModality::Default,
        }
    }

    pub(crate) fn with_focus_cue_modality(mut self, modality: FocusCueModality) -> Self {
        self.focus_cue_modality = modality;
        self
    }

    /// Return the framework's snapshot for this request.
    pub fn framework(&self) -> FrameworkAppearanceFacts {
        self.framework
    }

    /// Return the Button owner's local enabled, hover and press facts.
    pub fn button(&self) -> ButtonAppearanceFacts {
        self.button
    }
    /// Local facts of the admitted ordinary discrete component (HAL-425D).
    pub fn component(&self) -> ComponentAppearanceFacts {
        self.button
    }

    /// Return the supplied product selection fact, if present.
    pub fn selection(&self) -> Option<ProductSelectionFact> {
        self.selection
    }
}

/// Configuration provenance includes the framework default without reserving
/// or fabricating a product namespace for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceConfigurationOwner {
    /// Provenance of a framework-owned configuration.
    Framework,

    /// Provenance of a configuration supplied by this product owner.
    Product(ProductAppearanceOwner),
}

/// Exact provenance of an appearance configuration, including its generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppearanceConfigurationId {
    /// Framework or product owner that supplies the configuration.
    pub owner: AppearanceConfigurationOwner,

    /// Supplied generation used in exact configuration matching.
    pub generation: u64,
}

/// Product-qualified image reference carried by a value declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageResourceReference {
    /// Product namespace that owns this image key.
    pub owner: ProductAppearanceOwner,

    /// Image key within the product namespace.
    pub key: u64,
}

/// Resource reference or binding carried by an appearance image.
///
/// The value can be validated for shape before the consumer admits its resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppearanceImageSource {
    /// Reference an image by product owner and key.
    Resource(ImageResourceReference),

    /// Carry an existing renderer image binding.
    Admitted(crate::renderer::image_binding::ImageBinding),

    /// Existing Image registration-number shape; no lifetime/admission proof.
    CurrentBinding {
        /// Texture registration number supplied by the current consumer.
        texture_id: u64,
    },
}

/// Image surface data with an appearance-specific resource or binding.
pub type AppearanceImage = crate::core::paint::SurfaceImage<AppearanceImageSource>;

/// Typed fill used for an appearance surface or underlay.
pub type AppearanceSurface = crate::core::paint::SurfaceFill<AppearanceImageSource>;

/// Color and width of a typed appearance stroke.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppearanceStroke {
    /// Stroke color in linear RGBA.
    pub color: Color,

    /// Stroke width in layout units, finite and positive for a valid stroke.
    pub width: f32,
}

/// Padding shared by both existing Button content paths. Text measurement stays
/// with the existing content/text owner. No allocated rect or source-image
/// dimensions enter this metric value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonAppearanceMetrics {
    /// Padding applied by the consuming layout owner.
    pub padding: Padding,
}

/// Optional instance inputs to resolve with a declared appearance.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ButtonInstanceAppearance {
    /// Explicit padding override. When present and valid, it takes precedence over declared padding.
    pub padding: Option<Padding>,
}

/// Fixed, bounded slots around component-owned content. None is an explicitly
/// permitted absence for underlay, border and overlay, never for the surface.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonPaintValues {
    /// Required surface fill behind the component's content.
    pub surface: AppearanceSurface,

    /// Corner radius in layout units, finite and nonnegative.
    pub radius: f32,

    /// Linear RGBA color supplied for the component's content.
    pub content_color: Color,

    /// Optional fill painted before the main surface.
    pub underlay: Option<AppearanceSurface>,

    /// Optional border stroke painted before content.
    pub border: Option<AppearanceStroke>,

    /// Optional overlay stroke painted after content.
    pub overlay: Option<AppearanceStroke>,
}

/// Authoring inputs may be incomplete. Freezing a configuration does not call
/// that configuration complete; resolve/prepare return missing-value outcomes.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonAppearanceValues {
    /// Declared layout metrics shared by the paint cases.
    pub metrics: Option<ButtonAppearanceMetrics>,

    /// Paint values for the resting case.
    pub resting: Option<ButtonPaintValues>,

    /// Paint values for the hovered case.
    pub hovered: Option<ButtonPaintValues>,

    /// Paint values for the pressed case.
    pub pressed: Option<ButtonPaintValues>,

    /// Paint values for the disabled case.
    pub disabled: Option<ButtonPaintValues>,

    /// Paint values required when the contract declares a selection owner.
    pub selected: Option<ButtonPaintValues>,

    /// Independent focus stroke required for Button and component bodies. Decorative parts omit it.
    pub focus: Option<AppearanceStroke>,
}

/// Shared layout metrics for one application component part.
pub type ComponentAppearanceMetrics = ButtonAppearanceMetrics;

/// Explicit instance overrides for one component part.
pub type ComponentInstanceAppearance = ButtonInstanceAppearance;

/// Finite paint values for one component part and paint case.
pub type ComponentPaintValues = ButtonPaintValues;

/// Declared metrics, paint cases and focus stroke for a component part.
pub type ComponentAppearanceValues = ButtonAppearanceValues;

/// Local enabled, hover and press facts supplied by the component owner.
pub type ComponentAppearanceFacts = ButtonAppearanceFacts;

/// Framework, local component and product selection facts for a part.
pub type ComponentAppearanceInput = AppearanceResolutionInput;

/// Paint case selected for a component part.
pub type ComponentPaintCase = ButtonPaintCase;

/// Resolved semantic values for a component part awaiting capability admission.
pub type ResolvedComponentAppearance = ResolvedButtonAppearance;

/// Reason an application component style could not be prepared.
pub type UnresolvedComponentStyle = UnresolvedButtonStyle;

/// Paint case selected by precedence from the supplied local and product facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonPaintCase {
    /// Enabled, unpressed, unhovered and unselected.
    Resting,

    /// Enabled and hovered, with no press.
    Hovered,

    /// Enabled and pressed.
    Pressed,

    /// Disabled, taking precedence over the other paint cases.
    Disabled,

    /// Enabled and selected, with no press or hover.
    Selected,
}

pub(crate) fn component_paint_case(enabled: bool, pressed: bool, hovered: bool, selected: bool) -> ButtonPaintCase {
    if !enabled {
        ButtonPaintCase::Disabled
    } else if pressed {
        ButtonPaintCase::Pressed
    } else if hovered {
        ButtonPaintCase::Hovered
    } else if selected {
        ButtonPaintCase::Selected
    } else {
        ButtonPaintCase::Resting
    }
}

/// Required appearance value absent from the chosen definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingAppearanceValue {
    /// No primary definition exists for the exact selector.
    Definition,

    /// The definition omits required metrics.
    Metrics,

    /// The definition omits a required paint case.
    Paint(ButtonPaintCase),

    /// The part profile requires a focus stroke and the definition omits it.
    FocusCue,
}

/// A supplied appearance value failed validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidAppearanceValue {
    /// Declared metrics or instance padding are invalid.
    Metrics,

    /// A surface or underlay has invalid color or image geometry.
    Surface,

    /// The corner radius is negative or nonfinite.
    Radius,

    /// The content color has a nonfinite or out-of-range channel.
    ContentColor,

    /// A border or overlay stroke has an invalid color or width.
    Stroke,

    /// The focus stroke has an invalid color or width, or is fully transparent.
    FocusCue,
}

/// Reason an appearance declaration, style or request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceProblem {
    /// The number of declarations, qualifiers or requests is outside the applicable bound.
    DeclarationLimit,

    /// Two qualifiers in a selector share an owner and key.
    DuplicateQualifier,

    /// The same exact selector is declared more than once in a set.
    DuplicateSelector,

    /// Fallbacks repeat the same exact selector and fallback ID.
    DuplicateFallback,

    /// A component contract declares the same visual part more than once.
    DuplicatePart,

    /// A component contract lacks its body part.
    MissingBody,

    /// The request names a different configuration identity.
    ConfigurationMismatch,

    /// The component or visual part address is outside the applicable contract.
    UnknownAddress,

    /// The address is valid but the exact selector is undeclared.
    UndeclaredSelector,

    /// Selection input or selected paint was supplied without a declared selection owner.
    UndeclaredSelection,

    /// The contract declares a selection owner but the request supplies no fact.
    MissingSelectionFact,

    /// The supplied selection fact has a different owner from the declaration.
    WrongSelectionOwner,

    /// The input reports keyboard capture for a Button, which its profile refuses.
    ButtonCannotCaptureKeyboard,

    /// The input reports keyboard capture for an application component part.
    ComponentCannotCaptureKeyboard,

    /// A decorative part declares a focus stroke.
    DecorativeFocusCue,

    /// A required appearance value is missing.
    Missing(MissingAppearanceValue),

    /// An appearance value is present but invalid.
    Invalid(InvalidAppearanceValue),

    /// No fallback matches the exact selector and approved ID.
    FallbackNotDeclared,
}

/// Product-qualified identifier for an appearance fallback declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppearanceFallbackId {
    /// Product namespace that owns the fallback identifier.
    pub owner: ProductAppearanceOwner,

    /// Fallback key within its product namespace.
    pub key: u32,
}

/// Whether preparation may use a named fallback for the exact selector.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AppearanceFallbackPolicy {
    /// Require a valid primary definition.
    #[default]
    Reject,

    /// Allow this exact fallback ID when primary value preparation permits fallback.
    Approve(AppearanceFallbackId),
}

/// Primary appearance value declaration for one exact selector.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonAppearanceDefinition {
    /// Exact selector that this definition supplies.
    pub selector: AppearanceSelector,

    /// Authored values checked for completeness when used.
    pub values: ButtonAppearanceValues,
}

/// Applies only to the exact declared selector, after its primary definition
/// fails semantic value resolution. Resource failure is not handled here.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonAppearanceFallback {
    /// ID a request can explicitly approve for this fallback.
    pub id: AppearanceFallbackId,

    /// Exact selector that this fallback can supply.
    pub selector: AppearanceSelector,

    /// Alternative values checked when this fallback is used.
    pub values: ButtonAppearanceValues,
}

/// Complete inputs for resolving one appearance against a configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct AppearanceRequest {
    /// Exact identity and generation of the requested configuration.
    pub configuration: AppearanceConfigurationId,

    /// Exact component, part, variant and qualifiers to resolve.
    pub selector: AppearanceSelector,

    /// Framework, local and product facts supplied for this request.
    pub input: AppearanceResolutionInput,

    /// Instance inputs, including any explicit padding override.
    pub instance: ButtonInstanceAppearance,

    /// Permission to consider an exact named fallback.
    pub fallback: AppearanceFallbackPolicy,
}

/// Provenance of the values used to resolve an appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceCoverage {
    /// Values came from the exact primary definition.
    Explicit,

    /// Values came from the exact approved fallback.
    Fallback {
        /// ID of the fallback whose values were used.
        id: AppearanceFallbackId,

        /// Primary problem that led to using the fallback.
        primary_problem: AppearanceProblem,
    },
}

/// Capability admission status of semantically resolved values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceAdmission {
    /// Semantic resolution alone does not admit a pipeline, target or resource.
    /// Each consumer must admit its actual material and clipping/order path.
    PendingCapabilityAdmission,
}

/// Typed role of a layer in the finite appearance composition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceRole {
    /// Optional fill beneath the main surface.
    Underlay,

    /// Required main fill behind the component's content.
    Surface,

    /// Optional perimeter stroke before content.
    Border,

    /// Optional decorative stroke after content.
    Overlay,

    /// Independent stroke for the eligible framework focus or capture cue.
    FocusCue,
}

/// Layer placement relative to the content the component paints itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentSide {
    /// Paint this layer before the component's content.
    BeforeContent,

    /// Paint this layer after the component's content.
    AfterContent,
}

impl AppearanceRole {
    /// Return where to place this layer relative to the component's content.
    pub fn content_side(self) -> ContentSide {
        match self {
            Self::Underlay | Self::Surface | Self::Border => ContentSide::BeforeContent,
            Self::Overlay | Self::FocusCue => ContentSide::AfterContent,
        }
    }
}

/// One typed fill or stroke contributed by an appearance layer.
#[derive(Debug, Clone, PartialEq)]
pub enum AppearancePrimitive {
    /// Fill primitive used as the main surface or underlay.
    Surface(AppearanceSurface),

    /// Stroke primitive used as a border, overlay or focus cue.
    Stroke(AppearanceStroke),
}

/// Role and primitive for one layer around component-owned content.
#[derive(Debug, Clone, PartialEq)]
pub struct AppearanceLayer {
    /// Position and purpose of the layer in composition.
    pub role: AppearanceRole,

    /// Fill or stroke carried by the layer.
    pub primitive: AppearancePrimitive,
}

/// Owned semantic values and request provenance for a resolved appearance.
///
/// The consumer admits material, clipping and resources separately before
/// publication.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedButtonAppearance {
    request:           AppearanceRequest,
    metrics:           ButtonAppearanceMetrics,
    paint_case:        ButtonPaintCase,
    paint_values:      ButtonPaintValues,
    radius:            f32,
    content_color:     Color,
    composition:       Vec<AppearanceLayer>,
    optional_absences: Vec<AppearanceRole>,
    coverage:          AppearanceCoverage,
}

impl ResolvedButtonAppearance {
    /// Borrow the exact request and its fact provenance.
    pub fn request(&self) -> &AppearanceRequest {
        &self.request
    }

    /// Borrow the resolved metrics, including any explicit padding override.
    pub fn metrics(&self) -> &ButtonAppearanceMetrics {
        &self.metrics
    }

    /// Return the paint case chosen from the request's interaction and selection facts.
    pub fn paint_case(&self) -> ButtonPaintCase {
        self.paint_case
    }

    /// Borrow the values for the chosen paint case.
    pub fn paint_values(&self) -> &ComponentPaintValues {
        &self.paint_values
    }

    /// Return the corner radius for the chosen paint case.
    pub fn radius(&self) -> f32 {
        self.radius
    }

    /// Return the content color for the chosen paint case.
    pub fn content_color(&self) -> Color {
        self.content_color
    }

    /// Borrow the included layers in paint order around component-owned content.
    pub fn composition(&self) -> &[AppearanceLayer] {
        &self.composition
    }

    /// Borrow the optional underlay, border and overlay roles omitted from composition.
    pub fn optional_absences(&self) -> &[AppearanceRole] {
        &self.optional_absences
    }

    /// Return the primary or fallback provenance of the resolved values.
    pub fn coverage(&self) -> AppearanceCoverage {
        self.coverage
    }

    /// Return [`AppearanceAdmission::PendingCapabilityAdmission`].
    pub fn admission(&self) -> AppearanceAdmission {
        AppearanceAdmission::PendingCapabilityAdmission
    }
}

/// Unresolved value request with its preserved provenance and failure.
#[derive(Debug, Clone, PartialEq)]
pub struct UnresolvedAppearance {
    /// Exact request that could not be resolved.
    pub request: AppearanceRequest,

    /// Problem that prevented semantic resolution.
    pub problem: AppearanceProblem,

    /// Preserves why a specifically approved fallback was attempted.
    pub primary_problem: Option<AppearanceProblem>,
}

/// Result of resolving one appearance request to semantic values.
#[derive(Debug, Clone, PartialEq)]
pub enum AppearanceValueResolution {
    /// Complete semantic values awaiting capability admission.
    Resolved(ResolvedButtonAppearance),

    /// The exact request and the reason it could not be resolved.
    Unresolved(UnresolvedAppearance),
}

/// Complete batch of resolved requests in input order.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedAppearanceValues {
    configuration: AppearanceConfigurationId,
    values:        Vec<ResolvedButtonAppearance>,
}

impl PreparedAppearanceValues {
    /// Return the identity of the configuration that prepared the batch.
    pub fn configuration(&self) -> AppearanceConfigurationId {
        self.configuration
    }

    /// Borrow the resolved values in the same order as the input requests.
    pub fn values(&self) -> &[ResolvedButtonAppearance] {
        &self.values
    }

    /// Return [`AppearanceAdmission::PendingCapabilityAdmission`] for the batch.
    pub fn admission(&self) -> AppearanceAdmission {
        AppearanceAdmission::PendingCapabilityAdmission
    }
}

/// Why preparation returned no resolved batch.
#[derive(Debug, Clone, PartialEq)]
pub enum AppearancePreparationFailure {
    /// The batch was empty or larger than [`MAX_PREPARED_APPEARANCE_REQUESTS`].
    DeclarationLimit,

    /// The first request that could not be resolved.
    Unresolved {
        /// Zero-based index of the failed request in the supplied batch.
        request_index: usize,

        /// The unresolved request and failure details.
        failure: UnresolvedAppearance,
    },
}

/// Failure to prepare an exact style from its declared values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnresolvedButtonStyle {
    /// Problem that stopped style preparation.
    pub problem: AppearanceProblem,

    /// Primary failure retained when an approved fallback also failed.
    pub primary_problem: Option<AppearanceProblem>,
}

/// Complete immutable style inputs, before interaction projection. Layout may
/// consume only `metrics`; this value contains no framework interaction facts.
/// Preparation does not admit a material to a renderer or publish a widget.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedButtonStyle {
    contract: ButtonAppearanceContract,
    prepared: PreparedStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PartProfile {
    Button,
    ComponentBody,
    Decorative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PartRule {
    selection_owner: Option<ProductAppearanceOwner>,
    profile:         PartProfile,
}

impl PartRule {
    fn button(contract: &ButtonAppearanceContract) -> Self {
        Self {
            selection_owner: contract.selection_owner,
            profile:         PartProfile::Button,
        }
    }

    fn validate_input(self, input: AppearanceResolutionInput) -> Result<(), AppearanceProblem> {
        validate_selection(self.selection_owner, input.selection)?;
        if input.framework.keyboard_captured {
            return Err(if self.profile == PartProfile::Button {
                AppearanceProblem::ButtonCannotCaptureKeyboard
            } else {
                AppearanceProblem::ComponentCannotCaptureKeyboard
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
struct PreparedStyle {
    configuration: AppearanceConfigurationId,
    rule:          PartRule,
    selector:      AppearanceSelector,
    instance:      ButtonInstanceAppearance,
    fallback:      AppearanceFallbackPolicy,
    values:        ButtonAppearanceValues,
    metrics:       ButtonAppearanceMetrics,
    coverage:      AppearanceCoverage,
}

impl PreparedButtonStyle {
    pub(crate) fn visual(&self, paint_case: ButtonPaintCase, focus_cue: bool) -> Result<ButtonVisualValues, AppearanceProblem> {
        resolve_button_visual(&self.prepared.values, paint_case, focus_cue && self.prepared.rule.profile != PartProfile::Decorative)
    }

    /// Return the prepared metrics before the consuming Button's instance override.
    pub fn metrics(&self) -> ButtonAppearanceMetrics {
        self.prepared.metrics
    }

    pub(crate) fn with_instance(mut self, instance: ButtonInstanceAppearance) -> Result<Self, AppearanceProblem> {
        self.prepared.metrics = validate_values(self.prepared.rule, &self.prepared.values, instance)?;
        self.prepared.instance = instance;
        Ok(self)
    }

    /// Iterate over owned copies of every declared paint case, including inactive cases.
    ///
    /// The Button paint consumer uses these values for bounded material admission.
    pub fn paint_values(&self) -> impl Iterator<Item = ButtonPaintValues> + '_ {
        self.prepared.paint_values()
    }

    /// Check the optional selection fact against the Button's declared owner.
    ///
    /// Returns an [`AppearanceProblem`] for unexpected, missing or wrong-owner facts.
    pub fn validate_selection(&self, selection: Option<ProductSelectionFact>) -> Result<(), AppearanceProblem> {
        validate_selection(self.prepared.rule.selection_owner, selection)
    }

    /// Apply current framework, Button and product facts to this prepared style.
    ///
    /// Input qualification precedes paint-case and focus-cue selection. The outcome
    /// retains the request, and resolved values still await capability admission.
    pub fn resolve(&self, input: AppearanceResolutionInput) -> AppearanceValueResolution {
        self.prepared.resolve(input)
    }
}

impl PreparedStyle {
    fn paint_values(&self) -> impl Iterator<Item = ButtonPaintValues> + '_ {
        [
            self.values.resting.as_ref(),
            self.values.hovered.as_ref(),
            self.values.pressed.as_ref(),
            self.values.disabled.as_ref(),
            self.values.selected.as_ref(),
        ]
        .into_iter()
        .flatten()
        .cloned()
    }

    fn resolve(&self, input: AppearanceResolutionInput) -> AppearanceValueResolution {
        let request = AppearanceRequest {
            configuration: self.configuration,
            selector: self.selector.clone(),
            input,
            instance: self.instance,
            fallback: self.fallback,
        };
        let result = self
            .rule
            .validate_input(input)
            .and_then(|()| resolve_values(self.rule, &self.values, &request, self.coverage));
        match result {
            Ok(value) => AppearanceValueResolution::Resolved(value),
            Err(problem) => AppearanceValueResolution::Unresolved(UnresolvedAppearance {
                request,
                problem,
                primary_problem: None,
            }),
        }
    }
}

/// Owned, immutable programmatic configuration. No registry, lookup callbacks,
/// publication state, resource access or fallback guessing exists here.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonAppearanceConfiguration {
    id:          AppearanceConfigurationId,
    contract:    ButtonAppearanceContract,
    definitions: Vec<ButtonAppearanceDefinition>,
    fallbacks:   Vec<ButtonAppearanceFallback>,
}

impl ButtonAppearanceConfiguration {
    /// Store the supplied identity, contract and sorted appearance declarations.
    ///
    /// # Errors
    ///
    /// Rejects an oversized definition or fallback set, out-of-contract selectors,
    /// repeated definitions and duplicate fallback identities for the same selector.
    /// Value completeness is checked when a definition or fallback is used.
    pub fn new(
        id: AppearanceConfigurationId,
        contract: ButtonAppearanceContract,
        definitions: Vec<ButtonAppearanceDefinition>,
        fallbacks: Vec<ButtonAppearanceFallback>,
    ) -> Result<Self, AppearanceProblem> {
        let (definitions, fallbacks) = freeze_definitions(definitions, fallbacks, |selector| validate_selector(&contract, selector))?;
        Ok(Self {
            id,
            contract,
            definitions,
            fallbacks,
        })
    }

    /// Return the configuration identity supplied at construction.
    pub fn id(&self) -> AppearanceConfigurationId {
        self.id
    }

    /// Borrow the contract used to qualify Button requests.
    pub fn contract(&self) -> &ButtonAppearanceContract {
        &self.contract
    }

    /// Prepare a declared style before applying the Button's explicit instance padding.
    ///
    /// Returns an [`UnresolvedButtonStyle`] if the selector or its values cannot be
    /// prepared under the supplied fallback policy.
    pub fn prepare_style(&self, selector: AppearanceSelector, fallback: AppearanceFallbackPolicy) -> Result<PreparedButtonStyle, UnresolvedButtonStyle> {
        self.prepare_style_with_instance(selector, ButtonInstanceAppearance::default(), fallback)
    }

    fn prepare_style_with_instance(
        &self,
        selector: AppearanceSelector,
        instance: ButtonInstanceAppearance,
        fallback: AppearanceFallbackPolicy,
    ) -> Result<PreparedButtonStyle, UnresolvedButtonStyle> {
        let failure = |problem| UnresolvedButtonStyle {
            problem,
            primary_problem: None,
        };
        validate_selector(&self.contract, &selector).map_err(failure)?;
        Ok(PreparedButtonStyle {
            contract: self.contract.clone(),
            prepared: prepare_style_values(self.id, PartRule::button(&self.contract), &self.definitions, &self.fallbacks, selector, instance, fallback)?,
        })
    }

    /// Resolve one exact request and preserve its provenance in either outcome.
    ///
    /// The request's configuration, selector, facts and padding are checked before
    /// preparing values or considering a fallback. Resolution leaves resource and
    /// renderer capability admission to the consumer.
    pub fn resolve(&self, request: &AppearanceRequest) -> AppearanceValueResolution {
        let unresolved = |problem, primary_problem| {
            AppearanceValueResolution::Unresolved(UnresolvedAppearance {
                request: request.clone(),
                problem,
                primary_problem,
            })
        };
        if let Err(problem) = self.validate_request(request) {
            return unresolved(problem, None);
        }
        match self.prepare_style_with_instance(request.selector.clone(), request.instance, request.fallback) {
            Ok(style) => style.resolve(request.input),
            Err(failure) => unresolved(failure.problem, failure.primary_problem),
        }
    }

    /// Prepare a bounded batch of exact used requests in input order.
    ///
    /// # Errors
    ///
    /// Rejects an empty or oversized batch. The first unresolved request is
    /// reported by its zero-based index, with no partially prepared values.
    /// Successful preparation leaves runtime admission pending.
    pub fn prepare(&self, requests: &[AppearanceRequest]) -> Result<PreparedAppearanceValues, AppearancePreparationFailure> {
        if !valid_preparation_count(requests.len()) {
            return Err(AppearancePreparationFailure::DeclarationLimit);
        }

        let mut values = Vec::with_capacity(requests.len());
        for (request_index, request) in requests.iter().enumerate() {
            match self.resolve(request) {
                AppearanceValueResolution::Resolved(value) => values.push(value),
                AppearanceValueResolution::Unresolved(failure) => {
                    return Err(AppearancePreparationFailure::Unresolved { request_index, failure });
                }
            }
        }

        Ok(PreparedAppearanceValues {
            configuration: self.id,
            values,
        })
    }

    fn validate_request(&self, request: &AppearanceRequest) -> Result<(), AppearanceProblem> {
        if request.configuration != self.id {
            return Err(AppearanceProblem::ConfigurationMismatch);
        }
        validate_selector(&self.contract, &request.selector)?;
        PartRule::button(&self.contract).validate_input(request.input)?;
        if let Some(padding) = request.instance.padding {
            if !valid_padding(padding) {
                return Err(AppearanceProblem::Invalid(InvalidAppearanceValue::Metrics));
            }
        }
        Ok(())
    }
}

fn freeze_definitions(
    mut definitions: Vec<ButtonAppearanceDefinition>,
    mut fallbacks: Vec<ButtonAppearanceFallback>,
    validate: impl Fn(&AppearanceSelector) -> Result<(), AppearanceProblem>,
) -> Result<(Vec<ButtonAppearanceDefinition>, Vec<ButtonAppearanceFallback>), AppearanceProblem> {
    if definitions.len() > MAX_APPEARANCE_SELECTORS || fallbacks.len() > MAX_APPEARANCE_SELECTORS {
        return Err(AppearanceProblem::DeclarationLimit);
    }

    for selector in definitions.iter().map(|d| &d.selector).chain(fallbacks.iter().map(|f| &f.selector)) {
        validate(selector)?;
    }

    definitions.sort_by(|a, b| a.selector.cmp(&b.selector));
    fallbacks.sort_by(|a, b| (&a.selector, a.id).cmp(&(&b.selector, b.id)));
    if definitions.windows(2).any(|pair| pair[0].selector == pair[1].selector) {
        return Err(AppearanceProblem::DuplicateSelector);
    }

    if fallbacks
        .windows(2)
        .any(|pair| pair[0].selector == pair[1].selector && pair[0].id == pair[1].id)
    {
        return Err(AppearanceProblem::DuplicateFallback);
    }

    Ok((definitions, fallbacks))
}

fn prepare_style_values(
    configuration: AppearanceConfigurationId,
    rule: PartRule,
    definitions: &[ButtonAppearanceDefinition],
    fallbacks: &[ButtonAppearanceFallback],
    selector: AppearanceSelector,
    instance: ButtonInstanceAppearance,
    fallback: AppearanceFallbackPolicy,
) -> Result<PreparedStyle, UnresolvedButtonStyle> {
    let failure = |problem| UnresolvedButtonStyle {
        problem,
        primary_problem: None,
    };
    if instance.padding.is_some_and(|padding| !valid_padding(padding)) {
        return Err(failure(AppearanceProblem::Invalid(InvalidAppearanceValue::Metrics)));
    }

    let definition = definitions.iter().find(|definition| definition.selector == selector);
    if let Some(definition) = definition {
        validate_declared_roles(rule, &definition.values).map_err(failure)?;
    }
    let primary = definition
        .ok_or(AppearanceProblem::Missing(MissingAppearanceValue::Definition))
        .and_then(|definition| validate_values(rule, &definition.values, instance).map(|metrics| (&definition.values, metrics)));

    let (values, metrics, coverage) = match primary {
        Ok((values, metrics)) => (values, metrics, AppearanceCoverage::Explicit),
        Err(primary_problem) => {
            let AppearanceFallbackPolicy::Approve(id) = fallback else {
                return Err(failure(primary_problem));
            };
            let fallback_failure = |problem| UnresolvedButtonStyle {
                problem,
                primary_problem: Some(primary_problem),
            };
            let declared = fallbacks
                .iter()
                .find(|value| value.selector == selector && value.id == id)
                .ok_or_else(|| fallback_failure(AppearanceProblem::FallbackNotDeclared))?;
            validate_declared_roles(rule, &declared.values).map_err(fallback_failure)?;
            let metrics = validate_values(rule, &declared.values, instance).map_err(fallback_failure)?;
            (&declared.values, metrics, AppearanceCoverage::Fallback { id, primary_problem })
        }
    };

    Ok(PreparedStyle {
        configuration,
        rule,
        selector,
        instance,
        fallback,
        values: values.clone(),
        metrics,
        coverage,
    })
}

fn valid_preparation_count(count: usize) -> bool {
    (1..=MAX_PREPARED_APPEARANCE_REQUESTS).contains(&count)
}

fn validate_declared_roles(rule: PartRule, values: &ButtonAppearanceValues) -> Result<(), AppearanceProblem> {
    // Button's established validation/fallback order remains its original profile.
    if rule.profile != PartProfile::Button {
        if rule.profile == PartProfile::Decorative && values.focus.is_some() {
            return Err(AppearanceProblem::DecorativeFocusCue);
        }
        if rule.selection_owner.is_none() && values.selected.is_some() {
            return Err(AppearanceProblem::UndeclaredSelection);
        }
    }
    Ok(())
}

fn validate_selection(selection_owner: Option<ProductAppearanceOwner>, selection: Option<ProductSelectionFact>) -> Result<(), AppearanceProblem> {
    match (selection_owner, selection) {
        (None, Some(_)) => Err(AppearanceProblem::UndeclaredSelection),
        (Some(_), None) => Err(AppearanceProblem::MissingSelectionFact),
        (Some(owner), Some(fact)) if owner != fact.owner => Err(AppearanceProblem::WrongSelectionOwner),
        _ => Ok(()),
    }
}

fn validate_selector(contract: &ButtonAppearanceContract, selector: &AppearanceSelector) -> Result<(), AppearanceProblem> {
    if selector.address != AppearanceAddress::BUTTON_BODY {
        return Err(AppearanceProblem::UnknownAddress);
    }

    if contract.selectors.binary_search(selector).is_err() {
        return Err(AppearanceProblem::UndeclaredSelector);
    }
    Ok(())
}

fn validate_values(rule: PartRule, values: &ButtonAppearanceValues, instance: ButtonInstanceAppearance) -> Result<ButtonAppearanceMetrics, AppearanceProblem> {
    let missing = |value| AppearanceProblem::Missing(value);
    let invalid = |value| AppearanceProblem::Invalid(value);
    let mut metrics = values.metrics.ok_or(missing(MissingAppearanceValue::Metrics))?;
    if !valid_padding(metrics.padding) {
        return Err(invalid(InvalidAppearanceValue::Metrics));
    }

    let cases = [
        (ButtonPaintCase::Resting, values.resting.as_ref()),
        (ButtonPaintCase::Hovered, values.hovered.as_ref()),
        (ButtonPaintCase::Pressed, values.pressed.as_ref()),
        (ButtonPaintCase::Disabled, values.disabled.as_ref()),
    ];
    for (case, paint) in cases {
        validate_paint(paint.ok_or(missing(MissingAppearanceValue::Paint(case)))?)?;
    }

    match (rule.selection_owner, values.selected.as_ref()) {
        (Some(_), Some(paint)) => validate_paint(paint)?,
        (Some(_), None) => {
            return Err(missing(MissingAppearanceValue::Paint(ButtonPaintCase::Selected)));
        }
        (None, Some(_)) => return Err(AppearanceProblem::UndeclaredSelection),
        (None, None) => {}
    }

    match (rule.profile, values.focus) {
        (PartProfile::Decorative, None) => {}
        (PartProfile::Decorative, Some(_)) => return Err(AppearanceProblem::DecorativeFocusCue),
        (_, Some(focus)) if valid_stroke(focus) && focus.color.a > 0.0 => {}
        (_, Some(_)) => return Err(invalid(InvalidAppearanceValue::FocusCue)),
        (_, None) => return Err(missing(MissingAppearanceValue::FocusCue)),
    }

    if let Some(padding) = instance.padding {
        if !valid_padding(padding) {
            return Err(invalid(InvalidAppearanceValue::Metrics));
        }
        metrics.padding = padding;
    }

    Ok(metrics)
}

fn resolve_values(
    rule: PartRule,
    values: &ButtonAppearanceValues,
    request: &AppearanceRequest,
    coverage: AppearanceCoverage,
) -> Result<ResolvedButtonAppearance, AppearanceProblem> {
    let metrics = validate_values(rule, values, request.instance)?;

    // Property precedence chooses paint values only; no fact is collapsed or
    // consumed. Framework cue eligibility remains independent of focus truth.
    let paint_case = component_paint_case(
        request.input.button.enabled,
        request.input.button.pressed,
        request.input.button.hovered,
        request.input.selection.is_some_and(|fact| fact.selected),
    );

    let framework = request.input.framework;
    let modality_allows_cue = request.input.focus_cue_modality == FocusCueModality::Default || framework.keyboard_focus_cue || framework.keyboard_captured;
    let focus_cue = framework.focus_cue_visible() && modality_allows_cue && rule.profile != PartProfile::Decorative;
    let visual = resolve_button_visual(values, paint_case, focus_cue)?;

    Ok(ResolvedButtonAppearance {
        request: request.clone(),
        metrics,
        paint_case,
        radius: visual.paint_values.radius,
        content_color: visual.paint_values.content_color,
        paint_values: visual.paint_values,
        composition: visual.composition,
        optional_absences: visual.optional_absences,
        coverage,
    })
}

/// Pure material output; it carries no framework facts, request or interaction authority.
pub(crate) struct ButtonVisualValues {
    pub(crate) paint_values:      ButtonPaintValues,
    pub(crate) composition:       Vec<AppearanceLayer>,
    pub(crate) optional_absences: Vec<AppearanceRole>,
}

fn resolve_button_visual(values: &ButtonAppearanceValues, paint_case: ButtonPaintCase, focus_cue: bool) -> Result<ButtonVisualValues, AppearanceProblem> {
    let missing = |value| AppearanceProblem::Missing(value);
    let paint = match paint_case {
        ButtonPaintCase::Disabled => values.disabled.as_ref(),
        ButtonPaintCase::Pressed => values.pressed.as_ref(),
        ButtonPaintCase::Hovered => values.hovered.as_ref(),
        ButtonPaintCase::Selected => values.selected.as_ref(),
        ButtonPaintCase::Resting => values.resting.as_ref(),
    };
    let paint = paint.ok_or(missing(MissingAppearanceValue::Paint(paint_case)))?;

    let mut composition = Vec::with_capacity(MAX_BUTTON_COMPOSITION_LAYERS);
    let mut optional_absences = Vec::with_capacity(3);
    let mut optional = |role, primitive| {
        if let Some(primitive) = primitive {
            composition.push(AppearanceLayer { role, primitive });
        } else {
            optional_absences.push(role);
        }
    };
    optional(AppearanceRole::Underlay, paint.underlay.clone().map(AppearancePrimitive::Surface));
    composition.push(AppearanceLayer {
        role:      AppearanceRole::Surface,
        primitive: AppearancePrimitive::Surface(paint.surface.clone()),
    });
    for (role, stroke) in [(AppearanceRole::Border, paint.border), (AppearanceRole::Overlay, paint.overlay)] {
        if let Some(stroke) = stroke {
            composition.push(AppearanceLayer {
                role,
                primitive: AppearancePrimitive::Stroke(stroke),
            });
        } else {
            optional_absences.push(role);
        }
    }

    if focus_cue {
        composition.push(AppearanceLayer {
            role:      AppearanceRole::FocusCue,
            primitive: AppearancePrimitive::Stroke(values.focus.ok_or(missing(MissingAppearanceValue::FocusCue))?),
        });
    }

    Ok(ButtonVisualValues {
        paint_values: paint.clone(),
        composition,
        optional_absences,
    })
}

fn nonnegative(value: f32) -> bool {
    value.is_finite() && value >= 0.0
}
fn positive(value: f32) -> bool {
    value.is_finite() && value > 0.0
}
fn valid_padding(padding: Padding) -> bool {
    [padding.top, padding.right, padding.bottom, padding.left].into_iter().all(nonnegative)
        && padding.horizontal().is_finite()
        && padding.vertical().is_finite()
}
fn valid_color(color: Color) -> bool {
    [color.r, color.g, color.b, color.a]
        .into_iter()
        .all(|c| c.is_finite() && (0.0..=1.0).contains(&c))
}
fn valid_stroke(stroke: AppearanceStroke) -> bool {
    valid_color(stroke.color) && positive(stroke.width)
}
fn valid_surface(surface: &AppearanceSurface) -> bool {
    match surface {
        AppearanceSurface::Solid(color) => valid_color(*color),
        AppearanceSurface::Gradient(_) => true,
        AppearanceSurface::NinePatch(_) => true,
        AppearanceSurface::Image(image) => {
            let uv = image.uv_rect;
            valid_color(image.tint)
                && nonnegative(uv.x)
                && nonnegative(uv.y)
                && positive(uv.width)
                && positive(uv.height)
                && uv.x + uv.width <= 1.0
                && uv.y + uv.height <= 1.0
        }
    }
}
fn validate_paint(paint: &ButtonPaintValues) -> Result<(), AppearanceProblem> {
    let invalid = |value| AppearanceProblem::Invalid(value);
    if !valid_surface(&paint.surface) || paint.underlay.as_ref().is_some_and(|v| !valid_surface(v)) {
        return Err(invalid(InvalidAppearanceValue::Surface));
    }

    if !nonnegative(paint.radius) {
        return Err(invalid(InvalidAppearanceValue::Radius));
    }

    if !valid_color(paint.content_color) {
        return Err(invalid(InvalidAppearanceValue::ContentColor));
    }

    if [paint.border, paint.overlay].into_iter().flatten().any(|s| !valid_stroke(s)) {
        return Err(invalid(InvalidAppearanceValue::Stroke));
    }

    Ok(())
}
