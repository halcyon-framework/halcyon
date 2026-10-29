# Shared TextField motion in composite editors

Date: 2026-10-29
Status: PROPOSED / INACTIVE / NOT BINDING
Author: Halcyon Actual, source investigation only
Review and task-report owner: Halcyon Daedalus
Final authority and veto: JC

This packet returns the requested exact scoped extension for review. It changes no accepted SPEC, runtime behavior or public API. Embedded propagation is not implemented or authorized by this document. Its ownership admission condition is unresolved; acceptance of appearance policy alone cannot waive HAL-002 or choose an implementation topology.

## 1. Pre-Flight

1. Objective: qualify propagation of existing default TextField presentation and propose only the missing composite-editor scope.
2. Standing objective: reuse the existing editing, whole-string text realization and Timeline owners; preserve immediate canonical editing.
3. Role: Actual investigates and proposes; supervising Daedalus reviews and supplies required owner decisions; JC retains final authority.
4. Continuation: return this packet for approval before any prohibited embedded implementation. No automatic successor or adoption.
5. Governing material reviewed: HAL-002/002A, conditional design guidance, PM-000/014/020 and affected owner clauses. PM-020 remains Proposed.
6. Authority: HAL-101 scoped adopted motion, HAL-052 editing, HAL-048 accepted typography, HAL-021/042/354 timing, HAL-087 identity, HAL-328 Capture, HAL-201/206 ComboBox, HAL-210 Slider, HAL-212 SpinBox and HAL-276 TagInput. Their declared scopes remain distinct.
7. Authority change: none. All exact insertion candidates below remain inactive.
8. Target: halcyon 0.227.9-beta, master 9ef3b3d2; tracked source clean at inspection. The two existing target-eligibility proposal files are unrelated and protected.
9. Owned file: this new proposal only. All source, tests, examples, accepted SPECs, PROJECT-ENTRY and unrelated proposals are protected.
10. Invariants: sole WidgetTree ownership; actual concrete mount identity; routed Capture; immediate document/cursor/selection/history/clipboard/value semantics; one Timeline; Update publication and read-only Layout/Paint; bounded source and no backlog.
11. Forbidden: enabling embedded flags without admission; peer Widget references; a per-widget motion engine; changing semantic commits, input routing, numeric alignment or renderer; weakening Constitution; unrelated G1 changes.
12. Existing mechanisms/reuse: ordinary TextField defaults already cover mounted property/TreeView editors and agent-built fields; composites currently delegate private embedded TextField editing but not its Update/presentation qualification.
13. External boundary: Halcyon only. No Viora contract or file supplies engine authority.
14. Verification: source/semantic inspection and document readback only. No source changes, compilation, tests or native execution are needed to assert this unchanged implementation inventory. Future minimal proof is named in section 7.
15. Completeness: finite editor inventory, exact candidate insertions, owner conflicts, source bindings and explicit approval boundary. This is not a compilation or native-quality claim.
16. SemVer/Git/effects: no runtime release/version change, commit, push, destructive or external operation. Proposed future API compatibility requires separate concrete admission.

### Halcyon Pre-Flight

1. Governing scope: only existing single-line TextField motion and the four source-proven composite editor consumers below; no Draft promotion.
2. Widget policy: preserve each host's existing filtering, value, popup, commit, cancellation and editing-mode policy.
3. Interaction: none added by this proposal; existing routed actions remain authoritative.
4. Applicable FORBIDs: HAL-002 ownership/phase laws; HAL-101 embedded/other-widget exclusions pending explicit scoped amendment; HAL-206/210/212 semantic timing prohibitions; PM-014 lifecycle requirements.
5. Existing mechanism: one TextField editing/presentation implementation, current framework appearance facts, concrete-mount animation ownership, engine-timed Update and existing text/clip paint.
6. Reinvention risk: no duplicate shaper, caret engine, clock, routing identity or general animation facility.
7. Demo compliance: no example or Escape change; native visual evaluation remains separate.

## 2. Current source result

| Consumer | Actual construction and caller | Current result |
|---|---|---|
| PropertyEditor String/Integer/Float | cell_editor_factory.rs 182-253 constructs ordinary TextField::new; PropertyEditorBody reconciles the editing session during layout | Already inherits default motion. Selection-on-entry and numeric filters still constrain individual operations. No flag update is missing. |
| TreeView active cell editor | TreeViewBody invokes the same editing-session/factory mechanism | Already inherits ordinary TextField policy when that factory produces a mounted TextField. Choice uses ComboBox instead. |
| Agent-built TextField | src/agent/widget_factory.rs 205-210 calls TextField::new | Already inherits default motion. Agent-built TextArea is a separate owner. |
| ListView and legacy tabular editing | ListView installs the factory but inspected production session reconciliation is in PropertyEditorBody/TreeViewBody; legacy tabular edit mode is not a mounted TextField | Factory installation or an EditMode name alone does not prove a text-entry path. No new capability is asserted. |
| ComboBox text input | combo_box.rs 452 holds TextField; 555-557 calls set_embedded(true); 2456 updates popup, not the inner editor | Explicitly excluded; host geometry is not field geometry; missing ordinary editor Update/presentation integration. |
| SpinBox value editor | spin_box.rs 248-252 creates centered embedded TextField; no Widget Update override | Explicitly excluded. Center alignment separately prevents P6/P7 content presentation; it is not permission to change numeric alignment. |
| Slider value editor | slider.rs 270-274 creates centered embedded TextField; no Widget Update override | Same two independent exclusions as SpinBox. Track/thumb/value changes are not text-edit presentation. |
| TagInput inline input | tag_input.rs 161 owns TextField; 331-334 marks embedded; 2154-2158 Update only invalidates layout | Explicitly excluded. Variable chip inset and separate ghost completion must preserve the existing source/geometry qualification; no multiline text-entry path was established. |
| TextArea / TextEdit | TextArea owns multiline document/cache/scroll and per-line paint; TextEdit delegates to TextArea | Separate multiline family, not authorized by HAL-101 motion. No expansion proposed here. |
| ActionPalette search | action_palette.rs query String/cursor and action_palette_modal.rs input owner; custom full-query paint without TextField | Separate query editor, no TextField inheritance. No replacement or separate motion engine proposed. |
| Console / KeybindEditor | Output/selection projection, respectively shortcut recorder | Not document/caret text-entry consumers. |
| TimePicker / DatePickerField / ColorPickerField | Column/digit-buffer picker, date popup trigger, color popup trigger | No existing TextField motion path. Unimplemented smart time/hex entry is not a propagation target. |

TextField::new sets smooth_caret_enabled=true at text_field.rs 365. Semantic callers of its boolean builder/setter show no production false override suppressing ordinary factory consumers. motion_eligible at 512-524 rejects embedded, password, unavailable, composing or non-Capture instances. painted_caret_x at 690-722 additionally requires the qualified geometry rect to equal the actual field paint rect. Composite hosts pass their own context with a smaller input rectangle. Removing the embedded condition does not supply that missing evidence.

HAL-101 sections 8.4.1 SOURCE/SNAP/FORBID, 8.4.2 SCOPE/FORBID, 8.4.3 SCOPE/FORBID and 8.4.5 SCOPE/NO-USE/FORBID explicitly preserve the embedded exclusion and prohibit other-widget expansion. Existing ordinary P2 navigation is 65 ms Once/EaseOut; P6 end edits are 60 ms; P7/P8 ranges retain their admitted distance formula and bounds. This packet changes none of these constants, alignment conditions, operation classes or source limits.

## 3. Blocking ownership fact requiring supervisory resolution

HAL-002 section 3.4, lines 225-234, states: "No widget may" "Own another widget directly" and "Only the WidgetTree may own widgets." HAL-002A section 2.2, lines 40-55, makes WidgetTree sole ownership and no cross-widget references permanent law.

Current ComboBox, SpinBox, Slider and TagInput directly contain concrete TextField values. TextField implements Widget. PM-014 describes and constrains this non-tree pattern; HAL-276 section 3 and HAL-328 section 11.3 explicitly describe embedded TextField delegation. Those subordinate descriptions do not supply a constitutional exception or reclassify the concrete TextField as a non-Widget. No inspected accepted clause resolves that ownership conflict.

Therefore a scoped visual exception cannot itself authorize extending the current direct-ownership path. Before implementation, supervising Daedalus must supply a concrete ownership reconciliation that enforces the existing permanent law and preserves existing editing behavior. This packet chooses no tree topology, private component extraction, public API, capability representation or lifetime storage. No constitutional amendment or relaxation is proposed.

## 4. Exact candidate A — HAL-101 section 8.4.6

Proposed placement: immediately after section 8.4.5 and its activation attribution, before the following separator. Retain all existing text. The following subsection is the exact inactive insertion candidate.

### 8.4.6 Shared TextField presentation in qualified composite editors

**INV-101-COMPOSITE-SCOPE.** Only the existing single-line text-entry regions of ComboBox, SpinBox, Slider and TagInput may consume the same admitted TextField navigation/end-edit/range presentation under this subsection. This is a scoped exception to the embedded/standalone and other-widget presentation exclusions in section 2.3 and sections 8.4.1-8.4.5, solely after all qualification and ownership requirements below are met. It does not admit TextArea, TextEdit, ActionPalette query editing, picker digit buffers, multiline text entry or a new editor family. The former exclusion remains in force for every unqualified embedded path.

**FORBID-101-COMPOSITE-SCOPE.** No embedded flag, host name, constructor default or factory installation alone grants presentation eligibility; no blanket other-widget or multiline expansion is admitted.

**INV-101-COMPOSITE-OWNER.** WidgetTree remains the sole owner of every Widget instance. Reuse shall follow one expressly admitted implementation path consistent with HAL-002 and HAL-087, with no host-owned peer Widget or cross-widget reference. Exactly one current mounted owner, one current active editing session and its actual text-entry region must qualify each presentation channel. A host mount or TreeWidgetId alone does not identify a replacement or reused editor session. The implementation and its owner-qualified session lifetime require explicit technical admission before code; this subsection does not select them or grant an exception to permanent ownership law.

**FORBID-101-COMPOSITE-OWNER.** No animation owner may be forged from a widget-local ID, recyclable NodeId, bare host ID or invented child mount. Current direct ownership of a TextField Widget is not legalized by this presentation exception.

**INV-101-COMPOSITE-POLICY.** Qualified composite text entry uses the existing TextField motion policy by default, respecting an explicitly selected plain setting without automatic re-enable on edit entry. Preserve all existing operation, repeat, source, shaping, alignment, range, timing and no-backlog conditions. P6/P7 content presentation still requires left alignment and a compatible unchanged text origin; numeric centering is not changed or silently admitted. Existing nonrepeat navigation retains its own broader qualification. An ineligible content edit remains immediate and canonical.

**FORBID-101-COMPOSITE-POLICY.** No duration/easing variant, alignment change, new semantic edit class, automatic motion on programmatic value synchronization, or independent host implementation of TextField motion is admitted.

**INV-101-COMPOSITE-CAPTURE.** Eligibility derives from current framework-qualified Capture, focus, window/domain activity and availability of the actual editing owner, together with the host's already-authorized active text-entry mode. Capture of a composite for popup navigation, numeric stepping, track drag, chip selection or another internal target does not imply text-entry eligibility. The existing HAL-328 owner routes input and releases Capture; a presentation channel cannot acquire, prolong, transfer or resurrect Capture. PM-014 geometric forwarding, cache and cleanup requirements remain binding.

**FORBID-101-COMPOSITE-CAPTURE.** No cached focus boolean, forwarded mode flag, popup state, primary pointer watch or retained previous Capture fact may substitute for current source-qualified keyboard authority.

**INV-101-COMPOSITE-GEOMETRY.** Start or retarget only with the actual text-entry region, text origin, viewport/clip, alignment, scroll, font/scale/theme metrics, fresh document/cache/cluster evidence and concrete owner/session qualification. A host outer rect is not the input-region rect. Layout supplies geometry through the existing lawful geometry owner; no presentation mutation or new timing phase occurs there. Paint requalifies its actual region and draws canonically on any mismatch. Chip insertion/removal/reflow, popup/editor relocation, resize, alignment/scroll/font change or missing geometry suppresses the first obsolete projection and causes cancellation at the next lawful Update. Requalification first establishes a static canonical origin and never resumes an old leg.

**FORBID-101-COMPOSITE-GEOMETRY.** No invented current geometry, copying a host context unchanged for a different field rect, stale cache acceptance, Paint-side reconciliation or guessed cluster join is admitted.

**INV-101-COMPOSITE-UPDATE.** The existing canonical timed Update owner reconciles the shared presentation channel once during its own already-scheduled Update, using the same engine frame time and existing Timeline. Event/property owners retain immediate existing editing and bounded latest intent only. Update alone starts, samples, replaces or cancels the channel and publishes immutable presentation; Layout and Paint consume it read-only. Preserve one latest transition, one bounded source and the existing failure-to-canonical behavior. Only changed presentation invalidates the affected owner paint and required ancestor composition.

**FORBID-101-COMPOSITE-UPDATE.** No second Widget traversal, duplicate update, host clock, per-editor Timeline, paint-started leg, new callback phase or generic animation bus is admitted.

**INV-101-COMPOSITE-LIFETIME.** Edit-session exit, target change/reuse, commit/cancel, field hiding, clearing/replacement, Capture/focus/domain/availability loss, IME, unsafe selection/scroll/geometry change and owner retirement suppress obsolete presentation at first consumption and retire its handle/source through the lawful Update or engine lifetime owner. Same-instance layout take/restore preserves its existing mount qualification; true replacement/removal cannot leave a predecessor handle or let a successor inherit it. Session re-entry begins static. Changes in committed values or selected items remain immediately canonical and cannot reuse deleted visual text as meaning.

**FORBID-101-COMPOSITE-LIFETIME.** No old-source/session resurrection, successor cancellation by a predecessor, retained shaped output, semantic use of transient text or unbounded retired-session history is admitted.

**INV-101-COMPOSITE-SEMANTICS.** Shared motion changes only text/caret presentation. Existing document, cursor, selection, clipboard, undo/redo, hit testing, IME, filtering, resolver inputs/decisions, numeric parsing/clamping, tag creation/selection, notifications and commit/cancel rules remain immediate under their existing owners. Host-intercepted commands do not become accepted TextField operations. Read-only display, increment/decrement, slider movement and popup item changes do not animate toward a value through this exception.

**FORBID-101-COMPOSITE-SEMANTICS.** No delayed emission or commit, inferred intent, text-input provenance guess, filtering/clipboard replay or presentation-controlled numeric/resolver state is admitted.

**INV-101-COMPOSITE-NO-USE.** Plain, password, inactive, nonediting, non-Capture, unavailable, composing, multiline or otherwise unqualified entry with no channel to retire short-circuits motion work before motion-specific source scans, shaping, source allocation or Timeline admission. A qualified unsettled channel may contribute only its actual existing frame demand; settlement or retirement ends that contribution. Baseline editing, layout, blink and independent host effects retain their existing owners.

**FORBID-101-COMPOSITE-NO-USE.** No idle embedded-motion demand, unconditional per-host shaping, always-present transition/source allocation or claim of zero total widget work is admitted.

## 5. Exact coordinated owner candidates

These additions are one proposed coordinated packet with candidate A; none activates independently. They choose no Rust API and do not resolve section 3 by implication.

### Candidate B — HAL-048 accepted Contract, after its existing P7 attribution

The existing crate-private ephemeral whole-string glyph-to-source qualification helper may additionally serve only the source-qualified composite text-entry presentation admitted by HAL-101 section 8.4.6. Its complete-string shaping, exact face/backing/configuration reproduction, actual immutable source-cluster attribution and refusal conditions remain unchanged. No retained glyph/source buffer, public text schema, substring shaping or renderer change is admitted. This permission is unavailable until the lawful editing ownership and session lifetime required by section 8.4.6 are expressly admitted.

### Candidate C — HAL-206, after INV-A3 and before Invariant Class B

**INV-A5: Shared Text-Entry Presentation Only.** A qualified existing ComboBox text-entry region may consume only the shared HAL-101 section 8.4.6 presentation through its admitted owner. For this scope alone, INV-A2/A3's timing prohibition does not prohibit the existing engine Timeline's finite visual projection. ComboBox still owns no timer, clock, debounce, provider timing or semantic easing. Resolver inputs, explicit commit source, decisions, option identity and synchronous behavior remain unchanged. This is no ownership exception and no independent implementation authority.

**FORBID-A5.** No animation of selected-value meaning, inferred commit, delayed resolver call, private time source or duplicated editing/presentation engine.

### Candidate D — HAL-210, after INV-E2's existing text

**INV-E3: Shared Value-Entry Text Presentation Only.** Only an already active Slider text-entry region may consume HAL-101 section 8.4.6 after its ownership admission. This narrowly excepts INV-E1's time-based-state prohibition only for the existing bounded nonsemantic text/caret projection. INV-E2's prohibition of internal timers/clocks and semantic easing remains. Pointer/keyboard scalar adjustment, domain/clamp, label alignment, edit entry, immediate value emission and existing explicit commit/cancel policy are unchanged. Centered text does not become eligible for left-aligned P6/P7 presentation.

**FORBID-E3.** No delayed value, scalar interpolation through the editor channel, new host clock, changed alignment or duplicate TextField engine.

### Candidate E — HAL-212, after INV-A3 and before Invariant Class B

**INV-A4: Shared Value-Entry Text Presentation Only.** Only an already active SpinBox text-entry region may consume HAL-101 section 8.4.6 after its ownership admission. INV-A3 continues to prohibit debounce, delayed commits and animation toward numeric values; its timing exclusion permits only this existing engine-owned finite text/caret projection. Increment/decrement, numeric domain, parsing, alignment and exactly-once explicit emission remain unchanged. Centered text does not become eligible for left-aligned P6/P7 presentation.

**FORBID-A4.** No numeric value smoothing, timing-dependent stepping, hidden commit or duplicated TextField engine.

### Candidate F — HAL-276 section 3, after INV-276-ARCH4

**INV-276-ARCH5: Shared Inline-Entry Presentation.** Only the current single-line inline text-entry region may consume HAL-101 section 8.4.6 after lawful ownership admission. TagInput continues to reuse the same editing/text presentation implementation and must not draw an independent caret or reshape substrings. Current chip layout and inline origin/viewport qualify every consuming Paint; changed chip inset, line arrangement, ghost completion or source association that cannot preserve the exact admitted presentation snaps canonically. Tag creation/selection, popup behavior, filter and ghost-completion semantics remain unchanged. This addition does not legalize a host-owned Widget or activate a multiline transition.

**FORBID-276-ARCH5.** No transition across chip reflow, animation of ghost-completion or tag meaning, reused old session source, or new tag-specific editing engine.

## 6. Conflict and decision matrix

| Owner | Exact current constraint | Disposition before implementation |
|---|---|---|
| HAL-002 section 3.4 / HAL-002A section 2.2 | No Widget owns/borrows another; tree ownership permanent | Concrete current ownership conflict in section 3 must be resolved by supervisor through a compliant owner admission. No exception proposed. |
| HAL-101 section 2.3 and 8.4.1-8.4.5 | Embedded and other-widget exclusions | Candidate A is an explicit, limited future exception; existing exclusions hold until accepted and technically qualified. |
| HAL-048 accepted Contract | P7 helper only for admitted TextField scope | Candidate B adds the named composite scope without changing shaping or representation. |
| HAL-021/042/354 | One Timeline/time/Update; read-only consuming phases | Candidate A preserves ordering and uses no new timing/phase mechanism. |
| HAL-087 | Tree ID plus actual concrete mount, no forged IDs | Candidate A requires real owner/session lineage; no topology or token API selected. |
| HAL-328 / PM-014 | Framework Capture; existing geometric forwarding/cache/exit cleanup | Preserve requirements; neither is a new motion admission or constitutional exception. |
| HAL-201/206 | Resolver owns semantics; no internal timing | Candidate C makes the visual-only timing exception explicit; resolver policy is protected. |
| HAL-210 | Reuse embedded editing; no time-based semantic value state | Candidate D confines the exception to text-entry projection. Centered content remains static. |
| HAL-212 | No delayed commits or animation toward values | Candidate E preserves numeric law and confines presentation. Centered content remains static. |
| HAL-276 | No text reimplementation; existing embedded/direct delegation | Candidate F preserves reuse but does not resolve direct Widget ownership by assertion. |
| HAL-109/107 and ActionPalette owner | Separate multiline/custom query editors | Not admitted by this packet; no surrogate per-widget engine. |
| PM-020 / HAL-097 / HAL-363/364 | Proposed/inactive portions do not grant new authority | No promotion or reliance as governing permission. |

Required supervisory decisions are bounded: accept or reject these exact subordinate scope/timing clauses; resolve the concrete sole-ownership conflict; and supply the narrowly admitted owner/session/geometry integration contract before engineering. No alternative architecture is selected here. This packet does not claim that embedded content motion is already possible by changing a boolean.

## 7. Minimal future acceptance oracle

After explicit governing and technical admission, use one source-qualified focused owner smoke covering the intended paths, followed only by a necessary compilation check and JC native visual evaluation:

- Ordinary PropertyEditor/TreeView/agent TextField retains default behavior and explicit plain opt-out without factory-specific enablement.
- Each admitted composite uses the same shared policy, actual routed text Capture, its real input region and one engine Update. Host popup/track/step/chip state is not substituted for editing eligibility.
- A qualified left-aligned entry proves P6 60 ms and P7/P8 bounded range behavior; navigation proves its existing 65 ms rule. Centered numeric content remains canonical unless separately admitted.
- Text/value/selection/history/clipboard/IME and resolver commits settle immediately, independently of visual samples; no-op/rejected operations and repeat retain their existing policy.
- Actual source/session or host replacement, edit exit/re-entry, Capture loss, IME, reflow/scroll and unsafe geometry cancel old presentation without successor inheritance. Same-instance layout lease preserves mount identity.
- Plain, excluded and nonediting paths create no motion-specific source/handle/demand. No broad suite or native-quality claim follows from a source assertion.

Nearest existing proof surfaces: src/widgets/text_field.rs text_field_default_motion_smoke; ComboBox's colocated joined-Capture test; src/tests/slider_value_field_side.rs numeric-entry tests; src/widgets/tag_input.rs colocated tests; src/widgets/cell_editor_factory.rs factory tests; src/tests/property_editor_intent_deferral.rs; src/tests/property_editor_shared_hts.rs. New exact test names or execution are not claimed.

## 8. Rebound source bindings

All hashes are SHA-256 of the inspected full source; no source changes were made by this unit.

| Source | SHA-256 |
|---|---|
| AGENTS.md | 66d3a0842f60bf12b34382b20b877a19dfa778e0a2dac972d3c126e3ad6f13a5 |
| PRE-FLIGHT.md | 12f1bfecccbac7170a88aaa2d55a5c176686d251b40d25bdeb97258b86087636 |
| docs/ENGINEERING.md | 24e9edcccf85d2b0db2f4dac905c943fc234fd217df691e981814c391906b624 |
| PROJECT-ENTRY.md | 1491b06f1fb510ac32663960f154d50d1fdd57d8e98d5be60310052f24cc7e39 |
| HAL-002 | 8b1c3f3217ecfffb7b06502dce17e70984887f403afba59d023bacfed56f46db |
| HAL-002A | f6ab1927a311c5945bc224860d642834d4edde5c3371ead6a0576d8ffb05cc56 |
| HAL-101 | a1e1b8fceb87de6ad5cf4c521fde2d2b411725ff53f183438a1b48eecac2571a |
| HAL-048 | 6d7a7f4cacc498cb7b47d02c84fba83639b6e3c45310978cb5ab02c17146420e |
| HAL-052 | 28a8bc8fb5b341304dae72ab45b1caf1fc673997df8ef123b95e95834ba62d3e |
| HAL-021 | 9525070acf533edff216e610876b88d20fc7c88d73d5aa98f7518cce01a26e6b |
| HAL-042 | 6950bc5d9d4c17559a592b6ea756b7610e3059f55c4f4f4844f674a013d848c0 |
| HAL-087 | 08590dcdc8d4a659ecd56f70c118c7e2fd4633c7ebbc20f090b9e6ca17085a80 |
| HAL-328 | 81ee5ab37cfb94561941e90ac9f0ccc071f8d100aeab8a21decd8e2924005027 |
| HAL-354 | a142760ba2e9ac44650735101559b1e2ad63513c541388225143c6634a0d8cfe |
| HAL-201 | c4bf2a9656f5420b0cca2504069b4f35c0a8d10c8da560d312c2f460479c6e08 |
| HAL-206 | 2c8903dfa5c2175d095a0b2698447a50681f4c3c530322230114302f58e3e5b1 |
| HAL-210 | 137b58aa03432c6cf0758785b8ca272d28f94619bf5023506bee7c56927c1ef5 |
| HAL-212 | 998287637c27721cdc3206cdbff2559ad0313b283f759e9c521184f696bf19f7 |
| HAL-276 | 5c9520a70a276156bbf60ff5a8ce48aa8240bbb9ce3293f8e3fa356ff3055d0b |
| PM-000 | 5eb3df46fe0306ee84fc004b408e608ecdf7b7304716cce822b8e122cc56931a |
| PM-014 | 64ccd5e0f1e800e082055b863f39299c1a38aa7d65e9c5a467150c631e4eaa7e |
| PM-020 | db0e37a9dcb2e8422cdb1d53cfc0011626f2332626619dbda5a341b63599d89b |
| src/widgets/text_field.rs | dea11f91fab97dd8ba0903978f41370710a8da0c7f16aba8f4169adf4d13b3c3 |
| src/widgets/combo_box.rs | 6c4261b6eaa719e85a415cb23c298901eca02ad33431526bc664295fee68cef1 |
| src/widgets/spin_box.rs | 44a47afdaeed0fbb912a6298dafd6804f0876e6ecf94d432dca15272b562e3fa |
| src/widgets/slider.rs | 055df006f7b3e23d31b02b053bd54fbdca8bd95418fc9624191b0d1e9aff4b73 |
| src/widgets/tag_input.rs | 952fc905f6fc1cb1f330a2b528f30d6e69bfce0edf174a5a2860328cf06695f6 |
| src/widgets/cell_editor_factory.rs | 34d56289a9813adc62b8d6b250edf282525b3eb6bb42d44dcc9724b58a39a6aa |
| src/agent/widget_factory.rs | 2cac40e340884da4594778e4ba1a21e46d5f41d0432a0918e44517c47e32c86c |
| src/engines/cell_mechanics/mod.rs | 72acf92e89904ab6d806e6d5a6be0eda930da03e530a370991fe2bec0cfc6234 |
| src/widgets/property_editor/body.rs | 2adc4362dd93798d4d44d2f81294c7b16022fbc21986c4bc16a53548a04c82a5 |
| src/widgets/tree_view/body.rs | 2a9a47fdf3a261e3c4196353dfbc1ae793f604f8a067645347e869da44d03e5d |
| src/widgets/list_view/body.rs | eed0c98f5aa6adc01fa3612d9ffefe758afb7aec355fea1673bc91030148f229 |
| src/widgets/tabular_view/mod.rs | c6a62190dc83960994c1f2246269db02fcd4c12d72505ba7ebb78b77cf9f9dea |

The two existing target-eligibility proposals, G1 implementation/contracts, TextField, examples, Appearance and PM sources remain untouched. No test or native result is produced by this document-only approval boundary.
