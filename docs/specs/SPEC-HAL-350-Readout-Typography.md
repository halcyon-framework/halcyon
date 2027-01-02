# SPEC-HAL-350: Readout Typography

**Status:** Active / Binding
**Layer:** Visual Primitive / Dense Readouts
**Scope:** `StatusGrid` and `KeyValueStrip` label/value typography
**Depends on:** SPEC-HAL-002, SPEC-HAL-092, SPEC-HAL-096, SPEC-HAL-096B, SPEC-HAL-332

---

## 1. Purpose

Dense readouts need field labels that remain subordinate to their values without becoming illegible metadata. `StatusGrid` and `KeyValueStrip` are the owners of this label/value presentation. Consumers must not reconstruct their geometry or wrap each field in separately styled text widgets.

This SPEC establishes one shared Halcyon-owned typography rule for both primitives.

---

## 2. Typography Model

Readout typography derives from the active theme's base font size:

- field labels use `(base_font_size - 2).max(10).round()`;
- field values use `(base_font_size - 1).max(11).round()`.

Under Halcyon's canonical 13px compact typography, labels resolve to 11px and values resolve to 12px.

Field labels use the theme's muted typography color. Field values use the theme's primary typography color. This preserves the status/inspector hierarchy required by `SPEC-HAL-332`: labels remain visually subordinate through both size and semantic color, while values remain authoritative.

---

## 3. Invariants

- **INV-350-OWNER-1:** `StatusGrid` and `KeyValueStrip` consume the same owner-defined label/value typography rule.
- **INV-350-THEME-1:** Label and value sizes derive from the active theme typography baseline; consumers do not provide raw sizes.
- **INV-350-HIERARCHY-1:** Labels remain smaller than values and use muted typography; values use primary typography.
- **INV-350-SELECTION-1:** Paint and read-only text-selection hit regions use the same resolved font sizes.
- **INV-350-GEOMETRY-1:** Typography correction does not transfer readout geometry, hit-testing, or paint ownership to consumers.
- **INV-350-CLIP-1:** Readout label clip regions must be at least the active label font metrics line height, and any owner-side label clip adjustment must preserve alignment between paint and read-only text-selection hit regions.

---

## 4. Forbidden Behaviors

- Adding per-consumer raw font-size or color knobs to readout items.
- Reconstructing `StatusGrid` or `KeyValueStrip` field geometry in a consumer to restyle labels.
- Using disabled or placeholder state to encode ordinary field-label hierarchy.
- Resolving paint and selection text with different font sizes.
- Making label typography application-domain-specific.

---

## 5. Verification

Mechanical tests must prove:

1. `StatusGrid` and `KeyValueStrip` paint field labels with the same theme-derived size and muted color;
2. both primitives paint values with the same theme-derived size and primary color;
3. label size remains below value size;
4. `StatusGrid` label clip regions cover the active label font metrics line height;
5. existing finite-layout, tooltip, tone, overflow, and read-only selection behavior remains intact.

## 6. Compact configurable status and label–value readouts — owner adoption, 2026-11-29

JC approves the generated Light/Dark reference concept and explicitly requires the actual reusable controls in the current Starter. This is a new closed readout family, not a modification of StatusGrid, KeyValueStrip or ReadoutTable. Preserve every existing API, typography and read-only selection behavior of those widgets. The previous prohibition on raw size/color customization in §4 continues to govern those existing two dense readout families only; the new explicitly configurable surfaces are admitted below.

### 6.1 Content and geometry

Add public concrete widgets StatusBadge and LabelValueReadout in the existing widgets::readout family, with a shared private implementation of their common content/appearance/activation mechanics. Expose ordinary construction with text and optional icon for StatusBadge, and label/value strings with optional icons for LabelValueReadout. Both have ordinary value/content setters which retain the mounted identity. No application data binding, status inference or interpretation of strings; the app owns content and its semantic role. Badge is one content region. Readout is one horizontal surface consisting of a left label region and a right value region, contiguous with no gap, one common outer contour and optional shared seam. One actual widget and one interaction owner per complete surface, not a pair of separately active buttons. A label or icon may be absent; do not reserve an empty phantom region.

Use existing theme typography, semantic colors, density, registered icon rendering, text engine, RectF, clip and snapped physical edge helpers. Default compact natural height 20 logical px at the ordinary 13px typography, with height derived from actual configured font metrics and vertical padding when those need more room. Default label and value text approximately 12px, 4 logical px outer radius, 5px horizontal padding per region, no giant fixed widths. Natural widths follow measured text/icon content; allocated/fixed sizes are honored through ordinary constraints and clipping/ellipsis, never fabricated layout. Value can be wider/longer than a number. Actual label and value have a common text baseline; keep one outer border, no double seam, no separate rounded inner pills. Geometry is stable across hover/press/disabled/selected appearance transitions. No custom GPU pipeline, texture, offscreen target or material introduced for this family.

### 6.2 Configurable appearance

Use the existing core::appearance types and standard state vocabulary, not a new styling registry. Add closed typed ReadoutMetrics (region padding, font sizes/weight, optional icon sizes, optional fixed region width/height and horizontal alignment), ReadoutRegionPaint (fill Color, content Color), ReadoutPaintValues (label/value region paint, shared exterior radius, optional AppearanceStroke border and seam), and complete ReadoutAppearance values (metrics; resting, hovered, pressed, disabled, selected; optional existing AppearanceStroke focus cue). These are concrete configuration values of the new family, resolved against the actual active theme when defaults are used. Both widgets expose a validated instance appearance setter/builder accepting these values and retain explicit configuration across theme changes; default configurations follow the active theme. Reject nonfinite/negative geometry or invalid color/stroke values using existing appearance validation conventions. A status badge uses one region, with no artificial second region. Reuse existing ButtonPaintCase and the existing component-state precedence and framework appearance facts, extracting only the common state selection/activation helpers where necessary. Do not pass these new widgets through a false BUTTON_BODY selector or claim ButtonAppearanceContract is already universal. No CSS-like rules, generic appearance registry, new renderer state or raw handler hook.

Default semantic variants use existing Neutral/Info/Success/Warning/Error roles from cell_source::Severity, restrained theme-relative fills and contrast. Semantic role and content are independently supplied, never derived from text. A split readout's label area uses muted semantic-colored fill, contrasting text; value area uses neutral content surface and primary text. Status Badge uses lightly tinted fill with semantic text/border and optional existing icon. Both Light/Dark defaults, independent region colors, exterior shape, border, seam, metrics and all admitted states can be customized per instance. Exact default palette is a Primary-selected initial candidate for visual review; preserve the approved principle and do not copy the bright saturated reference screenshot. Existing focus/capture authority remains framework-owned; selected is an explicit application fact and never an implicit toggle.

### 6.3 Interaction

Passive by default. Optional on_click supplies one programmable discrete activation for the entire surface; no hidden filter, value mutation, menu action or selected-state mutation. Passive surfaces may show configured hover feedback but have no action, keyboard focus or capture. Interactive surfaces use HAL-112's ordinary qualified pointer press/release/first-exit-disarm/cancellation, matching PointerId and disabled semantics, existing keyboard activation and actual focus cue under HAL-328. Reuse the real existing ButtonPointerActivation helper and existing discrete activation state semantics by a narrow private shared helper extraction if needed; preserve Button behavior and all current input ownership. No copy of an entire input router, synthetic event, separate hit owner for each region, or new capture mode. Selection is application-supplied, independent of availability/activation. Handle ordinary disabled/retired/capture cancellation through existing widget lifecycle. Genuine touch activation only through the already admitted action transport and cancellation contract, not an inferred Mouse sequence or a new gesture recognizer. No asynchronous mutation or callback during paint/layout.

Interactive compact readouts participate in the common discrete activation state defined by SPEC-HAL-425B; passive readouts retain their existing role.

### 6.4 Current application admission and proof

Replace the four current Task Planner caption/value Label pairs completely with four mounted LabelValueReadout widgets in one compact leading header row: Total 24 (neutral), Today 6 (warning), Overdue 2 (error), Completed 10 (success), with actual live values from existing summary projection. Use the approved two-region layout, natural width, 20 logical px target height, compact spacing. These four are passive unless JC separately defines an action; do not make them filters automatically. Remove the redundant in-content Task Planner title entirely (already explicitly requested), no empty spacer or fake wordmark. Preserve the real window title, theme switch, toolbar/footer, all existing app operations and already assigned corrections. Update mounted readouts from the existing application update path, not by replacing the screen or all widget instances. No duplicate Label pairs. Both starter app deltas remain identical and local-source isolated until coherent registry admission.

Test actual ready Light/Dark appearance and live values, no clipped/oversized text, custom radius, padding, size, icon, per-region colors and each configurable state, real passive versus action-bearing semantics, exactly-once callback, drag-out/cancel/disabled/repeat, focus cue, retained identity, unchanged existing readout and Button behavior. Use focused tests and existing actual native/Web rendering path, demonstrate both new reusable families with meaningful configured variants, not a fake image or application-specific painted chips. Do not re-run unrelated qualification or introduce a new public renderer abstraction. This section is the precise selected implementation contract for the already approved design and current Starter correction. The user's current priority explicitly includes it; do not defer until after Starter.

## 7. Compact readout color clarity — 2026-11-29

JC rejects the excessively washed-out current compact readouts. Supersede only the initial default palette candidate of §6.2: non-Neutral StatusBadge and the label region of non-Neutral LabelValueReadout use the actual active theme semantic color as their full-color resting fill (Info, Success, Warning, Error), with independently selected high-contrast black or white foreground, whichever has greater contrast against that actual fill in linear-light relative luminance. Neutral retains its subdued neutral treatment; the split value region remains a neutral surface with primary text. One restrained shared border and seam, ordinary hover/press/disabled/selected/focus state precedence, no second pill or saturated whole split surface. On semantic labels, hover and press may blend the semantic fill toward theme primary typography by 0.08 and 0.18 respectively; resolve contrasting foreground for each actual resulting fill. Disabled uses the existing neutral surface and muted content. Explicit instance appearance overrides retain exactly their previous semantics. No change to metrics, geometry, older dense readout families, actions, or global theme defaults. Prove actual Light/Dark readable, perceptibly stronger semantic distinction in TODO's four live readouts, including retained change-only paint invalidation.

## 8. Restrained semantic readout color refinement — 2026-11-29

JC rejects the §7 full-strength semantic resting fills (and harsh neutral black/white label content). Supersede §7 only in the semantic region color recipe, retaining §6 configuration and all existing interaction, metrics, neutral value region and explicit custom appearance semantics. For each non-Neutral label region (including single-region StatusBadge), resolve the actual theme semantic color. In linear-light Color interpolation, resting fill = mix(base0, semantic, 0.38 Light / 0.18 Dark); hover and pressed blend this resting fill toward semantic by 0.08 and 0.18 respectively. The semantic label foreground starts from semantic itself; preserve its hue by the minimal linear-light interpolation toward a neutral black or white endpoint that provides at least 4.5:1 actual relative-luminance contrast against each resulting fill. Choose black for Light, white for Dark when feasible; if that endpoint cannot reach the threshold, use the endpoint with greater contrast. This is a pure bounded calculation on existing Color values, not a new state/appearance authority; use the same narrowly shared private contrast adjustment for the admitted HAL-391 §18 full-surface Bool mark. No hardcoded black/white label substitution where a legible semantic-colored foreground is possible. Border and seam = mix(base0, semantic, 0.45) for semantic roles; selected retains existing selected border/value behavior; disabled retains neutral surface and muted content. Neutral label/value and all previous metrics, geometry, paint-only invalidation and older readout families remain unchanged. Prove actual Light/Dark rendered contrast and visual distinction, and retain the existing exact custom appearance contract. This is a visual-review candidate, not JC acceptance.

## 9. Value-first split readout hierarchy — 2026-11-29

JC's current visual review rejects label-first salience: the figures are the information; the captions describe them. Supersede §8's semantic label recipe for the split LabelValueReadout default only; keep §8's StatusBadge single-region behavior and all explicit ReadoutAppearance overrides untouched. Use one neutral subdued label region and a semantic-colored VALUE region. All four TODO indicators, including Total, have the same typographic hierarchy, compact natural-width composition and exact 24 logical px default split height, matching the actual TODO ListView row. No fixed value width that clips growth; value size measured from actual content. Retain existing label padding; value padding horizontal 7 logical px, existing vertical padding, centered value. Label font size max(theme.typography.font_size - 1, 11), Regular; value font size theme.typography.font_size + 1, SemiBold. Use actual text shaping/measurement with the selected weights; preserve baseline alignment, one surface, existing radius and optional shared seam.

For split defaults, base = theme.colors.surfaces.base0, secondary = theme.colors.typography.secondary, primary = theme.colors.typography.primary. Neutral label fill mix(base, secondary, 0.06 Light / 0.08 Dark); neutral label content secondary adjusted only as necessary for 4.5:1. Value fill mix(base, semantic, 0.24 Light / 0.16 Dark), where semantic is secondary for Neutral and the existing severity color otherwise; value content starts from primary for Neutral and semantic otherwise. Use §8's same minimal contrast adjustment toward a neutral endpoint for at least 4.5:1 against the actual fill. The value region, not its caption, gets the semantic hue. Use one restrained neutral shared border/seam mix(base, secondary, 0.28). Hover/press only for the existing admitted feedback cases: value fill moves toward semantic by 0.08/0.18 respectively, resolve foreground against resulting fill; keep the neutral label restrained. Disabled uses base and muted content in both regions; selected retains existing explicit selection authority, semantic border and value emphasis, with contrast recalculated. No implicit action or filter. Preserve previous custom metrics, validation, older readout families, content updates, theme replacement and paint-only invalidation for equal metrics. StatusBadge continues to use §8 rather than inheriting split-only numeric hierarchy.

Verify real 24 logical px TODO rows and readouts, actual four visible values (including Total), semibold/value-first distinction, natural-width growth without clipping, both themes and current live count updates. This is Primary's selected candidate responding to JC's explicit review; actual visual approval remains open.

## 10. Common control baseline correction — 2026-11-29

JC observes that the current compact split readout text sits too low. The existing private compact implementation derives the shared baseline from run.height minus ascent and omits the canonical theme baseline correction. Apply HAL-092 §8A and HAL-092A, not a new optical law: use the actual admitted content-independent styled font metrics for each present text region at its configured size/weight (existing metrics_styled path), common ascent = maximum ascent and common descent = maximum descent; derive one shared baseline through compute_control_text_baseline_y over the common vertical content interval [outer.y + max(present region top paddings), outer.bottom() - max(present region bottom paddings)], applying the existing theme typography.baseline_offset exactly once in the canonical helper. Each actual drawn run receives text-top = common baseline minus that run's ascent, including ellipsis; preserve common baseline and individual horizontal allocation. Do not substitute line height or run.height, current glyph-ink union, per-caption/number correction, new platform correction or magic offset. Icons retain their independent content-rect centering. Preserve the existing 24px default split height, typography hierarchy, explicit custom metrics and ordinary constrained clipping behavior; correct natural size only where required by actual configured metrics and existing geometry rules. The same canonical shared machinery applies to a single-region badge. Verify actual Light/Dark native and WASM text, common baseline with labels containing descenders and changing values (including digit count changes), finite constrained bounds, custom metrics, current platform/theme offset and stable baseline under content-only change at unchanged font configuration. Do not change global typography or older readout families. If existing canonical correction still yields visible misalignment, report the measured residual; no invented optical correction.

## 11. Checked retained content projection - 2026-12-25

**Status: Binding, additive integration.** The existing StatusBadge text and
LabelValueReadout label/value content can be projected through the checked
WidgetTree operations specified in
[HAL407 sections 15-16](SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md).
They reuse the existing ordinary setters, concrete mount admission and
retained invalidation. Equal UTF-8 content preserves storage and state; changed
content reports local layout because intrinsic text measurement may change.
The compact readout remains one retained surface and one interaction owner.

The application still supplies content, severity and selected state
independently. These operations do not change appearance, metrics, icons,
actions, activation, enabled state, label-region presence or baseline policy.
They emit no action and introduce no data binding, observation or frame
request. The existing ordinary setters and older dense readout families retain
their prior contracts. Qualification belongs to HAL407's checked-operation
proof and does not claim new visual acceptance of the existing palette.

## 12. Shared desktop defaults (2026-12-29)

**Status: Adopted / Binding.** This scopes the default measurements and
ink in §§2–3 and §§6–10 to the HAL-012 desktop design. Keep readout owner,
hierarchy, interaction, shared baseline, active metric fit, accessible
text, retained content and explicit ReadoutAppearance precedence.

For StatusGrid and KeyValueStrip use the same label and value rule.
In the three stock densities use the base text size for a Medium value
and one less for the Regular label. Resolve labels through secondary
and values through primary ink, keeping semantic content and actual
font fit. Use the same real bindings for overflow, natural size,
selection, baselines, tooltips and paint. A key-value row uses 22 with
one bottom seam in regular arrangements that own such a row. A unit
slot is 44 where a distinct unit exists. Do not split a string into
value and unit. Do not turn horizontal strips into vertical tables.

Use the 18 high status tag role with 6 horizontal padding, radius 1
and an 11 SemiBold caption for a stock StatusBadge. Keep actual fit for
larger content and explicit icons. Use tinted semantic backgrounds with
their corresponding readable text and edge. A generic message level
does not imply an alarm priority or offline status. For a split
LabelValueReadout keep the measured 24 Regular height, value-first
hierarchy and common baseline in §10, with square shared seam, radius
2 and restrained desktop ink and fills. Preserve presence, content and
appearance checks. Retain the no-op, current severity and availability
semantics, real action, single surface and focus ownership.

## 13. Status marks, priority and measured value with unit (2026-12-30)

**Status.** Binding additive adoption. This extends the readout family beside StatusBadge, LabelValueReadout, StatusGrid and KeyValueStrip without changing their meaning, defaults, interaction or appearance precedence. These three new reusable displays are individually composable passive widgets, not command surfaces. They own no product state, animation, focus, Capture or hit target. No hidden semantic owner or application paint callback. Use the existing readout content and font validation, theme and logical-pixel rules. Saturate tight allocations and clip to actual bounds. Ordinary standalone instances and constrained hosts must use the same presentation. No local painter in a consuming application.

### 13.1 StatusMarker

A status marker shows a small filled or outlined mark from the existing typed Severity. Neutral uses muted ink. Desktop status squares measure 8 by 8 within the allocation. A plot key uses the authored series ink and a 6 by 6 mark. Share its ink resolution with the existing sampled series. An explicit series color is data, never a choice of theme geometry. Leading semantic marks inside List items and a standalone marker use the same stock presentation. Markers accompany explicit readable information. A change of severity, outline or series ink within unchanged metrics requires local paint only.

### 13.2 PriorityBadge

The application can explicitly use a typed presentation of priority. Critical is a square with the figure 1, warning an octagon with 2, advisory a ring with 3. Use the existing alarm and advisory palette roles. The visible badge is 16 by 16 in Regular, with 1.5 ring and a centered Bold numeral at the small caption size. A declared contrasting treatment on a solid alarm background preserves a visible shape and legible numeral. No automatic priority from value, Severity, index or caption. The shape and numeral must be distinguishable in either palette. Use stock geometry, icon and text owners. These data displays do not register ad hoc product icon identities, infer availability or change the unrelated StatusBadge.

### 13.3 ValueReadout

A scalar value with optional unit is one display with two actual measured text regions and a common baseline. Value and unit are separate caller-provided strings. Do not parse a combined label. The unit is secondary and has no reservation when absent. In Regular use a Medium tabular value in the summary, intermediate or large typographic role (20, 24 or 30 logical pixels at the standard base) and a 12 unit. Resolve roles through the theme with the regular control metric and baseline rules of §10. Use a six-pixel gap when both parts are present. Keep natural width, constrained fit and baseline from the same measurements. Preserve source strings across clipping and palette change. Refuse inadmissible content before replacing valid retained data. No raw consumer font or color knobs.

An optional explicit warning or critical emphasis fills only the value, in bounds, with the corresponding readable contrasting ink. It never sets priority and never colors the unit. Domain logic and accompanying non-color cues remain with the author. Changing emphasis is a paint change. Setters for content and presentation report an actual difference. Identical inputs are inert. In a stable allocation keep update work local and avoid an unrelated full hierarchy layout for each sample. Respect actual measurement changes. No introduced frame polling or second layout pass.

### 13.4 Proof

Exercise different public integrations, constrained and natural geometry, missing units, equal inputs and rejected input, palette flips, metric changes and noninteractive containment. Verify the three distinct alarm shapes and their actual numerals, use on a solid alarm, outlined and filled status, an independent series key and baseline equality of a mixed-size reading. Preserve the existing readout tests and selection, status and command semantics.

## 14. Explicit dense readings in ReadoutTable (2026-12-30)

**Status.** Binding additive adoption. Use the existing retained ReadoutTable for a bounded read-only set of measurements. No data editor, separately mounted rows, second selection system, custom paint hook or snapshot of a virtual list is involved. Keep every no-option constructor, appearance, overflow, data replacement, selection and clipboard contract.

Admit an opt-in dense table with a stock DensityMode. Read geometry and typography from the ordinary density recipe and the active palette. All supported stock densities retain their meanings. Use the density's list row height for the band and each row, with the regular control text size and the next smaller heading role. The default Compact, Regular and Comfortable row heights are 20, 24 and 28 respectively. Heights include the one-pixel seams. Column widths remain proportional to the caller's supplied bases. Reserve no phantom column or external gutter. Clip to the allocated table, including under fractional, narrow or short offers. A title band, alternating neutral data rows, shared single seams, semantic faces and text use the current Light or Dark theme, with the same metrics. No raw consumer font or palette knobs.

Expose a typed means to declare trailing-aligned numeric columns with corresponding heading alignment and to supply an explicit directional and semantic reading in a cell. Keep authored precision, missing text and unit columns separate. Share the numeric readout's authored direction, tone, formatting and role logic with ValuePresentation. Do not infer limits, units, meaning, selection or alignment from strings. A solid warning or error face is confined to the specified cell and paired with its visible independent cue. It does not color the unit, adjacent cells or row. No user-drawn edges or labels.

Use one resolved table geometry for layout, overflow, region lookup and paint. Respect existing read-only text interaction when enabled. The actual displayed text and fitted origin, run metrics, hit regions, drag, current selection, refreshed text and copy must agree, including right-aligned and marked cells. Do not treat ink or a marker as an input target. Preserve clipping and positional keys. Use existing theme typography and owner text selection. Replacement keeps the widget identity.

Verify different bounded data and column counts at simultaneous densities, all header and data edges, measured numeric alignment, null and ordinary text, explicit semantic contrast, changed rows and current read-only selection in either palette. Include unchanged ordinary construction, tight, fractional and nonzero-origin geometry and an independent public example.

## 15. Row values (2026-12-31)

**Status.** Binding additive scope. Use the existing ValueReadout for a dense row reading as well as a large value. Expose a row treatment without adding a variant to an exhaustively matchable public enum. Preserve all ordinary construction, emphasis, measured content, unit, common baseline, content validation, invalidation and identity behavior. Keep the existing size selection effective when the row treatment is absent.

A row reading has a trailing value in the ordinary body size with tabular figures and a separately authored optional unit. Use the stock table's explicit directional marker and semantic tone machinery. Keep the authored value separate from the marker. Never parse an alarm out of text, infer priority, read a provider or copy a table painter. Share preparation, measured runs, direction, contrast and clipping with the existing numeric face where applicable. Use a single neutral owner for shared data and resolution, retaining existing public imports. In row mode constrain the semantic face to the allocated reading region before any unit. Keep value padding on both edges, the unit outside the fill, the complete natural advance in measurement and the same physical baseline. Preserve the allocated role under clipping and both palettes. Ordinary and missing text retain neutral material unless explicitly marked. The widget is passive. Direction is an independent opt-in, with a changed-only setter. Use the existing visible direction vocabulary. Preserve previously authored values and all three existing display sizes when the option is absent.

The caller may explicitly supply a leading row caption. This is the vertical key-value arrangement of §12. In Regular use a measured 22 minimum with one bottom seam for a keyed reading. Use the same theme-derived secondary label and primary value hierarchy as the other dense readouts. Resolve key, value and unit on the same baseline with disjoint allocation, retaining the trailing value at natural advance when possible and clipping the key before it can collide. For either row arrangement a present unit occupies a trailing slot of at least 44 logical pixels, expanding if required by the actual measured unit. Keep §13.3's absence rule and six-pixel value-to-unit gap when both exist. A key and its seam are absent in the plain, unkeyed arrangement. Keep heading, key, value and unit explicit. The new row is an opt-in arrangement of one existing passive scalar display. It cannot change KeyValueStrip or StatusGrid layout, selection or accessibility, or introduce a table or collection into ValueReadout. Verify unit edge alignment across unequal strings, keyed and unkeyed cases, one seam, stable equal inputs, real narrow caption clipping and custom typography.

Verify short and long values, nonzero origins, fractional scale, empty units, both directional marks, plain and marked text, equal and effective updates, measurement, cross-palette continuity, extremely narrow allocations, neutral unit and error or warning contrast on a live surface. No new product-specific widget or paint parameter.

## 16. Optional shared unit column for scalar rows (2026-12-31)

**Status.** Binding additive scope. A ValueReadout may opt into a trailing unit column through the consuming builder `with_unit_column()`. In row mode this keeps the same minimum 44 logical pixels and the same six-pixel gap after a present value even when there is no unit. Only actual unit text is shaped, measured for expansion beyond the minimum and painted. Use the same allocation in natural measurement and bounded paint. Retain the common baseline, value padding and clipping priority, with the caption giving way first. Reserve no gap without a value. The option alone does not select row mode. Without it, preserve the absence rule in §§13.3 and 15. Non-row displays and unrelated widgets remain unchanged.

## Stable numeric typography across semantic state — binding correction, 2027-01-01

INV-350-VALUE-FONT-CONTINUITY. An authored direction or warning/error tone must not change the resolved face, size or baseline of the same numeric value. Ordinary ValuePresentation and the dense row/table numeric role use the existing Medium desktop face for every tone, at the caller's existing size. Preserve the three non-row ValueReadout size choices and explicit theme typography. Semantic state remains visible through its existing solid face, contrasting ink and independent directional cue; it does not select another value font.

INV-350-MARKER-FALLBACK-ISOLATION. Keep the authored value separate from the independent ▲/▼ prefix during shaping. A missing marker glyph may use the existing fallback path for that marker only; it cannot force fallback of the authored value. Do not replace fonts, remove the marker, substitute another directional vocabulary, fabricate glyph IDs or combine glyphs from different faces into one falsely bound GlyphRun. Reuse existing UiText, GlyphRun, text metrics and scene lowering. Shape marker and value as separate genuinely bound runs and preserve their complete measured advance.

INV-350-NUMERIC-TEXT-BASIS. List/cell, scalar and dense-table paths share that prepared numeric basis. The value's resolved metrics determine its existing baseline; marker fallback cannot shift the value. Read-only fitting, painted origins, hit positions, range backgrounds and copied source text must consume the same segmented basis and full ordered source offsets. Preserve the original full displayed source, including its marker, when copying. Synthetic ellipsis text is never source selection. Retain all overflow policies, semantic fill limits, right alignment, unit slots, clipping, narrow/fractional allocations and unchanged ordinary text. No second read-only selection owner, input behavior or public customization surface is added.

## 17. Common trailing edge for ordinary row readings (2027-01-02)

**Status: Binding correction under JC's clarified layout requirement and Primary's delegated technical authority.** In ordinary ValueReadout row mode, the complete value and optional unit form one measured trailing reading. Its default trailing content edge is shared with a unitless textual value; an implicit empty tail of a fixed-width unit column must not move that reading away from the common edge.

**INV-350-ROW-TRAILING-EDGE.** Without explicit with_unit_column(), a present unit slot has its complete shaped unit advance plus the same six logical pixels of trailing inset used by a unitless value. Preserve the existing six-pixel gap between value and unit allocations, value padding, disjoint semantic-fill/unit roles, common physical baseline and caption-first clipping. Use that same measured slot in layout and bounded paint. A missing unit contributes neither a slot nor a gap. Preserve finite, narrow and zero-allocation behavior; do not concatenate authored strings, fabricate spaces, parse units or apply paint offsets.

This supersedes §15's implicit44px minimum only for the ordinary non-column row treatment. Explicit with_unit_column() retains §16's existing minimum44px slot, expansion for actual unit text, empty-unit reservation, slot origin, value padding and gap. Non-row display sizes, typography/semantic state, content validation, invalidation, identity and passive behavior remain unchanged.

Verification uses actual shaped output to establish a common trailing edge for numeric-plus-unit, textual, timestamp, empty-unit and long-unit rows at equal allocations, in both palettes. Preserve the existing baseline, semantic fill, clipping, direction and explicit shared-column checks. The Control Room confirmation and PIC-2041 summary are real consumer witnesses, not special rendering cases.
