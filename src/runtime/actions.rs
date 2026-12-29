//! Action identities, shortcut values and the canonical definition registry.
//! Typed requests and operations are exposed alongside the existing legacy descriptor
//! path. Construction, registration, effective input matching and qualified execution
//! remain separate responsibilities; see [`ActionRegistry`] and [`AppAction`].

use crate::{
    core::event::{KeyCode, Modifiers},
    runtime::binding_registry::{Binding, BindingLayer, BindingPriority, BindingRegistry, InputPattern},
};
use std::collections::HashMap;

mod semantic;
pub use semantic::*;

/// Stable raw identifier used to index action definitions and bindings.
/// The numeric value is stored unchanged; constructing an ID neither registers an
/// operation nor admits execution. Reserved engine-range classification is provided
/// by [`Self::is_engine_action`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct ActionId(
    /// Raw assigned identifier; construction performs no range or registration validation.
    pub u64,
);

impl ActionId {
    // -- Spatial navigation (SPEC-HAL-176 §6) --
    /// Reserved engine identity for leftward focus navigation.
    pub const FOCUS_LEFT: Self = Self(100);

    /// Reserved engine identity for rightward focus navigation.
    pub const FOCUS_RIGHT: Self = Self(101);

    /// Reserved engine identity for upward focus navigation.
    pub const FOCUS_UP: Self = Self(102);

    /// Reserved engine identity for downward focus navigation.
    pub const FOCUS_DOWN: Self = Self(103);

    // -- Structural navigation (SPEC-HAL-126) --
    /// Reserved engine identity for forward structural focus navigation.
    pub const FOCUS_NEXT: Self = Self(110);

    /// Reserved engine identity for backward structural focus navigation.
    pub const FOCUS_PREV: Self = Self(111);

    // -- Mode transitions (SPEC-HAL-176 §5) --
    /// Reserved engine identity for entering the focused widget's interaction mode.
    pub const ENTER_WIDGET: Self = Self(120);

    /// Reserved engine identity for releasing the current keyboard Capture.
    pub const RELEASE_CAPTURE: Self = Self(121);

    /// Reserved engine identity for leaving the current focus scope.
    pub const EXIT_SCOPE: Self = Self(122);

    // -- Activation (SPEC-HAL-176 §5.4) --
    /// Reserved engine identity for activating the qualified focused target.
    pub const ACTIVATE: Self = Self(130);

    // -- Plot actions (SPEC-HAL-297) --
    // Range 2000-2099 reserved for Plot/Chart tools.
    // 2000-2009: Tool activation
    /// Existing plot consumer identity for choosing the pointer tool.
    pub const PLOT_TOOL_POINTER: Self = Self(2000);

    /// Existing plot consumer identity for choosing the measurement tool.
    pub const PLOT_TOOL_MEASURE: Self = Self(2001);

    /// Existing plot consumer identity for choosing the horizontal-line tool.
    pub const PLOT_TOOL_HLINE: Self = Self(2002);

    /// Existing plot consumer identity for choosing the rectangle tool.
    pub const PLOT_TOOL_RECT: Self = Self(2003);

    /// Existing plot consumer identity for choosing the trend-line tool.
    pub const PLOT_TOOL_TRENDLINE: Self = Self(2004);

    /// Existing plot consumer identity for choosing the Fibonacci tool.
    pub const PLOT_TOOL_FIBONACCI: Self = Self(2005);

    // 2010-2019: Plot navigation/view actions
    /// Existing plot consumer identity for clearing its active tool or selection.
    pub const PLOT_CLEAR: Self = Self(2010);

    /// Existing plot consumer identity for resetting its view.
    pub const PLOT_RESET_VIEW: Self = Self(2011);

    /// Existing plot consumer identity for zooming in.
    pub const PLOT_ZOOM_IN: Self = Self(2012);

    /// Existing plot consumer identity for zooming out.
    pub const PLOT_ZOOM_OUT: Self = Self(2013);

    /// Existing plot consumer identity for toggling its toolbar.
    pub const PLOT_TOGGLE_TOOLBAR: Self = Self(2014);
    // 2020-2049: Reserved for consumer-defined tool actions.

    // -- Node flow editor actions (SPEC-HAL-294 §7) --
    // Range 2200-2299 reserved for node graph / node flow editor actions.
    /// Existing node-flow consumer identity for deleting selected items.
    pub const NODE_FLOW_DELETE_SELECTED: Self = Self(2200);

    /// Existing node-flow consumer identity for selecting all items.
    pub const NODE_FLOW_SELECT_ALL: Self = Self(2201);

    /// Existing node-flow consumer identity for duplicating selected items.
    pub const NODE_FLOW_DUPLICATE_SELECTED: Self = Self(2202);

    /// Existing node-flow consumer identity for copying selected items.
    pub const NODE_FLOW_COPY_SELECTED: Self = Self(2203);

    /// Existing node-flow consumer identity for pasting items.
    pub const NODE_FLOW_PASTE: Self = Self(2204);

    /// Existing node-flow consumer identity for cutting selected items.
    pub const NODE_FLOW_CUT_SELECTED: Self = Self(2205);

    /// Existing node-flow consumer identity for undo.
    pub const NODE_FLOW_UNDO: Self = Self(2206);

    /// Existing node-flow consumer identity for redo.
    pub const NODE_FLOW_REDO: Self = Self(2207);

    /// Existing node-flow consumer identity for opening search.
    pub const NODE_FLOW_OPEN_SEARCH: Self = Self(2208);

    /// Existing node-flow consumer identity for cancelling its current interaction.
    pub const NODE_FLOW_CANCEL: Self = Self(2209);

    /// Existing node-flow consumer identity for fitting its view to content.
    pub const NODE_FLOW_ZOOM_TO_FIT: Self = Self(2210);

    /// Existing node-flow consumer identity for resetting its view.
    pub const NODE_FLOW_RESET_VIEW: Self = Self(2211);

    /// Existing node-flow consumer identity for zooming in.
    pub const NODE_FLOW_ZOOM_IN: Self = Self(2212);

    /// Existing node-flow consumer identity for zooming out.
    pub const NODE_FLOW_ZOOM_OUT: Self = Self(2213);

    /// Existing node-flow consumer identity for a leftward nudge.
    pub const NODE_FLOW_NUDGE_LEFT: Self = Self(2220);

    /// Existing node-flow consumer identity for a rightward nudge.
    pub const NODE_FLOW_NUDGE_RIGHT: Self = Self(2221);

    /// Existing node-flow consumer identity for an upward nudge.
    pub const NODE_FLOW_NUDGE_UP: Self = Self(2222);

    /// Existing node-flow consumer identity for a downward nudge.
    pub const NODE_FLOW_NUDGE_DOWN: Self = Self(2223);

    /// Existing node-flow consumer identity for its fast leftward nudge.
    pub const NODE_FLOW_NUDGE_LEFT_FAST: Self = Self(2224);

    /// Existing node-flow consumer identity for its fast rightward nudge.
    pub const NODE_FLOW_NUDGE_RIGHT_FAST: Self = Self(2225);

    /// Existing node-flow consumer identity for its fast upward nudge.
    pub const NODE_FLOW_NUDGE_UP_FAST: Self = Self(2226);

    /// Existing node-flow consumer identity for its fast downward nudge.
    pub const NODE_FLOW_NUDGE_DOWN_FAST: Self = Self(2227);

    /// Tests the reserved numeric interval `100..200`.
    /// This is a range check, not a check that a particular engine action is implemented
    /// or currently admissible. It does not consult the registry.
    pub fn is_engine_action(self) -> bool {
        self.0 >= 100 && self.0 < 200
    }

    /// Recognizes the existing navigation IDs `100..=103` and `110..=111`.
    /// The event router uses this classification for its existing widget-first text-input
    /// path; this query itself neither moves focus nor dispatches an action.
    pub fn is_spatial_navigation(self) -> bool {
        matches!(self.0, 100..=103 | 110..=111)
    }
}

/// Legacy application handler function receiving the supplied mutable app context.
/// This function-pointer compatibility path is distinct from typed [`AppAction`]
/// evaluation and execution. Merely storing a pointer does not invoke it.
pub type ActionHandler = fn(&mut crate::core::app::AppContext);

/// Raw logical or physical key identity plus four exact modifier requirements.
/// Constructors store a shortcut value; registration, effective binding precedence
/// and input admission remain separate. Physical response recording has its own
/// observed-input admission through [`Self::from_physical_response`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    /// Logical or physical key identity compared by the existing binding-key matcher.
    pub key: crate::core::event::BindingKey,

    /// Whether Control must be held; `false` requires Control to be absent.
    pub ctrl: bool,

    /// Whether Alt must be held; `false` requires Alt to be absent.
    pub alt: bool,

    /// Whether Shift must be held; `false` requires Shift to be absent.
    pub shift: bool,

    /// Whether Meta must be held; `false` requires Meta to be absent.
    pub meta: bool,
}

impl Shortcut {
    /// Records a physical shortcut only from an admitted observed key response.
    /// The existing support check requires an initial non-repeated Down with a known
    /// non-modifier physical identity and no applicable reservation. Its typed refusal
    /// propagates; success neither registers a binding nor promises future OS delivery.
    pub fn from_physical_response(
        observation: Option<&crate::core::event::KeyEvent>,
        reservation: Option<crate::core::event::KeyboardKeyReservation>,
    ) -> Result<Self, crate::core::event::PhysicalBindingUnavailable> {
        crate::core::event::physical_binding_support(observation, reservation)?;
        let key = observation.expect("physical response admission requires an observation");
        Self::from_physical_key_and_modifiers(key.physical_key, key.modifiers).map_err(|_| crate::core::event::PhysicalBindingUnavailable::UnknownPhysicalKey)
    }

    /// Stores a known physical key and copies all supplied modifier flags.
    /// Returns `UnknownPhysicalKey` only for `PhysicalKeyCode::Unknown`. This generic
    /// constructor does not perform observed-response or OS-reservation admission.
    pub fn from_physical_key_and_modifiers(
        key: crate::core::event::PhysicalKeyCode,
        modifiers: Modifiers,
    ) -> Result<Self, crate::core::event::UnknownPhysicalKey> {
        if key == crate::core::event::PhysicalKeyCode::Unknown {
            return Err(crate::core::event::UnknownPhysicalKey);
        }

        Ok(Self {
            key:   crate::core::event::BindingKey::Physical(key),
            ctrl:  modifiers.ctrl,
            alt:   modifiers.alt,
            shift: modifiers.shift,
            meta:  modifiers.meta,
        })
    }

    /// Compares key identity and all four modifier flags against the supplied event.
    /// This checks neither Down/Up nor repeat state and does not resolve binding priority,
    /// current context or action availability.
    pub fn matches_key_event(&self, event: &crate::core::event::KeyEvent) -> bool {
        self.key.matches(event.key_code, event.physical_key)
            && self.ctrl == event.modifiers.ctrl
            && self.alt == event.modifiers.alt
            && self.shift == event.modifiers.shift
            && self.meta == event.modifiers.meta
    }

    /// Stores a logical key with the exact supplied modifier flags.
    /// The key is not validated here, and the shortcut is not registered.
    pub fn new(key: KeyCode, ctrl: bool, alt: bool, shift: bool, meta: bool) -> Self {
        Self {
            key: key.into(),
            ctrl,
            alt,
            shift,
            meta,
        }
    }

    /// Stores a logical key with all four modifier requirements set to `false`.
    pub fn key_only(key: KeyCode) -> Self {
        Self {
            key:   key.into(),
            ctrl:  false,
            alt:   false,
            shift: false,
            meta:  false,
        }
    }

    /// Stores the supplied logical key and copies all four modifier flags.
    pub fn from_key_and_modifiers(key: KeyCode, modifiers: Modifiers) -> Self {
        Self {
            key:   key.into(),
            ctrl:  modifiers.ctrl,
            alt:   modifiers.alt,
            shift: modifiers.shift,
            meta:  modifiers.meta,
        }
    }

    /// Stores a logical key requiring Control and Shift, with Alt and Meta absent.
    pub fn ctrl_shift(key: KeyCode) -> Self {
        Self {
            key:   key.into(),
            ctrl:  true,
            alt:   false,
            shift: true,
            meta:  false,
        }
    }

    /// Stores a command shortcut selected by the compilation target.
    /// macOS builds require Meta; other targets require Control. Alt is absent and the
    /// supplied Shift requirement is preserved. This does not inspect a browser's host OS.
    ///
    /// # Examples
    ///
    /// Construct a logical shortcut for a command palette. [`Self::to_display_string`]
    /// displays the macOS Command modifier as `Meta`.
    ///
    /// ```
    /// use halcyon::core::event::{BindingKey, KeyCode};
    /// use halcyon::runtime::Shortcut;
    ///
    /// let shortcut = Shortcut::platform_command(KeyCode::Character('p'), true);
    /// let mac = cfg!(target_os = "macos");
    ///
    /// assert_eq!(shortcut.key, BindingKey::Logical(KeyCode::Character('p')));
    /// assert_eq!((shortcut.ctrl, shortcut.alt, shortcut.shift, shortcut.meta), (!mac, false, true, mac));
    ///
    /// let label = if mac { "Shift+Meta+P" } else { "Ctrl+Shift+P" };
    /// assert_eq!(shortcut.to_display_string(), label);
    /// ```
    pub fn platform_command(key: KeyCode, shift: bool) -> Self {
        #[cfg(target_os = "macos")]
        {
            Self {
                key: key.into(),
                ctrl: false,
                alt: false,
                shift,
                meta: true, // Cmd on macOS
            }
        }

        #[cfg(not(target_os = "macos"))]
        {
            Self {
                key: key.into(),
                ctrl: true,
                alt: false,
                shift,
                meta: false,
            }
        }
    }

    /// Builds owned display text in Control, Alt, Shift, Meta, key order.
    /// Logical characters use Unicode uppercase, which may expand a character. Physical
    /// keys use a `Physical:` prefix and their debug identity. This display format is not
    /// the binding configuration's serialization or parsing contract.
    pub fn to_display_string(&self) -> String {
        let mut result = String::new();

        if self.ctrl {
            result.push_str("Ctrl+");
        }

        if self.alt {
            result.push_str("Alt+");
        }

        if self.shift {
            result.push_str("Shift+");
        }

        if self.meta {
            result.push_str("Meta+");
        }

        let key = match self.key {
            crate::core::event::BindingKey::Logical(key) => key,
            crate::core::event::BindingKey::Physical(key) => {
                result.push_str(&format!("Physical:{key:?}"));
                return result;
            }
        };

        match key {
            KeyCode::Character(c) => {
                for uc in c.to_uppercase() {
                    result.push(uc);
                }
            }
            KeyCode::Enter => result.push_str("Enter"),
            KeyCode::Space => result.push_str("Space"),
            KeyCode::Tab => result.push_str("Tab"),
            KeyCode::Backspace => result.push_str("Backspace"),
            KeyCode::Delete => result.push_str("Delete"),
            KeyCode::Escape => result.push_str("Escape"),
            KeyCode::Left => result.push_str("Left"),
            KeyCode::Right => result.push_str("Right"),
            KeyCode::Up => result.push_str("Up"),
            KeyCode::Down => result.push_str("Down"),
            KeyCode::Home => result.push_str("Home"),
            KeyCode::End => result.push_str("End"),
            KeyCode::PageUp => result.push_str("PageUp"),
            KeyCode::PageDown => result.push_str("PageDown"),
            KeyCode::F1 => result.push_str("F1"),
            KeyCode::F2 => result.push_str("F2"),
            KeyCode::F3 => result.push_str("F3"),
            KeyCode::F4 => result.push_str("F4"),
            KeyCode::F5 => result.push_str("F5"),
            KeyCode::F6 => result.push_str("F6"),
            KeyCode::F7 => result.push_str("F7"),
            KeyCode::F8 => result.push_str("F8"),
            KeyCode::F9 => result.push_str("F9"),
            KeyCode::F10 => result.push_str("F10"),
            KeyCode::F11 => result.push_str("F11"),
            KeyCode::F12 => result.push_str("F12"),
            _ => result.push_str(&format!("{:?}", key)),
        }

        result
    }
}

/// Legacy descriptor scope used for metadata and scope-filtered iteration.
/// The compatibility executor accepts only non-engine Global handlers. These values
/// do not implement contextual provider resolution or authorize Screen/Widget
/// handlers to execute through [`ActionRegistry::execute`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionScope {
    /// Application-wide legacy scope; the compatibility executor additionally checks the ID.
    Global,

    /// Legacy screen-scoped metadata, available through scope-filtered iteration.
    Screen,

    /// Legacy widget-scoped metadata, available through scope-filtered iteration.
    Widget,
}

/// Legacy action descriptor with static metadata, an optional shortcut and a handler.
/// [`ActionRegistry::try_add`] validates registration compatibility and records a unit
/// definition. Typed operations use [`AppAction`] instead; constructing this record
/// does not register its shortcut or execute its handler.
pub struct Action {
    /// Assigned ID offered to the registry; the engine numeric range is refused by `try_add`.
    pub id: ActionId,

    /// Static legacy name, also used as the generated unit definition's default label.
    pub name: &'static str,

    /// Static explanatory text included in legacy search and generated definition metadata.
    pub description: &'static str,

    /// Static presentation category preserved in the generated definition.
    pub category: &'static str,

    /// Optional shortcut offered as an ordinary System/Normal binding on fresh registration.
    pub shortcut: Option<Shortcut>,

    /// Legacy metadata scope, also used by the compatibility handler eligibility check.
    pub scope: ActionScope,

    /// Legacy function pointer invoked only through an eligible existing execution path.
    pub handler: ActionHandler,
}

struct RegisteredAction {
    definition: ActionDefinition,
    legacy:     Option<Action>,
    app:        Option<std::sync::Arc<dyn AppOperation>>,
}

/// Canonical action definition index with typed operations, legacy descriptors and bindings.
/// Definitions retain first-registration order. Legacy iteration/search excludes typed-only
/// entries, and compatibility execution invokes only non-engine Global legacy handlers.
/// Typed resolution, subject qualification and execution remain with their existing owners.
pub struct ActionRegistry {
    actions:   HashMap<ActionId, RegisteredAction>,
    order:     Vec<ActionId>,
    app_order: Vec<ActionId>,
    revision:  usize,

    /// This registry's binding table, editable independently through its existing API.
    /// Changing a binding does not register an action definition or admit its execution.
    pub binding_registry: BindingRegistry,
}

impl ActionRegistry {
    pub(crate) fn definition_revision(&self) -> usize {
        self.revision
    }

    /// Constructs an empty definition index and an empty binding table.
    ///
    /// [`AppRoot::new`](crate::core::app::AppRoot::new) installs built-ins in its context's registry.
    /// For a standalone registry that needs the same defaults, call
    /// [`register_builtin_actions`](crate::runtime::register_builtin_actions) once.
    pub fn new() -> Self {
        Self {
            actions:          HashMap::new(),
            order:            Vec::new(),
            app_order:        Vec::new(),
            revision:         0,
            binding_registry: BindingRegistry::new(),
        }
    }

    /// Attempts legacy registration and discards any refusal.
    /// Use [`Self::try_add`] when the caller must observe rejection; this convenience method
    /// does not overwrite conflicting definitions or promise successful registration.
    pub fn add(&mut self, action: Action) {
        let _ = self.try_add(action);
    }

    /// Registers a legacy descriptor or accepts its exact existing duplicate.
    /// The engine numeric range and conflicting registration kinds return `InvalidRequest`.
    /// Duplicate compatibility compares all descriptor metadata, shortcut, scope and handler
    /// function identity. A fresh shortcut is added at System/Normal without a tag.
    pub fn try_add(&mut self, action: Action) -> Result<(), ActionRefusal> {
        if action.id.is_engine_action() {
            return Err(ActionRefusal::InvalidRequest);
        }

        self.add_legacy(action)
    }

    pub(super) fn add_engine_metadata(&mut self, action: Action) {
        debug_assert!(action.id.is_engine_action());
        let _ = self.add_legacy(action);
    }

    fn add_legacy(&mut self, action: Action) -> Result<(), ActionRefusal> {
        let id = action.id;

        if let Some(previous) = self.actions.get(&id) {
            return match &previous.legacy {
                Some(legacy)
                    if legacy.name == action.name
                        && legacy.description == action.description
                        && legacy.category == action.category
                        && legacy.shortcut == action.shortcut
                        && legacy.scope == action.scope
                        && std::ptr::fn_addr_eq(legacy.handler, action.handler) =>
                {
                    Ok(())
                }
                _ => Err(ActionRefusal::InvalidRequest),
            };
        }

        if let Some(shortcut) = action.shortcut {
            self.binding_registry.add(Binding {
                pattern:   InputPattern::from(&shortcut),
                action_id: id,
                layer:     BindingLayer::System,
                priority:  BindingPriority::Normal,
                tag:       None,
            });
        }

        let definition = ActionKey::unit(id).definition(action.name, action.name, action.description, action.category);

        if action.scope == ActionScope::Global && !id.is_engine_action() {
            self.app_order.push(id);
        }

        self.actions.insert(
            id,
            RegisteredAction {
                definition,
                legacy: Some(action),
                app: None,
            },
        );
        self.order.push(id);
        self.revision += 1;

        Ok(())
    }

    /// Registers a typed definition without installing an operation or binding.
    /// Invalid definitions, engine-range IDs and conflicting registrations return
    /// `InvalidRequest`. Repeating an equal non-legacy definition succeeds without
    /// reordering it or replacing an existing typed operation.
    pub fn register(&mut self, definition: ActionDefinition) -> Result<(), ActionRefusal> {
        let id = definition.id;

        if id.is_engine_action() || !definition.valid() {
            return Err(ActionRefusal::InvalidRequest);
        }

        if let Some(previous) = self.actions.get(&id) {
            return if previous.legacy.is_none() && previous.definition == definition {
                Ok(())
            } else {
                Err(ActionRefusal::InvalidRequest)
            };
        }

        self.actions.insert(
            id,
            RegisteredAction {
                definition,
                legacy: None,
                app: None,
            },
        );
        self.order.push(id);
        self.revision += 1;

        Ok(())
    }

    /// Installs a typed operation whose key, definition and payload signature agree.
    /// An equal pre-registered non-legacy definition may acquire its operation here.
    /// Repeating an equivalent operation, including its type and three callback identities,
    /// is accepted without replacement; conflicting operations return `InvalidRequest`.
    /// Registration neither evaluates nor executes the command and installs no shortcut.
    pub fn register_app_action<P>(&mut self, operation: AppAction<P>) -> Result<(), ActionRefusal>
    where
        P: Eq + serde::Serialize + serde::de::DeserializeOwned + Send + Sync + 'static,
    {
        let definition = operation.definition;

        if let Some(previous) = self.actions.get(&definition.id).and_then(|entry| entry.app.as_ref()) {
            return if previous.equivalent(&operation) { Ok(()) } else { Err(ActionRefusal::InvalidRequest) };
        }

        if definition.id != operation.key.id()
            || definition.signature_differs(operation.key)
            || self
                .actions
                .get(&definition.id)
                .is_some_and(|entry| entry.legacy.is_some() || entry.app.is_some())
        {
            return Err(ActionRefusal::InvalidRequest);
        }

        self.register(definition)?;
        self.actions.get_mut(&definition.id).unwrap().app = Some(std::sync::Arc::new(operation));
        self.app_order.push(definition.id);
        self.revision += 1;

        Ok(())
    }

    pub(crate) fn app_operation(&self, id: ActionId) -> Option<std::sync::Arc<dyn AppOperation>> {
        self.actions.get(&id)?.app.clone()
    }

    /// Borrows the canonical definition for any registered kind, or returns `None`.
    pub fn definition(&self, id: ActionId) -> Option<&ActionDefinition> {
        self.actions.get(&id).map(|registered| &registered.definition)
    }

    /// Iterates canonical definitions of all registration kinds in first-registration order.
    pub fn definitions(&self) -> impl Iterator<Item = &ActionDefinition> {
        self.order.iter().filter_map(|&id| self.definition(id))
    }

    pub(crate) fn app_action_ids(&self) -> impl Iterator<Item = ActionId> + '_ {
        self.app_order.iter().copied()
    }

    /// Borrows a registered legacy descriptor; typed-only or absent entries return `None`.
    pub fn legacy_action(&self, id: ActionId) -> Option<&Action> {
        self.actions.get(&id)?.legacy.as_ref()
    }

    pub(crate) fn app_handler(&self, id: ActionId) -> Option<ActionHandler> {
        let action = self.legacy_action(id)?;
        (!id.is_engine_action() && action.scope == ActionScope::Global).then_some(action.handler)
    }

    /// Validates and atomically replaces authored binding configuration entries.
    /// Entries naming an action require a registered non-engine ID; removal entries do not.
    /// The binding registry owns the remaining validation; ordinary registrations remain
    /// in place. Failure leaves the previous authored configuration unchanged.
    pub fn load_binding_configuration(&mut self, json: &str) -> Result<(), crate::runtime::binding_registry::BindingConfigurationError> {
        let actions = &self.actions;
        self.binding_registry
            .load_configuration_json(json, |id| !id.is_engine_action() && actions.contains_key(&id))
    }

    /// Looks up the effective action ID for this exact stored input pattern.
    /// A result proves a binding match, not handler eligibility, provider resolution or
    /// current executability. It does not register or execute anything.
    pub fn find_action_by_shortcut(&self, shortcut: &Shortcut) -> Option<ActionId> {
        self.binding_registry.lookup(&InputPattern::from(shortcut))
    }

    /// Invokes an existing non-engine Global legacy handler with the supplied context.
    /// Missing, typed-only, engine-range and other legacy scopes are silent no-ops.
    /// This compatibility method is not the typed semantic resolver or executor.
    pub fn execute(&self, id: ActionId, cx: &mut crate::core::app::AppContext) {
        if let Some(handler) = self.app_handler(id) {
            handler(cx);
        }
    }

    /// Calls the effective shortcut's eligible non-engine Global legacy handler.
    /// Returns `true` only when that handler was called; a binding alone is insufficient.
    /// The return value does not acknowledge business success or typed command execution.
    pub fn try_execute_shortcut(&self, shortcut: &Shortcut, cx: &mut crate::core::app::AppContext) -> bool {
        if let Some(handler) = self.find_action_by_shortcut(shortcut).and_then(|id| self.app_handler(id)) {
            handler(cx);
            true
        } else {
            false
        }
    }

    /// Iterates only legacy descriptors in first-registration order.
    /// Typed-only definitions and typed operations are excluded.
    pub fn all(&self) -> impl Iterator<Item = &Action> {
        self.order.iter().filter_map(|&id| self.legacy_action(id))
    }

    /// Filters legacy descriptors by their stored scope in first-registration order.
    /// Filtering is not contextual availability or execution admission.
    pub fn by_scope(&self, scope: ActionScope) -> impl Iterator<Item = &Action> {
        self.all().filter(move |a| a.scope == scope)
    }

    /// Replaces the caller's buffer with case-insensitive legacy name/description matches.
    /// Results retain registration order; an empty query returns all legacy descriptors.
    /// Lowercasing and buffer growth may allocate. Categories and typed-only definitions
    /// are not searched.
    pub fn search_basic<'a>(&'a self, query: &str, out: &mut Vec<&'a Action>) {
        out.clear();

        if query.is_empty() {
            out.extend(self.all());
            return;
        }

        let q = query.to_lowercase();

        for a in self.all() {
            let name = a.name.to_lowercase();
            let desc = a.description.to_lowercase();

            if name.starts_with(&q) || name.contains(&q) || desc.contains(&q) {
                out.push(a);
            }
        }
    }

    /// Stage 5: Fuzzy matching score for a query against text.
    ///
    /// Returns a positive score if the query matches the text, 0 otherwise.
    ///
    /// # Scoring hierarchy:
    /// - Prefix match: +300
    /// - Substring match: +150
    /// - Fuzzy (ordered character match): +10 per matched char, +1 per small gap
    ///   - Breaks if gap > 6 characters
    ///
    /// All matching is case-insensitive.
    pub(crate) fn fuzzy_score(query: &str, text: &str) -> i32 {
        if query.is_empty() {
            return 1;
        }

        let query_lower = query.to_lowercase();
        let text_lower = text.to_lowercase();

        // 1. Prefix match: +300
        if text_lower.starts_with(&query_lower) {
            return 300;
        }

        // 2. Substring match: +150
        if text_lower.contains(&query_lower) {
            return 150;
        }

        // 3. Fuzzy (ordered character match)
        let query_chars: Vec<char> = query_lower.chars().collect();
        let text_chars: Vec<char> = text_lower.chars().collect();

        let mut score = 0;
        let mut text_idx = 0;
        let mut last_match_idx = 0;

        for (query_idx, &q_char) in query_chars.iter().enumerate() {
            // Find next occurrence of query char in text
            let mut found = false;
            while text_idx < text_chars.len() {
                if text_chars[text_idx] == q_char {
                    found = true;
                    // Check gap since last match
                    if query_idx > 0 {
                        let gap = text_idx - last_match_idx - 1;
                        if gap > 6 {
                            // Gap too large, break fuzzy scoring
                            return 0;
                        }
                        score += 1; // Small gap bonus
                    }
                    score += 10; // Character match
                    last_match_idx = text_idx;
                    text_idx += 1;
                    break;
                }
                text_idx += 1;
            }

            if !found {
                // Character not found in remaining text
                return 0;
            }
        }

        score
    }

    /// Replaces the caller's buffer with positively scored legacy descriptors.
    /// Scores use twice the shared name score plus the description score. Results sort by
    /// descending total score, preserving registration order for ties. An empty query returns
    /// all legacy descriptors with score `1`; typed-only entries are not searched.
    pub fn search_fuzzy<'a>(&'a self, query: &str, out: &mut Vec<(&'a Action, i32)>) {
        out.clear();

        if query.is_empty() {
            out.extend(self.all().map(|action| (action, 1)));
            return;
        }

        for a in self.all() {
            let name_score = Self::fuzzy_score(query, a.name);
            let desc_score = Self::fuzzy_score(query, a.description);
            let total_score = (name_score * 2) + desc_score;

            if total_score > 0 {
                out.push((a, total_score));
            }
        }

        // Sort by score descending (stable sort preserves registration order for equal scores)
        out.sort_by(|a, b| b.1.cmp(&a.1));
    }

    /// Replaces the caller's buffer with legacy matches using the existing search policy.
    /// Queries shorter than two UTF-8 bytes use basic search; all others use fuzzy ranking
    /// and discard scores. Fuzzy dispatch uses a temporary ranked vector. This threshold
    /// is byte length, not Unicode character count.
    pub fn search<'a>(&'a self, query: &str, out: &mut Vec<&'a Action>) {
        if query.len() < 2 {
            self.search_basic(query, out);
        } else {
            let mut ranked: Vec<(&Action, i32)> = Vec::new();
            self.search_fuzzy(query, &mut ranked);
            out.clear();
            out.extend(ranked.iter().map(|(action, _score)| *action));
        }
    }
}

impl Default for ActionRegistry {
    /// Constructs the same empty registry as [`Self::new`], without built-in actions or bindings.
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_action_definitions_validate_typed_requests_and_registration() {
        const SCHEMA: ActionSchema = ActionSchema {
            name:    "test.flag",
            version: 1,
        };
        const KEY: ActionKey<bool> = ActionKey::parameterized(ActionId(8100), SCHEMA);
        const DEFINITION: ActionDefinition = KEY.definition("test.flag", "Flag", "Set flag", "Test");
        let mut registry = ActionRegistry::new();
        registry.register(DEFINITION).unwrap();
        registry.register(DEFINITION).unwrap();
        assert_eq!(registry.definitions().count(), 1);
        let wrong = ActionKey::unit(KEY.id()).definition("test.flag", "Flag", "Set flag", "Test");
        assert_eq!(registry.register(wrong), Err(ActionRefusal::InvalidRequest));
        let reserved = ActionKey::unit(ActionId::ACTIVATE).definition("test.reserved", "Reserved", "", "Test");
        assert_eq!(registry.register(reserved), Err(ActionRefusal::InvalidRequest));
        let definition = registry.definition(KEY.id()).unwrap();
        assert!(definition.unit_request().is_none());
        let request = KEY.request(false);
        assert_eq!(KEY.arguments(&request), Some(&false));
        assert_eq!(definition.decode_request(Some(SCHEMA), &request.encode_arguments().unwrap()).unwrap(), request);
        assert_eq!(definition.decode_request(Some(SCHEMA), "123"), Err(ActionRefusal::InvalidRequest));
        assert_eq!(definition.decode_request(Some(ActionSchema { version: 2, ..SCHEMA }), "false"), Err(ActionRefusal::InvalidRequest));
        assert!(!definition.accepts(&ActionKey::unit(KEY.id()).request(())));
        assert!(registry.app_handler(KEY.id()).is_none());

        fn handle(_: &mut crate::core::app::AppContext) {}
        let legacy = || Action {
            id:          ActionId(8101),
            name:        "Legacy",
            description: "",
            category:    "Test",
            shortcut:    Some(Shortcut::ctrl_shift(KeyCode::Character('a'))),
            scope:       ActionScope::Global,
            handler:     handle,
        };
        registry.try_add(legacy()).unwrap();
        registry.try_add(legacy()).unwrap();
        assert_eq!(registry.all().count(), 1);
        let shortcut = legacy().shortcut.unwrap();
        assert_eq!(registry.find_action_by_shortcut(&shortcut), Some(legacy().id));
        assert!(registry.app_handler(legacy().id).is_some());
        assert_eq!(registry.definitions().count(), 2);
    }
}
