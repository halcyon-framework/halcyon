use std::{
    any::{Any, TypeId},
    fmt,
    marker::PhantomData,
    sync::Arc,
};

use serde::{Serialize, de::DeserializeOwned};

use super::{ActionId, Shortcut};
use crate::core::{icon::IconId, widget_tree::WidgetMountToken};

/// A typed application operation whose functions access AppContext-owned state.
/// Registration captures no mutable application or UI reference.
pub struct AppAction<P> {
    pub key:        ActionKey<P>,
    pub definition: ActionDefinition,
    pub default:    fn(&crate::core::app::AppContext) -> Option<P>,
    pub evaluate:   fn(&crate::core::app::AppContext, &P, Option<&ActionSubject>) -> ActionClaim,
    pub execute:    fn(&mut crate::core::app::AppContext, &P, &ActionSubject) -> ActionOutcome,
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

/// Stable schema identity for the serialized arguments of a semantic command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionSchema {
    pub name:    &'static str,
    pub version: u32,
}

/// Binds an assigned semantic identity to its Rust request type.
pub struct ActionKey<P> {
    id:        ActionId,
    schema:    Option<ActionSchema>,
    parameter: PhantomData<fn(P)>,
}

impl<P> Copy for ActionKey<P> {}
impl<P> Clone for ActionKey<P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl ActionKey<()> {
    pub const fn unit(id: ActionId) -> Self {
        Self {
            id,
            schema: None,
            parameter: PhantomData,
        }
    }
}

impl<P: Eq + Serialize + DeserializeOwned + Send + Sync + 'static> ActionKey<P> {
    pub const fn parameterized(id: ActionId, schema: ActionSchema) -> Self {
        Self {
            id,
            schema: Some(schema),
            parameter: PhantomData,
        }
    }

    pub const fn id(self) -> ActionId {
        self.id
    }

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

/// Static metadata and immutable request signature.
#[derive(Clone, Copy)]
pub struct ActionDefinition {
    pub id:          ActionId,
    pub name:        &'static str,
    pub label:       &'static str,
    pub description: &'static str,
    pub category:    &'static str,
    pub icon:        Option<IconId>,
    signature:       Signature,
    decode:          fn(ActionId, Option<ActionSchema>, &str) -> Result<ActionRequest, ActionRefusal>,
}

impl PartialEq for ActionDefinition {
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
    pub const fn with_icon(mut self, icon: IconId) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn schema(&self) -> Option<ActionSchema> {
        self.signature.schema
    }

    pub fn decode_request(&self, schema: Option<ActionSchema>, json: &str) -> Result<ActionRequest, ActionRefusal> {
        if schema != self.signature.schema {
            return Err(ActionRefusal::InvalidRequest);
        }
        (self.decode)(self.id, schema, json)
    }

    pub fn accepts(&self, request: &ActionRequest) -> bool {
        self.id == request.id && self.signature == request.signature
    }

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

/// An owned request. Portable arguments never carry a live execution credential.
#[derive(Clone)]
pub struct ActionRequest {
    id:        ActionId,
    signature: Signature,
    value:     Option<Arc<dyn Argument>>,
}

impl ActionRequest {
    pub fn id(&self) -> ActionId {
        self.id
    }

    pub fn encode_arguments(&self) -> Result<String, serde_json::Error> {
        self.value.as_deref().map_or_else(|| Ok("null".to_owned()), Argument::encode)
    }

    fn argument(&self) -> &dyn Any {
        self.value.as_deref().map_or(&() as &dyn Any, |value| value.as_any())
    }
}

impl PartialEq for ActionRequest {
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
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActionRequest")
            .field("id", &self.id)
            .field("schema", &self.signature.schema)
            .finish_non_exhaustive()
    }
}

/// An immutable subject issued by the operation owner and checked anew at execution.
#[derive(Clone, Default)]
pub struct ActionSubject(Option<Arc<dyn Value>>);

impl ActionSubject {
    pub const fn unit() -> Self {
        Self(None)
    }

    pub fn new<T: Eq + Send + Sync + 'static>(value: T) -> Self {
        Self(Some(Arc::new(value)))
    }

    pub fn value<T: 'static>(&self) -> Option<&T> {
        self.0.as_deref().map_or(&() as &dyn Any, |value| value.as_any()).downcast_ref()
    }
}

impl PartialEq for ActionSubject {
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

/// Opaque live provider identity, obtained from the existing mount or screen owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionProviderId(pub(crate) ActionOwner);

/// The target policy of a semantic command exposure.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ActionTarget(pub(crate) Option<(ActionProviderId, Option<ActionSubject>)>);

impl ActionTarget {
    pub const fn contextual() -> Self {
        Self(None)
    }

    pub fn explicit(provider: ActionProviderId, subject: ActionSubject) -> Self {
        Self(Some((provider, Some(subject))))
    }

    pub fn current_subject(provider: ActionProviderId) -> Self {
        Self(Some((provider, None)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionExposure {
    pub request: ActionRequest,
    pub target:  ActionTarget,
}

impl ActionExposure {
    pub fn new(request: ActionRequest, target: ActionTarget) -> Self {
        Self { request, target }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionAvailability {
    Enabled,
    Disabled(Option<String>),
    Hidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionMark {
    #[default]
    None,
    Off,
    On,
    Mixed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionFacts {
    pub availability: ActionAvailability,
    pub mark:         ActionMark,
    pub label:        Option<String>,
    pub description:  Option<String>,
    pub icon:         Option<IconId>,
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

    pub fn enabled() -> Self {
        Self::new(ActionAvailability::Enabled)
    }

    pub fn disabled(reason: Option<String>) -> Self {
        Self::new(ActionAvailability::Disabled(reason))
    }

    pub fn hidden() -> Self {
        Self::new(ActionAvailability::Hidden)
    }

    pub fn with_mark(mut self, mark: ActionMark) -> Self {
        self.mark = mark;
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionClaim {
    Absent,
    Present { subject: ActionSubject, facts: ActionFacts },
    Rejected(ActionRefusal),
}

impl ActionClaim {
    pub fn present(subject: ActionSubject, facts: ActionFacts) -> Self {
        Self::Present { subject, facts }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionRefusal {
    Absent,
    Disabled(Option<String>),
    Hidden,
    InvalidRequest,
    BlockedContext,
    AmbiguousSubject,
    ObsoleteLifetime,
    RetiredActivation,
    Reentrant,
}

/// An owner-defined continuation identity. AppRoot qualifies it on handoff.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ActionContinuation(pub(crate) u64);

#[derive(Debug, PartialEq, Eq)]
pub enum ActionOutcome {
    Handled,
    Rejected(ActionRefusal),
    Cancelled,
    Deferred(ActionContinuation),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ActionActivationToken(pub(crate) u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionProjection {
    pub action:      ActionId,
    pub facts:       ActionFacts,
    pub label:       String,
    pub description: String,
    pub icon:        Option<IconId>,
    pub shortcut:    Option<Shortcut>,
    pub activation:  ActionActivationToken,
}
