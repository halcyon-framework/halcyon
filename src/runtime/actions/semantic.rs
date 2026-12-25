use std::{
    any::{Any, TypeId},
    fmt,
    marker::PhantomData,
    sync::Arc,
};

use serde::{Serialize, de::DeserializeOwned};

use super::{ActionId, Shortcut};
use crate::core::{icon::IconId, widget_tree::WidgetMountToken};

/// Typed application operation described by its definition and three function pointers.
/// The existing application owner supplies each borrowed context and performs admission
/// and execution under SPEC-HAL-020A–D. This record captures no live application or UI
/// reference; constructing it does not register or invoke an operation.
pub struct AppAction<P> {
    /// Typed request key whose identity and signature must match the registered definition.
    pub key: ActionKey<P>,

    /// Static metadata and request signature offered for registration.
    pub definition: ActionDefinition,

    /// Computes an optional default payload from the currently supplied application context.
    /// Returning `None` offers no default request; this callback does not execute the command.
    pub default: fn(&crate::core::app::AppContext) -> Option<P>,

    /// Evaluates the typed payload and optional supplied subject, returning a provider claim.
    /// Resolution and subject qualification remain with the existing operation owners.
    pub evaluate: fn(&crate::core::app::AppContext, &P, Option<&ActionSubject>) -> ActionClaim,

    /// Executes a qualified typed invocation with its bound subject and mutable app context.
    /// The returned outcome is interpreted by the existing execution owner.
    pub execute: fn(&mut crate::core::app::AppContext, &P, &ActionSubject) -> ActionOutcome,
}

pub(crate) trait AppOperation {
    fn as_any(&self) -> &dyn Any;
    fn equivalent(&self, other: &dyn AppOperation) -> bool;
    fn default_request(&self, app: &crate::core::app::AppContext) -> Option<ActionRequest>;
    fn evaluate(&self, app: &crate::core::app::AppContext, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim;
    fn execute(&self, app: &mut crate::core::app::AppContext, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome;
}

impl<P: Eq + Serialize + DeserializeOwned + Send + Sync + 'static> AppOperation for AppAction<P> {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn equivalent(&self, other: &dyn AppOperation) -> bool {
        other.as_any().downcast_ref::<Self>().is_some_and(|other| {
            self.definition == other.definition
                && self.key.id == other.key.id
                && self.key.schema == other.key.schema
                && std::ptr::fn_addr_eq(self.default, other.default)
                && std::ptr::fn_addr_eq(self.evaluate, other.evaluate)
                && std::ptr::fn_addr_eq(self.execute, other.execute)
        })
    }

    fn default_request(&self, app: &crate::core::app::AppContext) -> Option<ActionRequest> {
        (self.default)(app).map(|value| self.key.request(value))
    }

    fn evaluate(&self, app: &crate::core::app::AppContext, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        match self.key.arguments(request) {
            Some(value) => (self.evaluate)(app, value, subject),
            None => ActionClaim::Rejected(ActionRefusal::InvalidRequest),
        }
    }

    fn execute(&self, app: &mut crate::core::app::AppContext, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        match self.key.arguments(request) {
            Some(value) => (self.execute)(app, value, subject),
            None => ActionOutcome::Rejected(ActionRefusal::InvalidRequest),
        }
    }
}

/// Authored identity and version for a semantic request's serialized payload.
/// These public values are stored without validation here. Definition registration and
/// request decoding apply their existing checks; this record is not a live credential.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionSchema {
    /// Static schema name supplied by the operation author.
    pub name: &'static str,

    /// Authored schema version; constructing this record does not validate it.
    pub version: u32,
}

/// Pairs an assigned action ID with a Rust payload type and optional schema.
/// The key describes requests; it does not register a definition, select a provider or
/// admit execution. Copying a key does not require the payload type itself to be `Copy`.
pub struct ActionKey<P> {
    id:        ActionId,
    schema:    Option<ActionSchema>,
    parameter: PhantomData<fn(P)>,
}

impl<P> Copy for ActionKey<P> {}
impl<P> Clone for ActionKey<P> {
    /// Copies the key's identity and signature without cloning a payload value.
    fn clone(&self) -> Self {
        *self
    }
}

impl ActionKey<()> {
    /// Constructs a unit-payload key with no serialized-payload schema.
    /// The assigned ID is stored unchanged; no definition or binding is registered.
    pub const fn unit(id: ActionId) -> Self {
        Self {
            id,
            schema: None,
            parameter: PhantomData,
        }
    }
}

impl<P: Eq + Serialize + DeserializeOwned + Send + Sync + 'static> ActionKey<P> {
    /// Constructs a typed payload key with the supplied schema stored unchanged.
    /// The existing registry validates the definition later; construction is not admission.
    pub const fn parameterized(id: ActionId, schema: ActionSchema) -> Self {
        Self {
            id,
            schema: Some(schema),
            parameter: PhantomData,
        }
    }

    /// Returns the assigned ID stored by this key.
    pub const fn id(self) -> ActionId {
        self.id
    }

    /// Builds metadata with this key's typed request signature and no icon.
    /// The names are stored as supplied. The returned definition is not registered here.
    pub const fn definition(self, name: &'static str, label: &'static str, description: &'static str, category: &'static str) -> ActionDefinition {
        ActionDefinition {
            id: self.id,
            name,
            label,
            description,
            category,
            icon: None,
            signature: Signature {
                type_id: TypeId::of::<P>,
                schema:  self.schema,
            },
            decode: decode::<P>,
        }
    }

    /// Moves a payload into an owned request carrying this key's ID and signature.
    /// Non-unit payloads use a shared allocation; exact unit payloads need no argument
    /// allocation. Constructing the request does not resolve or execute it.
    pub fn request(self, arguments: P) -> ActionRequest {
        let value = (TypeId::of::<P>() != TypeId::of::<()>()).then(|| Arc::new(arguments) as Arc<dyn Argument>);

        ActionRequest {
            id: self.id,
            signature: Signature {
                type_id: TypeId::of::<P>,
                schema:  self.schema,
            },
            value,
        }
    }

    /// Borrows the payload when the request ID, schema and actual stored type match.
    /// Returns `None` on mismatch. A matching payload is not subject or execution admission.
    pub fn arguments(self, request: &ActionRequest) -> Option<&P> {
        if self.id != request.id || self.schema != request.signature.schema {
            return None;
        }

        request.argument().downcast_ref()
    }
}

trait Value: Send + Sync {
    fn as_any(&self) -> &dyn Any;
    fn equals(&self, other: &dyn Any) -> bool;
}

impl<T: Eq + Send + Sync + 'static> Value for T {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn equals(&self, other: &dyn Any) -> bool {
        other.downcast_ref() == Some(self)
    }
}

trait Argument: Value {
    fn encode(&self) -> Result<String, serde_json::Error>;
}

impl<T: Eq + Serialize + Send + Sync + 'static> Argument for T {
    fn encode(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

#[derive(Clone, Copy)]
struct Signature {
    type_id: fn() -> TypeId,
    schema:  Option<ActionSchema>,
}

impl PartialEq for Signature {
    fn eq(&self, other: &Self) -> bool {
        self.schema == other.schema && (self.type_id)() == (other.type_id)()
    }
}

impl Eq for Signature {}

/// Static command metadata with an immutable typed request signature and decoder.
/// Create it through [`ActionKey::definition`]. Public metadata edits do not change its
/// stored request type or schema, and do not replace registry or execution checks.
#[derive(Clone, Copy)]
pub struct ActionDefinition {
    /// Assigned semantic action ID; registry admission validates the offered definition.
    pub id: ActionId,

    /// Static programmatic name supplied by the operation author.
    pub name: &'static str,

    /// Default human-readable command label.
    pub label: &'static str,

    /// Default explanatory text for command presentation.
    pub description: &'static str,

    /// Authored presentation/search category.
    pub category: &'static str,

    /// Optional default presentation icon; absent in a newly built definition.
    pub icon: Option<IconId>,

    signature: Signature,
    decode:    fn(ActionId, Option<ActionSchema>, &str) -> Result<ActionRequest, ActionRefusal>,
}

impl PartialEq for ActionDefinition {
    /// Compares public metadata and the request type/schema signature.
    /// Decoder function addresses are not part of this value comparison.
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.name == other.name
            && self.label == other.label
            && self.description == other.description
            && self.category == other.category
            && self.icon == other.icon
            && self.signature == other.signature
    }
}

impl Eq for ActionDefinition {}

impl ActionDefinition {
    pub(super) fn signature_differs<P: 'static>(&self, key: ActionKey<P>) -> bool {
        self.signature.schema != key.schema || (self.signature.type_id)() != TypeId::of::<P>()
    }

    /// Sets the icon on this owned definition and returns the modified value.
    pub const fn with_icon(mut self, icon: IconId) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Returns the schema stored in the immutable request signature, if any.
    pub fn schema(&self) -> Option<ActionSchema> {
        self.signature.schema
    }

    /// Decodes an owned typed request using this definition's ID, signature and decoder.
    /// Returns [`ActionRefusal::InvalidRequest`] for a schema mismatch or decoding failure.
    /// Successful decoding does not qualify a provider, subject or invocation context.
    pub fn decode_request(&self, schema: Option<ActionSchema>, json: &str) -> Result<ActionRequest, ActionRefusal> {
        if schema != self.signature.schema {
            return Err(ActionRefusal::InvalidRequest);
        }

        (self.decode)(self.id, schema, json)
    }

    /// Compares a request's ID and Rust type/schema signature with this definition.
    /// This does not evaluate availability, qualify a subject or authorize execution.
    pub fn accepts(&self, request: &ActionRequest) -> bool {
        self.id == request.id && self.signature == request.signature
    }

    /// Returns a unit request only when this definition accepts that unit signature.
    /// Returns `None` for other signatures; no payload defaults or command execution run.
    pub fn unit_request(&self) -> Option<ActionRequest> {
        let request = ActionKey::unit(self.id).request(());
        self.accepts(&request).then_some(request)
    }

    pub(crate) fn valid(&self) -> bool {
        !self.name.is_empty()
            && match self.signature.schema {
                None => (self.signature.type_id)() == TypeId::of::<()>(),
                Some(schema) => !schema.name.is_empty() && schema.version != 0 && (self.signature.type_id)() != TypeId::of::<()>(),
            }
    }
}

fn decode<P: Eq + Serialize + DeserializeOwned + Send + Sync + 'static>(
    id: ActionId,
    schema: Option<ActionSchema>,
    json: &str,
) -> Result<ActionRequest, ActionRefusal> {
    let value = serde_json::from_str(json).map_err(|_| ActionRefusal::InvalidRequest)?;

    Ok(ActionKey::<P> {
        id,
        schema,
        parameter: PhantomData,
    }
    .request(value))
}

/// Owned typed command arguments, separate from a live provider or activation identity.
/// Clones share a non-unit payload allocation; equality uses the payload's typed `Eq`
/// implementation. The execution owner still qualifies the request at invocation.
#[derive(Clone)]
pub struct ActionRequest {
    id:        ActionId,
    signature: Signature,
    value:     Option<Arc<dyn Argument>>,
}

impl ActionRequest {
    /// Returns the request's stored semantic action ID.
    pub fn id(&self) -> ActionId {
        self.id
    }

    /// Serializes only the owned argument payload through its supplied serializer.
    /// Unit requests produce an owned `"null"` string. Serialization failures propagate;
    /// provider, subject and activation qualification are not encoded by this method.
    pub fn encode_arguments(&self) -> Result<String, serde_json::Error> {
        self.value.as_deref().map_or_else(|| Ok("null".to_owned()), Argument::encode)
    }

    fn argument(&self) -> &dyn Any {
        self.value.as_deref().map_or(&() as &dyn Any, |value| value.as_any())
    }
}

impl PartialEq for ActionRequest {
    /// Compares ID, request signature and typed payload value.
    /// Shared allocation identity is not used as payload equality.
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.signature == other.signature
            && match (&self.value, &other.value) {
                (Some(a), Some(b)) => a.equals(b.as_ref().as_any()),
                (None, None) => true,
                _ => false,
            }
    }
}

impl Eq for ActionRequest {}

impl fmt::Debug for ActionRequest {
    /// Formats the request ID and schema while omitting its argument payload.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActionRequest")
            .field("id", &self.id)
            .field("schema", &self.signature.schema)
            .finish_non_exhaustive()
    }
}

/// Immutable typed subject value carried by a qualified command invocation.
/// The operation owner defines its meaning and revalidates it at execution. Public
/// construction stores a value without issuing provider or execution authority;
/// clones share the stored allocation when present.
#[derive(Clone, Default)]
pub struct ActionSubject(Option<Arc<dyn Value>>);

impl ActionSubject {
    /// Constructs the allocation-free unit representation, also used by `Default`.
    /// It is distinct in equality from [`Self::new`] applied to `()`, although both allow
    /// `value::<()>()` to borrow a unit value.
    pub const fn unit() -> Self {
        Self(None)
    }

    /// Stores an owned typed subject in a shared allocation.
    /// This does not establish that the domain subject exists or that an owner accepts it.
    pub fn new<T: Eq + Send + Sync + 'static>(value: T) -> Self {
        Self(Some(Arc::new(value)))
    }

    /// Borrows the stored value when its concrete type matches `T`.
    /// The unit representation is readable as `()`; a type mismatch returns `None`.
    pub fn value<T: 'static>(&self) -> Option<&T> {
        self.0.as_deref().map_or(&() as &dyn Any, |value| value.as_any()).downcast_ref()
    }
}

impl PartialEq for ActionSubject {
    /// Compares stored values through their typed `Eq` implementation.
    /// Two unit representations compare equal; unit and explicitly allocated values differ.
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => a.equals(b.as_ref().as_any()),
            (None, None) => true,
            _ => false,
        }
    }
}

impl Eq for ActionSubject {}

impl fmt::Debug for ActionSubject {
    /// Formats an opaque subject description without exposing the stored value.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActionSubject").finish_non_exhaustive()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ActionLifetime(Arc<()>);

impl ActionLifetime {
    pub(crate) fn new() -> Self {
        Self(Arc::new(()))
    }
}

impl PartialEq for ActionLifetime {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for ActionLifetime {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ActionOwner {
    App(ActionLifetime),
    Screen(ActionLifetime),
    Overlay(ActionLifetime, crate::core::overlay_root::OverlayId),
    Widget(WidgetMountToken),
}

/// Opaque identity obtained from an existing application, screen, overlay or widget owner.
/// Its lifetime is qualified by that owner under SPEC-HAL-020B/D; a name, stack slot
/// or reused widget ID is not a replacement. Cloning the identity does not renew it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionProviderId(pub(crate) ActionOwner);

/// Stored provider/subject selection policy for a command exposure.
/// Constructors record contextual or explicit targeting. They do not resolve a provider,
/// qualify a subject or invoke fallback on refusal; those remain existing owner decisions.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ActionTarget(pub(crate) Option<(ActionProviderId, Option<ActionSubject>)>);

impl ActionTarget {
    /// Records contextual selection for qualification at the admitted invocation boundary.
    /// This is also the default policy; no provider lookup occurs during construction.
    pub const fn contextual() -> Self {
        Self(None)
    }

    /// Records the exact provider and supplied subject for later qualification.
    /// Refusal or disappearance does not select a replacement provider or subject.
    pub fn explicit(provider: ActionProviderId, subject: ActionSubject) -> Self {
        Self(Some((provider, Some(subject))))
    }

    /// Records one explicit provider with its owner-defined current-subject selector.
    /// The subject is qualified later by the existing owner, not inferred here from focus.
    pub fn current_subject(provider: ActionProviderId) -> Self {
        Self(Some((provider, None)))
    }
}

/// Owned request and target policy offered to the existing semantic command path.
/// This record carries intent and selection policy, not proof of admitted execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionExposure {
    /// Owned typed command request to qualify.
    pub request: ActionRequest,

    /// Provider/subject selection policy applied by the existing resolver.
    pub target: ActionTarget,
}

impl ActionExposure {
    /// Stores the supplied request and target policy without resolution or execution.
    pub fn new(request: ActionRequest, target: ActionTarget) -> Self {
        Self { request, target }
    }
}

/// Provider-projected command availability, distinct from widget enabled-state mutation.
/// The semantic resolution owner interprets the value under the current context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionAvailability {
    /// The provider reports that the command is available for the qualified subject.
    Enabled,

    /// The command is unavailable, with optional provider-supplied explanatory text.
    Disabled(Option<String>),

    /// The provider reports that the command should be hidden in this projection.
    Hidden,
}

/// Projected command mark, separate from input press, focus and capture state.
/// The default is [`Self::None`], which is distinct from an explicitly off mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionMark {
    /// No mark is projected; this is the default value.
    #[default]
    None,

    /// An explicit off or unchecked mark.
    Off,

    /// An explicit on or checked mark.
    On,

    /// A mixed or indeterminate mark.
    Mixed,
}

/// Owned availability, mark and optional metadata reported by a command provider.
/// Constructors initialize the mark to `None` and metadata overrides to absent.
/// These values do not mutate a widget or publish themselves to a command surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionFacts {
    /// Provider-projected availability for the qualified command subject.
    pub availability: ActionAvailability,

    /// Optional mark semantics; `None` means no mark rather than an off mark.
    pub mark: ActionMark,

    /// Optional owned label override for command presentation.
    pub label: Option<String>,

    /// Optional owned description override.
    pub description: Option<String>,

    /// Optional presentation icon override.
    pub icon: Option<IconId>,
}

impl ActionFacts {
    fn new(availability: ActionAvailability) -> Self {
        Self {
            availability,
            mark: ActionMark::None,
            label: None,
            description: None,
            icon: None,
        }
    }

    /// Constructs enabled facts with no mark or metadata overrides.
    pub fn enabled() -> Self {
        Self::new(ActionAvailability::Enabled)
    }

    /// Constructs disabled facts with the supplied optional reason and no other overrides.
    pub fn disabled(reason: Option<String>) -> Self {
        Self::new(ActionAvailability::Disabled(reason))
    }

    /// Constructs hidden facts with no mark or metadata overrides.
    pub fn hidden() -> Self {
        Self::new(ActionAvailability::Hidden)
    }

    /// Replaces the mark on this owned record and returns it without publishing.
    pub fn with_mark(mut self, mark: ActionMark) -> Self {
        self.mark = mark;
        self
    }

    /// Stores a converted owned label override and returns the record without publishing.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// Result of evaluating a provider, before execution.
/// `Absent` permits the next eligible provider; a present or rejected claim is interpreted
/// at the existing resolution boundary without inventing another fallback path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionClaim {
    /// This provider offers no matching operation; resolution may visit the next eligible one.
    Absent,

    /// The provider supplies a subject and its current command facts.
    /// The existing resolver interprets availability and qualifies the candidate.
    Present {
        /// Owner-defined immutable subject to revalidate before execution.
        subject: ActionSubject,

        /// Availability, mark and metadata reported for that subject.
        facts: ActionFacts,
    },

    /// The provider explicitly refuses this request; resolution does not fall through.
    Rejected(ActionRefusal),
}

impl ActionClaim {
    /// Stores a subject and facts as a present claim without qualifying them.
    pub fn present(subject: ActionSubject, facts: ActionFacts) -> Self {
        Self::Present { subject, facts }
    }
}

/// Typed reason an action cannot proceed at its current qualification boundary.
/// A refusal does not schedule a retry, choose a replacement subject or grant fallback
/// beyond the existing semantic resolver/execution contract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionRefusal {
    /// The requested operation is absent at the qualified boundary.
    Absent,

    /// The qualified operation is disabled, with optional explanatory text.
    Disabled(Option<String>),

    /// The qualified operation is hidden.
    Hidden,

    /// The request identity, signature, schema or arguments are not accepted.
    InvalidRequest,

    /// The current domain, scope or interaction context does not admit this invocation.
    BlockedContext,

    /// The owner cannot qualify one unambiguous subject for the request.
    AmbiguousSubject,

    /// The qualified provider or subject lifetime is no longer current.
    ObsoleteLifetime,

    /// The activation's retained qualification has been retired.
    RetiredActivation,

    /// The existing owner refuses a reentrant invocation.
    Reentrant,
}

/// Opaque owner-defined identity for a deferred action handoff.
/// AppRoot qualifies it through the existing execution/lifecycle path. Copying this
/// value does not schedule work or create a generic asynchronous runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ActionContinuation(pub(crate) u64);

/// Outcome returned by the qualified operation's existing execution owner.
/// Constructing a variant neither admits an invocation nor establishes presentation.
#[derive(Debug, PartialEq, Eq)]
pub enum ActionOutcome {
    /// The owner completed handling this invocation.
    Handled,

    /// The owner refused execution with the supplied typed reason.
    Rejected(ActionRefusal),

    /// The invocation was cancelled rather than completed.
    Cancelled,

    /// The owner requests a qualified continuation handoff.
    /// Business mutation is not committed before the admitted continuation boundary.
    Deferred(ActionContinuation),
}

/// Opaque activation identity supplied by the existing command-presentation owner.
/// It is requalified at activation and execution; copying it does not bind new input,
/// renew a retired activation or independently grant execution authority.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ActionActivationToken(pub(crate) u64);

/// Owned command-presentation snapshot with its activation identity.
/// The existing owner combines definition metadata and provider facts. Public field
/// changes do not register, bind or execute an action, or replace activation checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionProjection {
    /// Semantic ID of the projected command.
    pub action: ActionId,

    /// Provider facts retained for this projection.
    pub facts: ActionFacts,

    /// Resolved owned display label.
    pub label: String,

    /// Resolved owned explanatory text.
    pub description: String,

    /// Resolved optional presentation icon.
    pub icon: Option<IconId>,

    /// Optional shortcut chosen for presentation by the existing binding owner.
    pub shortcut: Option<Shortcut>,

    /// Opaque activation identity to requalify through the existing command owner.
    pub activation: ActionActivationToken,
}
