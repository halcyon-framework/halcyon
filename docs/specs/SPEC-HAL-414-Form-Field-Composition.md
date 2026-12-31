# SPEC-HAL-414: Form Field Composition

- **Date:** 2026-12-09
- **Authority status:** Binding for the adopted first profile in section 7. Other proposed behavior remains Draft.
- **Implementation status:** Implemented in current source for the adopted
  first profile in §7. This does not claim broader semantic associations,
  browser runtime, or a published package.
- **Layer:** Reusable Tier 2 composition over ordinary input widgets. This is
  not a validity engine, a mandatory form model, or a new reactive runtime.

## 1. Consumer outcome

A record editor has a text field for Name, a date picker for Due date and a
combo box for Priority. Each field needs a label that remains visible when
it has a value. A field may have a short instruction or an error. When Name
is rejected the user must see the error beside Name, keep the entered text,
and fix it without recovering a lost caret. Priority must not acquire the
same error or be rebuilt just because it is in the same form.

Today a consumer can compose the existing controls and text pieces. The
repeatable part is the presentation of a declared field and diagnostic. The
application still owns the draft, value rules, and the decision to save.
A FormField is the proposed name for the assembly, not an exported type or
function.

## 2. Existing authority and reuse

| Owner | Boundary |
| --- | --- |
| [HAL-406](SPEC-HAL-406-API-Design-and-Developer-Experience-Foundations.md) and [HAL-408](SPEC-HAL-408-Component-Composition-and-Lifecycle.md) | Prefer the ordinary composition and checked construction paths, explicit captured handles and unchanged peer mounts. |
| [HAL-407](SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md) and [HAL-409](SPEC-HAL-409-Application-State-and-Communication.md) | The actual editor, choice consumer and application retain authority over interaction, value settlement, drafts, callbacks, diagnostic relevance and delivery. A field assembly receives and projects owned values. |
| [ControlCaption](../../src/widgets/control_caption.rs), [AuxiliaryText](../../src/widgets/auxiliary_text.rs), [TextField](../../src/widgets/text_field.rs) | Caption and auxiliary text are separate pieces. TextField remains the existing input and edit-state owner. This Draft does not infer a finished field assembly from these pieces. |
| [Dialog](../../src/widgets/dialog.rs), [PropertyEditor](../../src/widgets/property_editor/mod.rs), [HAL-023](SPEC-HAL-023-Accessibility-i18n.md) and [HAL-012](SPEC-HAL-012-Theming.md) | A field can be composed in an ordinary screen or dialog without changing modal, inspector, accessibility, localization or theme authority. Public exposure of relations uses only an admitted semantic owner. |

## 3. Assembly shape

A field combines one declared caption, one existing value control or coherent
control group, and optional supporting text adjacent to that control. A
field-group consumer with independently editable targets does not get a single
value or validation policy inferred for it.

| Part | Presented data and owner |
| --- | --- |
| Caption | The application supplies a stable field label. Its text is distinct from a placeholder and remains available when the field is populated. |
| Value control | Its existing owner handles focus, editing, selection, enabled/read-only policy, text composition and accepted value changes. The assembly exposes the actual typed capture requested by the consumer without becoming another editor. |
| Help | The host supplies instructional text when useful. It is not a value, validation error, placeholder or required second focus target. |
| Diagnostic | The responsible owner supplies the current diagnostic for this field or clears it. The field presents it beside the existing control, with textual meaning in addition to the theme's error appearance. |
| Required or read-only cue | The host supplies the state to communicate. The assembly does not infer policy from a caption marker or color and never bypasses the control's own policy. |

The default small profile is an adjacent caption, control, and supporting
message region in ordinary flow. An implementation uses existing spacing,
type and color authority. Both a required cue and a diagnostic must be
understandable without assuming color alone. A present diagnostic is not
hidden behind a hover-only tooltip or a placeholder. If the owner supplies
both help and error, the message region can show both without confusing which
text describes the problem. It must not move focus or replace the control to
switch the text.

**INV-414-LOCAL.** Mount the supplied control once with its lawful ownership.
Recognize its existing capture and actions. Caption/help/error are presentation
owned by the field assembly, not new form state or new mutable authority over
the value. The assembly may use separate private display pieces without
making the author look up or synchronize them individually.

## 4. Value, validation and diagnostics

The host handles normal actions and current editor outputs. It can validate
on a committed change, an explicit submit attempt, or another declared
application boundary. No field-level event causes domain submission,
cross-field edits, network requests or error inference by default.

When diagnostic text changes, apply the existing scoped update to the message
region. Pending input under IME, caret, selection, typed text and widget
identity remain with the control. Do not clear the value, disable the control,
replace a choice, or perform a rebuild just to show a diagnostic. Removing a
diagnostic clears the old state and any admitted semantic relation that
describes it. An equal projection is quiet. A height change can require
ordinary layout, but must not be used to fabricate a value change.

If validation returns later, the application admits it against the current
field instance, subject and relevant input version under HAL-409. A retired
field with a new mount at the same position is not the same validation
destination. A new accepted draft is not suddenly invalid because an old
answer arrived. A different field or a second form with the same caption is
a separate instance. The assembly accepts only its current qualified effect.

A parent may present a form-wide error or progress, but that is not proof
that each local value is invalid. If submission is not allowed, any
explanation and initial focus target are application decisions sent through
ordinary action/navigation owners. Showing an error must not trigger those
operations by itself.

**INV-414-EXPLICIT.** The API is driven by ordinary supplied values and
existing action/capture protocols. It must not require a signal graph,
generic reflection, a global registry, automatic name-based binding,
or storing a second authoritative field value in the wrapper.

## 5. Composition, focus and presentation

Use existing flex, caption and control policies. An advisory measurement or
alignment helper must not become a second source of allocation. When a
message wraps or appears, reflow through normal layout. The text must be
reachable at the supported narrow width, preserving control access and
theme/density changes. No per-control fixed error pixel height or hard-coded
palette follows.

Captions and message text do not introduce new tab stops. The actual input
continues to receive keyboard focus, IME and its own interaction. Label
activation or request-to-focus, if supported in a later public interface,
must be qualified through existing focus authority. Do not invent a direct
sibling-focus path. Exposed accessibility, if qualified, associates the
current label and descriptive/error text with the correct control and its
state. It is not enough to paint red text next to an unrelated object.
This Draft does not certify screen-reader delivery or add a new semantic
bridge where the platform path is not yet admitted.

The public seam must provide ordinary field construction and updating without
inspection of child order, private control IDs, custom per-field event routing
or handwritten invalidation. It leaves validators, the model, serialization,
required policy and submission under the host. A form can host any admitted
ordinary control and can compose custom fields using the public rules. The
initial qualification is not a promise that every third-party control
already exposes every optional semantic relation.

## 6. Consumer witness and completion boundary

| Witness | Required behavior for future qualification |
| --- | --- |
| Single Name control | Render a persistent caption and help. Type a value and present an app-supplied error. Keep the existing TextField mount, text, caret and selection. Clear the message via the same seam. |
| Text, date and choice side by side | Same field pattern for existing TextField, date and ComboBox controls. One field's error and reflow do not replace peers or change their accepted values. |
| Two separate instances | Equal captions, distinct owners. Rebuild/update only the intended field. A late validation for a retired or superseded field cannot affect either current instance. |
| Required, read-only and narrow | Show the supplied cue; preserve the control's own read-only behavior; keep the caption and message readable with keyboard navigation at a constrained width. |
| Ordinary form submission | The host chooses when to evaluate and whether to accept the draft. Invalid submit does not apply the draft. Changing the message alone does not submit or invoke other fields. |
| Embedding and custom composition | Reuse the same public seam in two ordinary compositions, one with the field provided independently. No private IDs, widget downcasts, copy of another control or separate event loop. |

This proposal does not add a Form container that owns every field's data,
schema-generated forms, a domain validation library, editable-cell changes,
new gestures or a release. Draft, implementation, executable qualification
and accessibility evidence remain separate.

## 7. Adopted first profile - TODO field composition (2026-12-09)

**Status:** Binding for the source unit defined here. The exact profile is
implemented in current source at `7792d8cb619a8dc32694c872299d05838dd8052e`,
with TODO New Task and Inspector consumers, tests and an independently
compiled public example. Sections 1–6 remain Draft except where this
section expressly adopts their obligations for this profile.

### 7.1 Consumer API

The first profile adopts the caption/control/help assembly, explicit app
diagnostic projection and unchanged value-control ownership in sections
3-5. The public entry and mounted projection are in
`halcyon::core::composition` and use the existing sealed `Mount` boundary.

```rust
pub fn form_field<R: Mount>(
    caption: impl Into<String>,
    control: R,
) -> FormFieldRecipe<R>;

impl<R: Mount> FormFieldRecipe<R> {
    pub fn with_help(self, text: impl Into<String>) -> Self;
    pub fn with_spacing(self, spacing: f32) -> Self;
    pub fn with_align_items(self, alignment: Alignment) -> Self;
    pub fn with_flex(self, params: FlexParams) -> Self;
    pub fn with_feedback(
        self,
        initial_error: impl Into<String>,
    ) -> FormFieldWithFeedbackRecipe<R>;
}

impl<R: Mount> FormFieldWithFeedbackRecipe<R> {
    pub fn with_error_size(self, size: f32) -> Self;
}

impl FormFieldFeedback {
    pub fn set_error<'a>(
        &self,
        tree: &mut WidgetTree,
        text: impl Into<Cow<'a, str>>,
    ) -> Result<bool, WidgetAccessError>;
}
```

These declarations are a contract, not a standalone program. A plain recipe
returns `R::Output`. An explicit feedback recipe returns
`(R::Output, FormFieldFeedback)`. Thus a captured TextField yields its usual
`WidgetHandle<TextField>`, without a downcast, new capture type or private
node lookup. A plain field need not create a feedback node. Empty help
does not create an instructional input/target. A feedback field may retain
its empty message block with normal layout participation. It must paint
no error text for the empty value.

Use one ordinary vertical Flex and the existing scoped guarded Flex
installer for both modes. Initial spacing and alignment are ordinary
`Flex::column()` default values unless configured. Explicit flex placement
affects only the assembly root. Optional help and feedback are nonselectable
wrapping display text using the existing TextBlock pipeline and current
theme's muted/error colors. The caption uses ordinary Label. Error size
overrides only feedback text size. Preserve the existing TextBlock behavior
for non-field consumers, including the legacy LayoutContext text setter.
No new layout engine, theme token, capture policy, access path, tree or
frame phase is admitted.

**INV-414-MOUNT.** Install caption, the supplied control once, optional help
and the feedback block when requested. Scope and propagate construction
failure through the existing Flex rollback owner. An installed control's
typed output goes directly to its caller. The feedback object retains only
a checked internal message handle. Dropping output does not retire the
mount. Normal removal retires its handles. No public raw feedback-node
getter, global registry or second field value is added.

### 7.2 Error projection

**INV-414-PROJECT.** `set_error` enters existing checked update admission
for the exact feedback mount before reading or comparing text. Borrowed and
owned input compare current bytes before capture/ownership conversion.
Equality returns `Ok(false)` with no replacement or invalidation. Changed
text, including clearing with the empty string, moves or copies the new
bytes through one TextBlock-owner replacement and requests its existing
layout effect locally. Preserve the non-message TextBlock mutation and
selection behavior. On access refusal return the existing typed error
without mutation, input event, layout effect or fallback target.

Message appearance resolves current theme at the established text
owner. This is display text, not an interactive child or a validation
engine. It does not update the actual control at all. The app supplies
diagnostic text after normal owner settlement. Active focus/caret/selection,
read-only/disabled policy, choice admission and submission remain outside
the assembly. The text is readable at supported narrow widths via TextBlock
wrapping. Semantic relations beyond the existing qualified accessibility
path, dynamic caption/help projection, and a field-group rejection policy
remain Draft.

### 7.3 First consumers and acceptance

Adopt the exact seam in TODO New Task's title field, replacing the baseline
separate Label and manual projection of its failure message.
Give the actual Name field its retained feedback, keep Project, Buttons,
creation, error strings, draft/binder and close/navigation policy, and
preserve the existing feedback size choice. Consolidate the existing
ordinary labeled Project/Priority and Due date/Estimate/Color columns in
the TODO inspector with the plain construction, keeping consumer
alignment, wrapping, placement, hints, callbacks and accepted values.
The New Task Project caption/control pair uses the same plain path.
Do not add field wrappers to unrelated controls.

Use the real New Task refusal and accepted-create paths and the inspector's
current typed owner tests. Add a complete minimal example using this API
to show app-supplied error alongside a retained TextField. Qualify checked
equal/changed/clear projection including resize and long feedback wrapping,
peer controls, wrong-phase/foreign-tree/retirement refusal, candidate
failure cleanup, and an independent public consumer. The actual field
behavior, rendered scene checks, compilation and platform/runtime
evidence remain separate. Update the public guide only after the
source/API and runnable consumer have been verified.

### 7.4 Stock Dark stacked field spacing — 2026-12-29

**Status: Adopted / Binding.** For ordinary stock Dark the unconfigured
stacked caption/control/help assembly of §7 uses a 4 gap. The caption
uses the secondary 12/16 role. Help and error text use the appropriate
12/16 hint and error roles. Keep explicit spacing and message sizes.
Resolve these defaults on the same live layout and text owners, including
Theme changes. Keep existing Light behavior, wrap, accessibility, empty
text, typed output and error projection semantics. The feedback object
remains solely a display message. Do not infer input validity, availability
or pending changes from its content. A full-width labelled row can use
ordinary explicit composition under HAL-012 without changing this API.

### 7.5 Stock Light spacing (2026-12-29)

**Status: Adopted / Binding under HAL-012 INV-012-DESKTOP-PARITY.**
The stock desktop field, caption and message layout in §7.4 applies
identically to Light. Explicit composition inputs remain authoritative.

## 8. Aligned leading form captions

**Status.** Binding additive profile (2026-12-31). The stacked recipe and §7.1–7.5 remain unchanged. A form row with a leading caption composes a real ordinary noninteractive Label and one real separately mounted body. The body may itself be composed, e.g. a pair of entries, a readout or a slider and an independently edited number. Use the existing Widget, Mount, Flex, RetainedSlot, ControlAlignmentGroup and ControlParts mechanisms. No second placement engine, implicit subject, value, validation, focus, appearance, scroll or popup owner. A leading form caption is not a relabeling or expansion of the right-side ControlCaption contract. Do not detach a toggle's own activation label. An independent field name may describe an otherwise unnamed value.

**INV-414-ROW.** Provide a reusable public FormRow with ordinary tree children under the standard composition API. Require the caption and exactly one body root. Expose a convenient guarded mount retaining the body's normal typed output. Refuse malformed inputs using existing construction conventions. Use the actual mounted label's font, size and shaped natural width, with a default logical caption gap of 10. Natural measurement reports finite leading-label requirements, body minimum and row height through the existing local control parts protocol. An explicit finite nonnegative body minimum, row minimum, vertical breathing room and gap may be authored. Unconfigured controls follow current stock metrics. Do not overstate a content-dependent preferred editor width as a minimum, consume startup editing on a measurement probe, or use an unbounded editor allocation. During Arrange, place the label at its natural width at the start of the assigned leading label slot and center it vertically. Place the actual body at the common body start through the common end. The row owns no body painter. Final placement is the only geometry for paint, hit, caret, clips and popup origin. Preserve finite unbounded measure, tight and zero constraints, assigned logical extent and ordinary overflow clipping under HAL-024. Respect the group's trailing order for existing participants and their independent value columns. No activation in unused reserves.

**INV-414-ALIGNMENT.** Explicit direct membership remains mandatory. Unconfigured groups keep their current behavior. A group may additionally accept an immutable set of reserved caption strings and a common caption style for a family of identically titled fields. This is explicit authoring data for stable alignment across independently laid out sections, filtered rows, disclosure states and paired columns. Derive a local leading minimum with the same ordinary Label text measurement owner, active theme, text engine and caption gap. Reuse shared declaration inputs when desired. Merge that local reserve once with the actual current requirements. A longer actual caption still wins. No widget construction for measurement, shared mutable width, rect lookup in another branch, global alignment registry, stretching caption widths with window growth or sharing stale measurements across scales. Do no work for absent reserves. Ordinary font, metric, content or membership changes use normal Layout invalidation. An unchanged settled tree incurs no polling, new shaping loop or scheduling.

**INV-414-PRESENCE.** A marked, present RetainedSlot may forward control parts only to its single real child under the existing identity-wrapper contract. On collapse report no parts, width, height or hit area, keep the same child under the current tight-zero rule and never consult the editor for natural measure. Explicit caption reserves can remain. No structural changes or extra spacing for collapsed form content. A visibility change must invalidate the affected membership through normal retained invalidation. Restoring a slot must arrange the actual child with its current assignments. With no scoped request preserve the ordinary slot path. The row, its group and its slot do not create, retire or transfer any interaction authority.

The existing right-caption and Slider behavior remains intact. These are interactive controls in both palettes, including after hide and reveal, resizing and metric changes.
