# Halcyon Design Rules

**Status** Current advisory screen-design reference, nonbinding.
**Scope** Ordinary desktop screen composition and review in both stock palettes.
**Review baseline** `a42c390c85026adcbee67a4ce4a2792ea8f22226`, 2026-12-31.
**Implementation** N/A for design recommendations. Source observations below do not establish runtime or visual conformance.

---

## 0. How to use this document

[Choose a control](#111-choosing-the-control) · [Review a screen](#22-review-checklist) · [Compare palettes](#18-light-theme-mapping) · [Navigation and help](#25-navigation-command-palette-help-and-guided-procedures)

1. Choose the human task and the applicable design profile before choosing controls.
2. Use the role tables as review references. Resolve actual appearance through the current Theme and component owners, including explicit product styles.
3. Use §22's questions for the named review scope. Reuse relevant evidence and identify missing evidence without treating this document as a new verification procedure.
4. The Constitution and adopted owning SPECs prevail for appearance as well as behavior. MUST, MUST NOT, SHOULD and MAY below express local advisory review criteria only. They neither amend a SPEC nor authorize implementation.
5. The boards supply design examples. Where a board differs from an adopted contract, the contract wins. §24 records seven recurring distinctions.

| Reference | Status and scope |
|---|---|
| [Constitution](specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md) and [amendment rules](specs/SPEC-HAL-002A-Constitution-Amendment-Guidelines.md) | Binding ownership and amendment boundaries |
| [HAL-012](specs/SPEC-HAL-012-Theming.md) | Binding appearance within each adopted scope, including desktop Dark, Light parity and subsequent refinements |
| [HAL-208](specs/SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md), [208A](specs/SPEC-HAL-208A-Configurable-Label-Side.md) and [328](specs/SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md) | Binding control-owned labels, current eligible cues, keyboard focus and Capture |
| [HAL-404](specs/SPEC-HAL-404-Application-Chrome-and-Command-Surfaces.md), [414 §8](specs/SPEC-HAL-414-Form-Field-Composition.md#8-aligned-leading-form-captions), [201](specs/SPEC-HAL-201-ComboBox-Widget-Resolver-Driven.md) and [262 §16](specs/SPEC-HAL-262-TreeView-Widget-Surface-Semantics-and-Parity-Law.md#16-persistent-node-checks-2026-12-31) | Binding adopted chrome, measured captions, current-choice and node-check boundaries |
| [HAL-309](specs/SPEC-HAL-309-Documentation-System.md) | Binding documentation status, scope and evidence rules |
| [Theme roles](../src/core/theme.rs), [desktop palette](../src/core/theme/graphite.rs) and [feedback resolution](../src/core/theme/feedback.rs) | Source observations at the review baseline, not additional authority |
| [Control Room](../examples/control_room/README.md) | One application composition with fictitious data, not a universal shell or a conformance certificate |

References retain their declared status and adopted scope. Draft or Proposed text does not become binding through a link. A design recommendation has no implementation status to complete. A code observation describes its cited owner, not every platform or consumer.

### 0.1 Relationship to docs/DESIGN-INTELLIGENCE.md

[Design Intelligence](DESIGN-INTELLIGENCE.md), revision 2026-12-10, remains retained legacy source under HAL-309 §10. Use this document for current advisory guidance. The mapping below preserves its useful reasoning without promoting historical source claims.

**Kept from DESIGN-INTELLIGENCE.md** (restated here in checkable form):

| Kept idea | Where it lives now |
|---|---|
| Widget choice follows the human action, not the data type ("What would a human do with this value?") | 11.1 |
| TextField for typed or pasted values (ports, IPs, paths, IDs); SpinBox only when stepping is natural; Slider for "about here", plus a numeric field when exact entry matters | 11.1 |
| ComboBox for named alternatives; two named options are a choice, not a boolean; action menus are not value stores | 11.1, 10.6 |
| Checkbox for a choice applied later (Apply-gated), Switch for an immediate effect; timing must be honest | 11.1, 11.9 |
| Read-only observations use display controls (Gauge, LinearGauge, Sparkline, ProgressBar, BusyIndicator, readouts), never a disabled input | 13 |
| Four layout paradigms: settings rows, forms, dashboards, property editors | 9.6 |
| Content-aware sizing; no equal flex division for mixed content; at most three labeled fields or four compact choices per row | 9.5 |
| Settings rows: label leading, compact control trailing, description under the principal label, control aligned to the principal line | 11.8 |
| Lightest separation that makes structure clear; consistent treatment for equivalent groups | 8 |
| Descriptions beside ambiguous settings; essential instructions not only in a tooltip | 11.6, 16 |
| One required/optional convention per form; the marker is not a separate focus target; required is not an error | 11.5 |
| Messages stay attached to their field without moving the editing target | 11.7 |
| Anti-patterns include storage-driven interaction, misleading timing, column crunch, unbounded gauges, vertical dumps, universal two-option toggles, one paradigm everywhere, isolated demo polish and decoration instead of craftsmanship | 21 |
| Resting appearance must show what can be pressed, edited, selected or only read; secondary actions must not look disabled | 10.1 |
| Ordinary checkbox, radio and Switch cues stay indicator-local when eligible, with the adopted explicit and integrated exceptions | 10.7 |
| Diagnose a defect at its owning layer; fix the framework control, not the demo | 21 |
| A screenshot does not prove behavior; tests do not prove visual quality; acceptance is not an average score | 22 |
| Control-owned labels stay owned by their controls | 11.2 |

For current stock desktop review, use HAL-012's adopted metrics and materials with §§3–7 as a reference. Historical spacing heuristics and future-direction lists remain historical. Applications may use admitted custom styles and a different visual direction. Default control quality and application composition remain separate review subjects.

Preserve realistic content, correct action choice and continuity under resize. Diagnose an isolated control, a shared visual family, a composition and a stale projection at their respective owners. A custom style does not authorize duplicated interaction or state. Plan intrinsic widths, narrow-window overflow and long text before reviewing the final arrangement.

---

## 1. Purpose and scope

This reference helps developers compose and review desktop screens for sustained work with records, measurements, documents and recurring commands. It describes the ordinary stock desktop profile, not the full expressive range of the framework.

The stock profile uses calm neutral surfaces, compact controls and clear task grouping. Docked panes and fine seams are useful for workstation compositions. They are not mandatory application architecture. Product styles remain allowed through the admitted appearance and composition owners.

This document makes no standards-certification, embedding-readiness or platform-accessibility claim. Other screen genres and custom skins keep the same applicable ownership and interaction contracts.

---

## 2. Core principles

These are local review criteria for the chosen stock profile. Section 22 allows Yes, No and scoped N/A without converting recommendations into framework law.

1. **The chrome is neutral grey and never competes with data.** Color is a signal, not decoration.
2. **Stock docked panes share a single 1 px seam.** Apply this grammar to docked workspaces, not every application layout.
3. **Stock depth comes from tone and fine seams.** Detached roots and dialogs retain their owners' shadow policy. An explicitly labelled decorative counterexample may opt into Panel relief.
4. **Data surfaces are recessed.** In dark theme, fields, wells, tables and plots are darker than the panel; in light theme they are lighter.
5. **At most two levels of grouping:** a band, then a rule (or one thin frame). A third level becomes a tab or its own pane.
6. **Avoid nested rounded cards in the stock profile.** Controls use radius 2, checks/chips/tags 1, panes/bands/tables 0. Keep an explicitly labelled rejected nesting sample visibly rounded.
7. **Values are prominent and numeric columns align with tabular figures.** Labels and units remain readable. Scalar row readouts use their measured unit slot, while editable fields use their own passive affixes.
8. **Every measured number carries its unit and, where a limit exists, its limit and state.** An out-of-limit value gets a solid fill plus a shape marker, never color alone.
9. **Reserve the focus accent** (#86c1dc Dark, #126b8f Light) for eligible focus and pending feedback. Use neutral ink for decorative measurement annotations.
10. **Primary actions are neutral** (light grey with dark text in dark theme; dark grey with white text in light theme), never blue. Destructive actions are dark red with a red border; solid red is reserved for the final destructive confirmation and for alarms.
11. **Equivalent stock controls share their owners' visual operations.** Related aligned fields use one measured maximum caption width plus 10, with consistent label sides.
12. **Screens show the user's work, not the framework.** Content is realistic domain content (section 16).
13. **Nothing is clipped, overlapped or left floating.** Every label, value, unit, badge and annotation is fully visible and visibly attached to what it describes.
14. **Density is a mode, not a redesign.** Compact, Regular and Comfortable change metrics. Board captions Standard and Relaxed map to Regular and Comfortable. Intermediate30 remains separate.

---

## 3. Tone ladder and surfaces

Hex values are encoded sRGB role references. HAL-012 owns the stock palette and explicit overrides. Broad stock surfaces are flat. Use [Theme](../src/core/theme.rs) and the [desktop role mapping](../src/core/theme/graphite.rs), not a parallel CSS palette.

### 3.1 Dark theme

| Level | Role | Hex | Use |
|---|---|---|---|
| 0 | Workspace / backdrop | #111213 | behind panes, visible only in seams |
| 1 | Data well | #17181a | plots, trees, readouts, logs, timelines |
| 2 | Field | #1b1c1e | editable values, editable table cells |
| – | Top bar and footer | #1c1d1f | outer chrome |
| – | Pane header | #1f2022 | 30 px pane title strip, tab strip background |
| – | Table row / alternate row | #212224 / #242527 | read-only table body |
| – | Action bar | #222325 | bottom Revert / Apply bar |
| 3 | Panel | #26282a | main working surface |
| – | Toolbar | #222325 | command strip |
| – | Table group row | #2b2d2f | grouped rows |
| – | Menu | #2e3033 | menus and popups |
| 4 | Band | #303234 | section headers, table headers, stepper |
| – | Dropdown face | #34363a | closed dropdown, neutral banner |
| 5 | Button | #3b3d40 | pressable surfaces; hover #474a4d; pressed #2a2c2e |

Rules:

- D-1. In dark theme a data surface (field, well, plot, table body) MUST be darker than the panel that holds it.
- D-2. Editable table cells MUST use the field tone #1b1c1e, darker than read-only rows, so editable columns are visible without hovering.
- D-3. The active (editing) cell uses #141516 with a 2 px inset cyan outline.
- D-4. A focused text field darkens to #161718; a pressed field to #141516.
- D-5. Surfaces MUST NOT be tinted with hue for decoration. Tinted backgrounds exist only for status (section 5).

### 3.2 Light theme

The ladder is inverted: data surfaces are the lightest.

| Role | Hex |
|---|---|
| Workspace behind panes | #c9c9c9 |
| Top bar and footer | #c9c9c9 |
| Pane header, tab strip | #d0d0d0 |
| Panel (working surface) | #e1e1e1 |
| Toolbar | #e1e1e1 |
| Section and table headers (band) | #d2d2d2 |
| Data wells and plots | #f4f4f4 |
| Fields and editable table cells | #fcfcfc |
| Dropdown | #efefef |
| Button / hover | #ededed / #f7f7f7 |
| Action bar | #d8d8d8 |
| Table row / alternate row | #f1f1f1 / #eaeaea |
| Menu | #f5f5f5 |

- L-1. In light theme, fields and editable cells MUST be lighter than read-only rows, and wells lighter than the panel.
- L-2. Light uses its own role derivations with the same geometry. Default panes and Panels remain flat in both palettes. Explicit decorative relief keeps its narrow HAL-012 scope.

### 3.3 Swatches and samples

- S-1. Decorative color swatches need a visible 1 logical px theme outline on all four sides. Use a stock Panel frame or the appropriate theme stroke. One current role supplies both the actual fill and printed hex. A swatch border is not an interactive indicator or a new focus cue.
- S-2. A miniature of a pane MUST show its seams and header, not only its fill.

---

## 4. Lines, seams and radii

| Line | Dark | Light | Use |
|---|---|---|---|
| Seam | #3a3c3f | #b2b2b2 | between docked panes, under pane headers, under toolbars, above action bars |
| Strong line | #4b4e51 | #a2a2a2 | under tab strips, under table headers, thin-frame outline, vertical dividers |
| Field border | #505357 | #999999 | text fields, numeric fields, text areas |
| Button border | #56595d | #929292 | buttons, dropdowns, segmented controls |
| Row line | #2c2e30 | #d7d7d7 | between table rows |
| Readout row line | #303234 | #d2d2d2 | under keyed readout rows |
| Read-only dashed line | #45484b | owner-derived separator | scoped read-only text treatment |
| Menu edge | #62666a | #929292 | stock detached and retained menu panels |
| Menu separator | #45484b | #b2b2b2 | inside menus |

Rules:

- N-1. A seam is exactly 1 logical px and MUST be snapped to whole device pixels at every scale (1 device px at 1x, 2 at 2x). Adjacent panes share one seam; never draw two.
- N-2. Panes, bands, tables and tab strips have radius 0. Controls have radius 2 px. Checkboxes, chips, tags and slider thumbs have radius 1 px. Radios and priority-3 badges are circles. Nothing has a radius above 2 px, except the deliberately rounded "nested cards" counterexample on a rules board.
- N-3. Where the component contract admits a joined treatment, adjacent controls share one 1 px edge and only outer corners are rounded. Do not invent application overlap. A 2 px spacing sample describes a distinct interval, not that shared edge.
- N-4. Dividers inside a toolbar are 1 px strong lines with 4 px margin on each side.
- N-5. Detached menus and dialogs use their actual owner's shadow, clipping and contact rules. Inline lists are flat. The boards' menu samples use offset 0/6, blur 16, black alpha .6 Dark / .22 Light. Their dialog samples use offset 0/12, blur 32, black alpha .7 / .24. These CSS samples do not establish stock variant values. An explicitly labelled rejected nesting sample may request the existing Panel shadow, which is off by default and supports resolved uniform corners.
- N-6. Use the stock Button's resolved highlight and pressed shade. HAL-012's Dark reference has a 1 px white top inset at .06 and black pressed shade at .5. The board's Light .65 highlight and .18 shade are CSS references, not stock constants. Retain the Light owner derivation and explicit appearance precedence.

---

## 5. Color semantics

### 5.1 Text roles

| Role | Dark | Light | Use |
|---|---|---|---|
| Primary | #e3e5e7 | #1d1d1d | values, body text, control labels |
| Secondary | #a6aaae | #424242 | form labels, table headers |
| Tertiary | #7b7f83 | #555555 | optional supporting text only where the actual contrast is adequate |
| Disabled | #5c5f62 | #969696 | disabled controls only |
| Section label | #c3c6c9 | #424242 | uppercase band, rule and frame labels |

- C-1. Meaningful units, hints, metadata and explanatory text need readable contrast too. Use a stronger role when tertiary fails the local target. Secondary is the appropriate stock starting point on a Dark panel (K-4).
- C-2. Disabled ink MUST NOT be used for read-only values, placeholders of enabled fields, or secondary information. A read-only value uses primary ink.

### 5.2 Status colors

| State | Dark fill / mark | Dark text | Dark tint | Light fill | Light text | Light tint |
|---|---|---|---|---|---|---|
| Critical | #c8372f | #f08078 | #4a2422 | #bf3029 | #a9231d | #f4d9d5 |
| Warning | #e0a526 | #eab648 | #45381c | #e8b43e | #7a5100 | #f5e7bf |
| Healthy | #62b077 | #7cc48f | #25382b | #28733d | #28733d | #dcecde |
| Advisory | #7fb0c8 | #9ccbe0 | #22303a | #276b88 | owner-derived | board tint #dfeaf0 |

The palette tint references do not fix every component's final pixel. [Feedback resolution](../src/core/theme/feedback.rs) uses an alpha .16 critical band and a stock warning tint, with custom semantic blends. Resolve against the actual surface. Unlisted Light tag tones remain owner-derived.

- C-3. Normal readings use neutral material. Green needs an explicit application-owned healthy or successful meaning, such as a passed connection test or a declared healthy operating state. Do not infer health from a label or use green as decoration.
- C-4. Solid status fills are reserved for alarm states: out-of-limit cells, priority badges, alarm banners, alarm tags. Text on a solid critical fill is #ffffff; text on a solid warning fill is #1a1405.
- C-5. Status MUST never be carried by color alone. Pair it with a shape, a number, a word or a position (5.4, 5.5).
- C-6. HAL-012's Dark error reference is edge #e0524a with #2a1c1c face, and warning edge #c9962a with #27221a face. Live feedback uses Theme::apply_text_field_feedback and preserves eligible focus/Capture edges. Light error uses its semantic error role, and warning its warning role. Their faces are owner blends, not the board's fixed #fce9e6 or #fcf0cd samples.

### 5.3 The single interaction color

| Use | Dark | Light |
|---|---|---|
| Focus outline, focused field edge, pending-change bar | #86c1dc | #126b8f |
| Text selection highlight | #3f6a80 with #ffffff text | #c5dfe9 with contrasting dark text |

- C-7. Reserve cyan for current eligible focus and pending feedback. Text selection has its own highlight role. Do not use the focus accent for decorative annotations, primary buttons, active tabs or headings. The proposed navigation and guidance profiles in [25](#25-navigation-command-palette-help-and-guided-procedures) keep location and emphasis neutral.
- C-8. Selection is neutral: row #3c4247 with a 3 px leading bar #d5d8da (light: #c5cdd1 with bar #303538). Checked controls use #bcc1c5 with a #151617 mark (light: #3d4245 with white mark).

### 5.4 Alarm priority shapes

| Priority | Badge | Shape | Fill |
|---|---|---|---|
| 1 Critical | "1" | square 16×16 | solid critical, white numeral |
| 2 Warning | "2" | octagon 16×16 (corners cut 4 px) | solid warning, #1a1405 numeral |
| 3 Advisory | "3" | circle 16×16 | 1.5 logical px advisory outline, advisory numeral |

- C-9. Priority badges are 16×16 with an 11 px bold numeral. Numeral and shape identify the priority even in greyscale.
- C-10. The direction of a limit excursion is shown by a triangle before the value: ▲ above the high limit, ▼ below the low limit.

### 5.5 State tags and markers

- C-11. State tags (TRIPPED, HIGH, RUNNING, STANDBY, MAINTENANCE, OFFLINE) are 18 px high, 11 px semibold uppercase, letter-spacing .04em, radius 1 px, padding 0 6px.
- C-12. Solid alarm fills identify critical or warning tags. Dark references use neutral edge #5a5d61 with #c3c6c9 ink, healthy edge #3f7a4f / ink #7cc48f / face #222f26, and advisory edge #4d7387 / ink #9ccbe0 / face #22303a. OFFLINE uses a dashed edge and readable supporting text. Light and custom variants use their current role resolution, not copied Dark values.
- C-13. Inline state pairs an 8×8 marker with a readable word. Application examples include Online, Degraded, Fault, Idle and No data. A hollow no-data mark does not make its caption exempt from text contrast.

### 5.6 Channel colors (telemetry)

Channel colors identify series, not chrome or implicit status. The following pairs are authored board references, not guaranteed stock channel assignments.

| Channel | Dark | Light |
|---|---|---|
| Channel A (for example bearing temperature) | #e0a526 | #8a5c00 |
| Channel B (discharge) | #86b6d6 | #256c96 |
| Channel C (flow) | #8fc7a0 | #2c7946 |
| Channel D (vibration) | #c3a6d6 | #79549b |

- C-14. Keep a channel's identity consistent across its trace, legend and corresponding sparkline. Normal numeric readouts remain neutral as R-4 requires.
- C-15. Board 04 uses #e0a526 for its bearing-temperature series. That board example does not establish an alarm condition. Read status from the actual value, limits and domain state, with the applicable badge, direction mark and semantic fill. A series hue alone has no status meaning.
- C-16. Quiet board grid samples use #222426 / #26282a Dark and #e5e5e5 / #dedede Light. Actual grids use their chart owner's authored theme roles. Required axis labels need the contrast in §17.

---

## 6. Typography

- T-1. Use the configured stock sans and mono roles. HAL-012 defines the nominal desktop family and weights. [Theme text bindings](../src/core/theme.rs) select the actual role face. Respect authored fonts, available faces, script coverage and fallback without claiming that a fallback is the nominal family.
- T-2. Describe the actual face and fallback relevant to a source or rendered observation. Do not infer embedding, identical cross-platform metrics or a system-font option from this design reference. Equivalent stock roles share bindings across the two palettes, while overrides keep their precedence.
- T-3. All sizes are logical px at scale 1.0. Body text is 13/18 at Regular density, with tabular figures everywhere, including labels that contain numbers.
- T-4. Use 400 for body text and 500 for numeric values, ordinary buttons, table headers and large readouts. Use 600 for pane titles, primary actions and section captions, and 700 for priority numerals. Numeric values retain their value face across abnormal state under [HAL-350's stable numeric typography correction](specs/SPEC-HAL-350-Readout-Typography.md#stable-numeric-typography-across-semantic-state--binding-correction-2027-01-01). Destructive and Danger button captions use 500 unless explicitly styled.

| Role | Size / line | Weight | Ink |
|---|---|---|---|
| Body, controls, table cells | 13 / 18 | 400 | primary |
| Numeric value in a field or cell | 13 / 18 | 500 | primary |
| Pane title | 13 / 18 | 600 | primary |
| Top bar title | 15 | 600 | primary |
| Section label (band, rule, frame legend) | 11 / 14 | 600, uppercase, letter-spacing .06em | section label |
| Table header | 12 | 500 | secondary |
| Unit, hint, meta, footer | 12 | 400 | contrast-qualified supporting ink, stronger for required reading |
| Stacked label (narrow panes) | 12 / 16 | 400 | secondary |
| Validation message | 12 / 16 | 400 | theme-relative status or readable secondary |
| Tags | 11 | 600 | per tag |
| Mono (tags, IDs, I/O addresses, timestamps) | 12 | 400 | primary or secondary |
| Medium readout | 20 / 24 | 500 | primary or explicit abnormal semantic ink |
| Large readout | 30 / 32 | 500, letter-spacing −.01em | primary or explicit abnormal semantic ink |
| Reading text (office/CMS, section 20) | 14 / 21 | 400 | primary |

- T-5. Icons: 1.8 px stroke, square caps, miter joins. No rounded icon style. Icon size 14–16 px inside 26 px controls.
- T-6. Respect the owner's measured font fit, explicit metrics and tight allocation. Do not clip meaningful text or assume every control can exceed an assigned height. Reflow or provide reachable overflow at the layout owner.
- T-7. Align text by baseline across a row (fields, key/value rows). Do not fix misalignment with paint offsets.
- T-8. Long text is truncated with an ellipsis only when the full text is available on hover or focus and the truncation does not hide a unit, a sign or a status marker. Identifiers whose end distinguishes them SHOULD be truncated in the middle.

---

## 7. Metrics and density modes

### 7.1 Density modes

| Density | Control height | Data row | Text | Row gap | Pane padding | Use |
|---|---|---|---|---|---|---|
| Compact | 22 | 20 | 12 | 4 | 8 | many channels at once, expert operators |
| Regular (default, board caption Standard) | 26 | 24 | 13 | 6 | 12 | desktop work |
| Comfortable (board caption Relaxed) | 30 | 28 | 14 | 8 | 16 | an optional roomier application choice |

Intermediate30 retains its separate established metric recipe and is not an alias for Comfortable.

- M-1. Only metrics change between these presets. Tones, radii, borders, colors and grouping remain consistent.
- M-2. Density is not a scale transform: text metrics, hit areas and hierarchy are preserved.
- M-3. A user-facing density or scale preference may persist through the application's own policy. Density Buttons keep measured intrinsic-width captions. Put spare width outside their real action allocations instead of stretching hover or focus across the column.

### 7.2 Fixed metrics (Regular)

| Element | Size |
|---|---|
| Top bar | 40 |
| Footer / status bar | 24 |
| Pane header | 30, horizontal padding 12, gap 8 |
| Section header band | 24, padding 8, gap 7 |
| Title-and-rule group header | 18, top margin 6 |
| Control (button, field, dropdown, spinner, segmented) | 26 |
| Table header | 26, horizontal padding 8 |
| Table row | 24, horizontal padding 8 |
| List / tree / menu row | 24, padding 10, gap 8 |
| Key/value readout row | 22, unit slot 44 |
| Form row pitch | 32 (26 control + 6 gap) |
| Label to control gap | 10 |
| Label column | maximum measured caption per related aligned group, followed by 10. The value 130 is an authored reference only |
| Tab strip | 28 (Compact 24, Relaxed 32), tab padding 14 |
| Toolbar | 36, padding 8, gap 6, group gap 8 |
| Action bar | 40, padding 12, gap 8 |
| Seam | 1 |
| Pane body padding | 12, gap 6 |
| Section body insets | 10 vertical, 12 horizontal |
| Form padding | 16 |
| Tree indent | 18 per level |
| Field horizontal padding | 7, inner gap 6 |
| Button horizontal padding | 12, gap 6; icon button square |
| Text area padding | 5 vertical, 7 horizontal |
| Alarm banner | min 30, padding 4 10, gap 10 |
| Priority badge | 16×16 |
| Tag / chip | 18 high |
| Checkbox / radio | 14×14 |
| Switch | 30×16, knob 10 |
| Stepper | 16 wide |
| Scrollbar | Use the resolved track thickness for clearance. The 6 px thumb is a board sample. |

### 7.3 Spacing scale

The board scale uses **2** (a separate joined-parts spacing sample), **4** (stacked label gap, Compact gap), **6** (Regular row gap), **8** (toolbar gap, Compact padding), **10** (caption gap, section inset), **12** (Regular pane padding, button padding) and **16** (form padding, Comfortable pane padding). A shared joined edge remains 1. Other authored or content-derived dimensions retain their owner and scope.

---

## 8. Grouping grammar

Three devices, at most two levels.

| Device | Appearance | Use |
|---|---|---|
| Header band | 24 px full-width band, caret, uppercase 11 px label, optional count or meta at the right; collapsible | sections inside docked panes and inspectors; one level only |
| Title and rule | 11 px uppercase label followed by a 1 px strong rule to the edge, optional right-side meta; no box | groups inside forms and dialogs |
| Thin frame | 1 px strong outline, no fill, uppercase legend sitting on the top edge; padding 12 top, 10 otherwise | a few tightly coupled values; never nested |

Rules:

- G-1. A band MAY contain rules or one thin frame. A rule MUST NOT contain a band. A thin frame MUST NOT contain a frame, band or rule.
- G-2. A third grouping level MUST become a tab or a separate pane.
- G-3. Equivalent groups on one screen MUST use the same device.
- G-4. GroupBox in Halcyon is the thin frame: outlined legend, no fill. Keep legend, border interruption and padding consistent.
- G-5. Form rows stay flush left inside groups. Indentation exists only in trees (18 px per level).
- G-6. Label the rejected nested-card pattern explicitly. Its real Panel samples may use roughly 9–10 logical px corners, theme borders, inset headings and opt-in Panel shadows. Keep the actual embedded control's stock geometry. Default Panels, flat examples and unrelated panes stay flat.

---

## 9. Layout and docking

### 9.1 Shell

- Y-1. The stock workspace reference has a 40 px top bar with a 15 px semibold title and context, plus a 24 px footer with status and actual counters. Use the configured identifier role and readable 12 px supporting ink rather than an automatic low-contrast footer color. [25.3](#253-general-navigation-rules) gives an optional hierarchy/history shell, not a universal replacement.
- Y-2. In the Control Room example, the reference client is 1920×1080 and the working board has an explicitly authored 1200×768 minimum. These are not framework-wide limits. Ordinary pane compositions distribute available space without scaling type, icons or control heights with the window.
- Y-3. Panes touch edge to edge with one 1 px seam. No outer margin around the working area.

### 9.2 Panes

- Y-4. A stock pane header has a 30 px reference height, 13 px semibold title, an 8 px gap before its optional readable 12 px descriptor, and actual trailing controls. A configured passive descriptor may omit its whole display run when it cannot fit. Required instructions stay available elsewhere.
- Y-5. Pane body padding 12, gap 6. Tables, trees and lists run edge to edge inside the pane (no body padding).
- Y-6. Pane splitters (SplitPane) are 1 px themed dividers with a wider hit band; keyboard resizing, cancel and double-click reset stay available.

### 9.3 Typical console layout

Master list (left) · detail with readouts (center) · telemetry (center right) · inspector (right); data table with inline editing across the bottom. Each functional pane scrolls independently.

### 9.4 Scrollbars and clipping

- Y-7. Keep meaningful content clear of an admitted scrollbar track. Clearance comes from the actual owner's resolved geometry, not a universal 8 px gutter or an opacity test. A prepared List directly hosted by ScrollArea applies HAL-114 §18.4 once per paint while preserving full-width row ink and hits.
- Y-8. Trailing values such as Run and Stby end inside the usable content edge with the owner's padding preserved. A fitting or disabled rail introduces no clearance, and fading does not move the content.
- Y-9. Table columns MUST fit their header and the widest expected value including sign, marker and unit; a header MUST NOT be cut ("Radiu"). If space runs out, hide a lower-priority column or scroll horizontally; do not clip.
- Y-10. Nothing may overlap: badges, carets, focus rings and annotations stay inside their own allocation or a reserved overlay area.

### 9.5 Sizing

- Y-11. Compact controls (buttons, selectors, numeric fields) take content-based widths. Text fields, text areas and sliders take remaining space.
- Y-12. Equivalent controls in a column share widths. Do not divide space equally among mixed content.
- Y-13. At most three labeled fields, or four compact choices, per row; fewer when content or width demands it.

### 9.6 Layout paradigms

| Primary task | Pattern |
|---|---|
| Preferences, system settings | settings rows: label leading, compact control trailing (11.8) |
| Data entry, Apply/Save configuration | measured leading FormRows or stacked form_field, grouped by bands or rules |
| Monitoring, analysis | dashboard zones: prominent readings, trends, detail data; bounded instrument sizes |
| Inspect or edit properties beside other content | compact inspector: bands, aligned columns, filter, scrolling body |

A screen MAY contain subordinate regions with different paradigms; equivalent rows MUST NOT mix paradigms.

### 9.7 Annotations on rules boards

- Y-14. Associate each dimension with its actual span. For example, 30 Header, 12 Padding, the current 22/26/30 Control, 6 Row gap and 10 Label gap need aligned readable legends and brackets at those real measures. Separate a small bracket from its text instead of putting a label in a 6 px gap. Fixed metrics must retain complete Size and Radius headings and values, including zero.
- Y-15. Use readable neutral annotation ink and the configured stock sans or mono role at its actual available face. Preserve overrides and fallback under HAL-012. Measurement decoration never borrows the eligible-focus or pending accent.

---

## 10. Widgets and state matrix

The matrix names aspects for review, not synthetic interaction inputs. Ordinary controls derive live facts from their owners. [ControlPreview](../src/widgets/control_preview.rs) may illustrate those aspects as inert authored content without acquiring input, focus or Capture. An aspect adds no effect where the real component has none.

### 10.1 General state rules

- W-1. Review rest, hover, eligible focus, pressed and disabled through the component's admitted state treatment. Rest should distinguish an action, editor, selector and passive reading. Do not invent a forced state or effect to complete a matrix.
- W-2. Hover clears when the pointer leaves. A released or cancelled press does not stay armed.
- W-3. The stock reference uses a 2 px focus outline with offset 1, or the field's focus edge plus one additional ring. The ordinary active field face is #161718 Dark and #fcfcfc Light. Owner-specific insets, joined geometry and integrated cues remain authoritative.
- W-4. Passive text and readouts acquire no focus ornament. A real Button with caption children remains a control, including an interactive palette caption. It may choose FocusCueModality::KeyboardOnly under HAL-328 §12.4 without losing actual focus or required Capture indication.
- W-5. Show the current owner's cue when its adopted policy requires it. PointerDriven and per-Button KeyboardOnly qualification affect visibility without falsifying focus. Preserve explicit and integrated owner exceptions.
- W-6. HAL-328 Capture is keyboard authority, distinct from pointer/scroll capture and hover. Its current eligible owner keeps the required distinguishable cue. A press, open menu or selection does not fabricate Capture or a second focus owner.
- W-7. Stock disabled Button references use #2d2f31 face / #3a3c3f edge / #5c5f62 ink Dark, and #eaeaea face / #b2b2b2 edge / #969696 ink Light. Disabled fields use their own edge, #36383a Dark / #b2b2b2 Light. Keep no relief and do not style an available secondary action as disabled.
- W-8. Selected, checked, open and pressed states MUST be legible without looking like focus.

### 10.2 Buttons (dark)

| Variant | Normal | Hover | Pressed | Disabled |
|---|---|---|---|---|
| Neutral | #3b3d40, border #56595d, weight 500 | #474a4d, border #6c7074 | #2a2c2e, border #56595d, text #e3e5e7, inset shade | #2d2f31, border #3a3c3f, text #5c5f62 |
| Primary | #b9bec2, border #cfd3d6, text #121314, weight 600 | #d3d7da | #9a9fa3, requested ink #121314 | disabled treatment |
| Destructive | #4a2624, border #b8483f, text #f4a59f, weight 500 | #5e2c29, border #d65a50 | #2a1c1c, owner-resolved ink | disabled treatment |
| Solid danger (final confirmation only) | #c8372f, border #e0524a, white text, weight 500 | lighter face, destructive hover edge | darker face with inset shade | disabled treatment |
| Flat (toolbar) | transparent, no border, secondary text | neutral hover fill | pressed fill | transparent, disabled text |
| Toggle on | #4a5056, border #8a9096 | — | — | disabled treatment |

Light variants are in Appendix A.

- W-9. Prefer one primary action per action area, named for its outcome, such as Apply setpoint or Save plan.
- W-10. Choose destructive or explicit danger tone from the application's actual risk and confirmation policy. Button tone does not open a confirmation, authorize an operation or write data. Section 15 gives application examples.
- W-11. Split button: a primary action plus a separate named menu trigger, joined with a shared edge.
- W-12. Icon buttons are square (26×26 at Regular) and MUST have an accessible name and a tooltip.

### 10.3 Text fields, numeric fields, dropdowns

Adopted Dark role references are shown unless Light is named. Board-only variants are marked separately. The actual field and selector owners resolve their own facts, feedback and explicit styles. Opening a popup is not a press or focus acquisition.

| State | Text / numeric field | Dropdown |
|---|---|---|
| Normal | face #1b1c1e, border #505357 | face #34363a, border #56595d, chevron secondary |
| Hover | border #7a7e82 | owner-resolved face and edge. The #3e4044 face is a board reference only |
| Focus | border #86c1dc + 1 px ring, face #161718 | border #86c1dc, face #34363a |
| Pressed | face #141516 Dark / #f4f4f4 Light, owner edge | actual trigger press facts only |
| Open | editor state remains independent | ordinary selector face and upward chevron, not an implicit pressed face |
| Disabled | face #242527, border #36383a, text #5c5f62 | owner-resolved disabled face, edge and ink |
| Read-only | owner readout treatment, including dashed #45484b Dark underline where applicable | no implied command or editor |
| Error | border #e0524a, face #2a1c1c | owner feedback recipe where supported |
| Warning | border #c9962a, face #27221a | owner feedback recipe where supported |
| Pending change | 3 px cyan leading bar, left padding 5 | owner pending feedback where supported |

- W-13. A placeholder is not a value and disappears on input. Use the actual owner's resolved role. Ordinary writable desktop fields use the adopted secondary placeholder treatment, while disabled, read-only and explicit appearances keep their paths.
- W-14. The Regular caret is 1×15 in primary ink. Caret and selection share the actual editor mark axis under HAL-012, preserving baseline correction, lawful shaped endpoints and terminal allowance. Neither mark moves the text.
- W-15. Numeric values are right-aligned at the actual value role, normally weight 500. Editable units and prefixes use passive TextAffixes outside the document, selection and history. Ordinary scalar row readouts align the complete measured value-plus-unit reading to the same trailing content edge as unitless text under HAL-350 §17. Explicit with_unit_column() retains its separate measured column contract. Required units need readable contrast.
- W-16. SpinBox: value and editor right-aligned beside one trailing stepper, 16 px wide, band fill, strong left rule, two halves with 7×4 arrows. Typing stays available.
- W-17. Search and filter fields have a leading search icon and a placeholder naming what is searched ("Find asset", "Filter points").
- W-18. Read-only values SHOULD be shown as readouts (section 13), not as disabled fields. The dashed-underline read-only field is for a value that is editable elsewhere or locked.

### 10.4 Choice controls

- W-19. Ordinary Checkbox remains binary, with the 14×14 stock box, radius 1 and checked mark. Only AggregateCheckbox illustrates a validated partial summary with its bounded horizontal mark. Radio uses the 14×14 circle and dot 8. Switch uses the 30×16 track and knob 10 inset 2. Dark checked material is #bcc1c5 with #151617 mark. Theme roles and availability remain component-owned.
- W-20. The ordinary Dark indicator hover edge is #c0c4c8 where HAL-012 applies. The board's #3a3c3f pressed face and #242527 face / #45484b disabled edge are reference combinations only. Resolve actual pressed and disabled materials through the control owner.
- W-21. Segmented control: height 26, border #56595d, segment padding 10, dividers #45484b; active segment #5b6268, white semibold text, 2 px bottom bar #d5d8da. Use for 2–5 peer modes shown together (Auto / Man / Off).
- W-22. The Dark Slider reference has a 4 px #151617 track, 1 px #45484b ring, #9a9fa3 extent and 8×16 #d5d8da thumb. The board's #111111 thumb edge is reference-only, not a stock requirement. Resolve the actual edge and eligible thumb cue through the owner. Show the value and unit in a nearby numeric editor or readout.

### 10.5 Tabs, lists, section headers

- W-23. Tabs use the 28 px strip, pane-header tone, padding 14 and separator seam. The active tab takes panel fill, semibold text and a 2 px #d5d8da top bar. The board's #34363a hover is reference-only. Actual hover, navigation and activation follow TabBar's owner. See the application navigation choices and proposed flat Control Room example in [25.2–25.3](#252-choosing-a-composition-pattern).
- W-24. List and tree rows use the stock 24 px Regular role. Dark row selection is #3c4247 with a 3 px #d5d8da bar. Tree tracing and 18 px indentation retain their owner. Persistent TreeView node checks use stable IDs and an aligned real check lane before indentation. They are distinct from CMS Boolean data, row selection and an application's retained subject.
- W-25. The board's section-band hover #3a3c3f, pressed #2a2c2e and disabled #5c5f62 text on #2a2b2d are reference combinations only. Actual header variants use the component's admitted theme resolution.

### 10.6 Menus and tooltips

- W-26. MenuList/DropdownMenu commands and ChoiceList/ComboBox values have separate semantics. Ordinary single-choice lists reserve no check column or checkmark. Their accepted option has a neutral inset independent of hover. Command entries retain actual marks, shortcuts, disabled states and separators where authored. Stock retained and detached panels share the menu-edge role (#62666a Dark / #929292 Light) and 1 logical px outline. Detached root shadows stop at their own trigger's facing edge. Inline lists are flat. Keep actual 3 px vertical inset and 24 px Regular rows.
- W-27. A value selector shows its accepted identity. An action menu performs repeatable commands without storing the last action as a selection. Ordinary text DropdownMenu and standalone noneditable ComboBox share selector chrome, not state or ownership.
- W-28. TooltipSurface and InlineHint are passive. Their shared material uses the actual text face, padding 8 horizontally and 4 vertically, with matched measurement and drawing. TooltipHost retains the managed lifetime. An information composition may place separately owned ordinary controls beside passive content, without turning a tooltip into an action target. Keep essential instructions in the normal flow. [25.10–25.11](#2510-proposed-anchored-callouts-and-guidance-emphasis) distinguish proposed passive callouts from separately owned procedure controls.

### 10.7 Checkbox, radio and Switch focus

- W-29. Under HAL-208/208A the selector owns indicator, gap and label as one hit region. Its current eligible ordinary focus cue is indicator-local, not an enclosing label rectangle. Preserve the adopted default-selector qualification and explicit/integrated exceptions. A FormRow caption remains passive and is not an implicit proxy target.

### 10.8 State matrix summary

| State | Visual cue |
|---|---|
| Normal | resting face and border per variant |
| Hover | lighter face and/or lighter border |
| Focus | current eligible owner cue, with indicator-local and integrated exceptions |
| Pressed / active | owner press treatment, separate from open and accepted choice |
| Disabled | disabled fill, seam border, disabled text, no relief |
| Selected | neutral selection fill + 3 px leading bar |
| Checked / on | #bcc1c5 fill with dark mark (light: #3d4245 with white mark) |
| Pending (unsaved) | 3 px cyan leading bar; counted in the action bar |
| Error | red border, tinted face, message below in critical text |
| Warning | amber border, tinted face, message below in warning text |
| Read-only | actual passive/readout treatment, including scoped dashed underline |
| Out of limit (live value) | solid status fill + triangle + priority badge where applicable |
| Stale / no data | readable supporting text, "–" instead of a number, explicit "No data" state |

---

## 11. Forms

### 11.1 Choosing the control

1. Is it an observation, a command or an editable value?
2. Observation: readout, gauge, sparkline, progress or busy indicator, by meaning.
3. Command: a button or action menu; never a persistent selection.
4. Value: typed or pasted → TextField; named choice → ComboBox, RadioGroup or SegmentedControl; approximate range → Slider with value; genuine on/off → Checkbox (applied later) or Switch (immediate).
5. Step only values where stepping is natural (retry count, font size). Ports, IDs, timestamps and large counts are typed.
6. Two named alternatives are a choice, not a toggle.

Pair a Slider with a numeric editor when both feel and precision matter. They edit one value. A SpinBox suits frequent nearby steps and should keep direct entry. Consider the unit and typical adjustment before choosing one for a duration.

Keep short, frequently compared choices visible. For long lists consider search and available width. A closed choice, a suggestion and free text make different promises. A check beside a record can mark membership independently of an Apply transaction.

Use a Gauge for a prominent reading, a LinearGauge for compact comparisons and a Sparkline for a trend. ProgressBar needs a known endpoint. BusyIndicator suits work of unknown duration. A configurable threshold belongs in an editor.

### 11.2 Rows and alignment

- F-1. Each related aligned group uses the maximum measured caption width plus 10, with excess width assigned to content. Explicit caption reserves can stabilize filtered or paired groups. The value 130 is an authored reference, not a minimum or a percentage.
- F-2. Labels use secondary ink, sentence case, no trailing colon.
- F-3. Control-owned activation labels stay with their controls. A leading FormRow caption is a real passive Label and does not automatically focus or activate its body. Use only a separately admitted association, never an application event-forwarding proxy.
- F-4. Labels sit on the same side for all equivalent rows. Never put some labels left and some right of their controls in the same form.
- F-5. Stacked labels (12/16, 4 px gap) only in narrow panes.
- F-6. Messages and hints under a field are indented to the control column (label width + 10).

### 11.3 Numeric rows

- F-7. Right-align the actual editor value and keep units in its passive affixes. A separate range hint, such as 0–400, uses readable supporting ink. Readout unit columns follow their distinct measured contract.
- F-8. Vectors: joined fields with axis letters inside; ranges: Lo/Hi or Min/Max joined pairs with "to" between pairs where needed.
- F-9. Derived values, such as = 1.00 m³/h or 5400 s total, are readouts with readable secondary or primary ink, not extra editors.

### 11.4 Groups

- F-10. Grouped forms use collapsible header bands edge to edge; two-column forms use title-and-rule groups with paired columns (grid gap 10 vertical, 12 horizontal).

### 11.5 Required and optional

- F-11. Choose one required/optional convention per form. A required asterisk may use primary ink when most fields are optional. An Optional caption needs readable supporting ink when most fields are required. Neither marker is an error or a separate focus target.

### 11.6 Hints

- F-12. Explain ambiguous settings and non-obvious consequences next to the control in readable supporting ink. Required instructions need the text contrast target, even when short. Do not repeat the label. [25.9](#259-contextual-help) extends this advice to contextual help without replacing inline instructions.

### 11.7 Validation

- F-13. The message goes directly under the field, 12/16, in the status text color, and states the problem and the limit ("Exceeds vessel design pressure of 85.0 bar").
- F-14. Error and warning change the field border and face. A verified OK shows a green check and text only after an explicit check ("Reachable, round trip 4 ms").
- F-15. Validation MUST NOT move the field or other rows unpredictably; reserve the message line where messages are frequent.
- F-16. If the application's Apply policy rejects invalid input, keep the draft and explain the refusal at its actual editor. Focus transfer, including reveal of an invalid field, requires the application's admitted owner path rather than a global rule in this document.

### 11.8 Settings rows

- F-17. Label and optional description leading, compact control trailing on a common trailing edge; the control aligns with the principal label line, not the description midpoint.

### 11.9 Timing and pending changes

- F-18. Checkbox for Apply-gated values and Switch for immediate settings are useful timing conventions, not commit semantics supplied by the control. Declare the application's draft/commit policy and keep the projection truthful.
- F-19. A changed but unapplied value shows the 3 px cyan leading bar. The action bar shows the count at the left ("1 pending change") and Revert and Apply at the right.
- F-20. Distinguish submitting an editor, releasing keyboard Capture and committing application data. Structural Escape and TextFieldCancelCause::Escape/CaptureLeave follow HAL-328 and the text owner. The application decides draft preservation, qualified cancellation, Apply and Revert. Do not install a global Enter/Escape handler or assume every CaptureLeave is an explicit revert.

### 11.10 Action bars

- F-21. Keep the 40 px action bar at the foot of the pane or dialog, with a top seam. Show pending counts at the leading edge and group actions at the trailing edge, secondary before primary. The permit form uses Cancel followed by Save permit. Apply horizontal content inset once: an action row inside already inset form/dialog content adds no second side inset; an edge-to-edge pane action bar owns its single inset and aligns with the neighboring form controls.

---

## 12. Tables and lists

- B-1. Header 26 px, band tone, 12 px medium secondary text, bottom strong line, right separators #3d3f42. Rows 24 px, alternating #212224 / #242527, row line #2c2e30. Cell padding 8.
- B-2. Numeric columns are right-aligned, with the header aligned to the numbers. Units have their own column or fixed slot.
- B-3. One application measurement-table example orders data as check value · tag · description · value · unit · limits · mode · setpoint · range · trend · I/O · updated · quality. The check is not row selection. Use the configured mono role for identifiers where appropriate.
- B-4. Editable cells use the field tone and are visibly different from read-only cells. The editing cell gets #141516 and a 2 px inset cyan outline. A pending cell gets a 3 px cyan leading inset.
- B-5. Row selection uses its own neutral fill and leading bar. CMS Boolean cells use a compact centered real Checkbox or the same passive fallback, with surrounding row ink continuous. Explicit checkbox operation changes that Boolean only. TreeView node checks and application-subject projection are separate authorities.
- B-6. Out-of-limit cells use explicit semantic material, contrasting text, weight 600 and an independent direction triangle. Their semantic face is above row state and below numeric ink. Acknowledgement does not erase the actual condition.
- B-7. Missing readings show an explicit no-data marker such as – rather than a false zero. Stale values retain readable ink and a distinct freshness indication.
- B-8. A RangeIndicator shows a 10 px track, an optional normal interval and a 3 px marker for the actual reading. Missing data has no marker. Clamping the marker to the track leaves the reading unchanged. A setpoint triangle is a board illustration only.
- B-9. A table application may compose Add, Duplicate, Remove, filter tabs with counts, a filter field and Columns above its data. A footer may show selection and pending counts with Apply changes. Any keyboard hint must describe the actual editor and cancellation policy, not promise global Enter/Escape behavior.
- B-10. Group rows: #2b2d2f, 12 px semibold #c3c6c9.
- B-11. Master lists may use a configured mono or semibold identity, secondary name and trailing live reading with unit and priority. Protect trailing content using the actual scroll owner's track geometry.
- B-12. Event log: newest on top; time in mono, source, event text. Columns align across rows.
- B-13. Empty, loading, error and no-results states are distinct and say what to do next (20.2).

---

## 13. Readouts and telemetry

- R-1. Read-only measurements are readouts, not disabled inputs.
- R-2. A keyed scalar row has a 22 px Regular minimum, one bottom seam, secondary key and weight-500 value on a common baseline. Ordinary value-plus-unit readings share the trailing content edge with unitless text. Explicit with_unit_column() retains the measured unit slot of at least44 plus the existing6 gap and preserves the slot for unitless row values. Required units use contrast-qualified ink.
- R-3. Headline readouts use a 12–13 label with channel square, identity and readable limit below, and a 30/32 or 20/24 weight-500 value. A separate 12 px unit shares its baseline and remains legible.
- R-4. Normal readouts are neutral. Only out-of-limit values take a solid fill, with the triangle and, in lists, the priority badge.
- R-5. Four-up readout rows share baselines and unit slots.
- R-6. Telemetry: stacked traces on the data well, one channel color each, shared time axis, dashed limit lines, range selector (5m / 30m / 2h), Live indicator. Each trace shows its current value in large type at the left.
- R-7. Gauges and meters have bounded, intentional sizes; equal-priority instruments have equal sizes; an incomplete last row does not enlarge them.
- R-8. Progress bars (6 px) show completion toward an endpoint, not utilization. Busy indicators show real indeterminate work only.
- R-9. Sparklines are read-only and paired with identity and current value when both are needed.
- R-10. Quality and freshness are visible: "Good", "Stale", "No data", updated time.

---

## 14. Alarms, banners and acknowledgement

- A-1. Compose a message band from an ordinary Flex row with the actual badge, labels, reading and Button. Preserve the 30 px reference minimum but allow room for a real 26 px action and its insets. Keep badges whole and actions at natural width, letting prose absorb flexible space.
- A-2. Use the notice, warning, critical or solid critical treatment that matches the message. The stock warning band is tinted. A solid amber alarm on a board illustrates an application design. Acknowledgement belongs to the application.
- A-3. An acknowledged active condition may use a tinted band with a 3 px leading edge. Resolve fill and foreground through the live semantic material and its actual backdrop. The boards' #f6b0aa and #f0cf8a text samples are not replacement stock feedback roles. Keep the condition visible until its domain state clears.
- A-4. Banner actions are neutral or flat buttons ("Acknowledge", "Details"), never colored.
- A-5. Where the application requires acknowledgement records, its domain operation owns the time, source and user. A band or Button does not create an audit log.
- A-6. Alarm text format: condition · tag · value, limit ("Bearing temperature high · TI-2102B 86.4 °C, limit 85.0").
- A-7. Alarm counts appear on tabs and lists as priority badges with numbers. [NV-28](#253-general-navigation-rules) discusses navigation counts without changing alarm ownership.
- A-8. Shelved, inhibited and suppressed alarms are shown as such in words, never hidden silently.
- A-9. Motion: an unacknowledged alarm MAY blink slowly between two states; blinking MUST stop on acknowledgement and MUST NOT be the only cue. Respect reduced-motion settings.

---

## 15. Dialogs and destructive confirmation

- X-1. Use the actual modal frame, perimeter, shadow and scrim owners. Board-only backdrop samples are rgba(8,9,10,.8) Dark and rgba(35,35,35,.34) Light. They do not replace the live theme's modal recipe or authorize application masks.
- X-2. Give the dialog a descriptive title and actual permitted actions. Modal focus, outside dismissal, structural Escape, CaptureLeave and return follow the owning contracts. A close Button performs only its authored operation.
- X-3. An application parameter-change example can show a relevant warning, equipment/loop identity, current → proposed value, ramp rate, limit and time to reach. Reason, Approver, confirmation and audit wording belong to that application's policy. Show Logged to audit trail only when an actual operation records it.
- X-4. For a chosen destructive-confirmation workflow, show the consequence and relevant current readings. A Type tag to confirm field can be an application gate with exact matching. It is not framework authorization or a universal requirement. The actual command owner still validates availability and permission.
- X-5. For that confirmation pattern, prefer a safe initial target such as Cancel or the confirmation field. Configure it through the real modal/focus owner rather than inferring focus from presentation.
- X-6. Define any audit requirement in application/domain policy. Useful fields include actor, operation, before/after, time and reason. No control, tone or design rule creates a logging or authorization service.
- X-7. An inline frame shares ordinary frame chrome with the modal but grants no modality, implicit close, focus loop or outside-dismissal policy.
- X-8. Dialogs group content with title-and-rule groups, not cards.

---

## 16. Content and copy rules

Use realistic content to evaluate the task and layout. Technical examples may name API concepts when those concepts are the user's task. Demo content alone does not establish framework quality.

- P-1. User-facing screens MUST show realistic domain content: real-looking tags, names, values, units, limits, timestamps and states from the target domain (dispatch, billing, warehouse, clinical, process).
- P-2. MUST NOT show framework internals or developer jargon in user-facing screens: type names and debug values (WindowId(0), DialogConfirm), phrases like "Transient UI surfaces, real modal routing", widget class names, internal IDs.
- P-3. Every measured number MUST have a unit; where a limit or range exists it MUST be visible or one step away; abnormal values MUST show their state.
- P-4. Model real initial and empty states. A selector may legitimately have no accepted choice. Sliders need an explicit reading, and a table with no rows needs an intentional empty, loading or no-results presentation.
- P-5. Labels are short nouns in sentence case; buttons are verbs naming the outcome ("Acknowledge all", "Apply setpoint", "Trip pump"). Avoid "OK" or "Submit" where a specific verb exists.
- P-6. Use consistent terms for the same thing across screens. Tags and IDs in mono.
- P-7. Dates and times in one format per application (ISO 2026-12-29, 24-hour 12:54:08 unless the domain requires otherwise).
- P-8. Numbers: same decimals down a column; minus sign before negative numbers; thousands separators only if the locale requires them.
- P-9. Pane descriptors are optional and short. Use readable supporting ink, omit the complete passive run when configured and it cannot fit, and retain necessary instructions elsewhere.
- P-10. Sample data MUST be plausible and consistent: the same asset shows the same value in the list, detail, table and trend.

---

## 17. Accessibility

### 17.1 Contrast targets

- K-1. The local review target is at least 4.5:1 for meaningful text, including small units, hints and metadata. A reduced 3:1 target needs a justified large-text size/weight classification. A 20 px Medium readout does not qualify automatically. These are review targets, not certification.
- K-2. Target at least 3:1 for focus indicators, meaningful icons and a control's sole visible boundary against adjacent surfaces. Evaluate resting and focused appearances independently.
- K-3. Disabled text is exempt but MUST remain distinguishable from the background.

The following 11 pairs retain the supplied sRGB relative-luminance calculations. They describe the listed role colors, not measured renderer pixels, full-screen compliance or platform accessibility.

| Pair | Dark | Light |
|---|---|---|
| Primary text on panel | 11.71 | 12.89 |
| Secondary text on panel | 6.33 | 7.69 |
| Tertiary text on panel | 3.67 | 5.70 |
| Tertiary text on field | 4.23 | 7.27 |
| Disabled text on panel | 2.30 | 2.26 |
| Focus cyan on panel | 7.52 | 4.56 |
| Focus cyan on band | 6.54 | 3.94 |
| White on critical fill | 5.19 | 5.72 |
| #1a1405 on warning fill | 8.36 | 9.62 |
| Field border on field | 2.21 | 2.78 |
| Checkbox border on field | 4.17 | 4.36 |

Consequences:

- K-4. Dark tertiary #7b7f83 gives 3.67:1 on panel and 4.23:1 on field. Required units, hints and metadata fail the 4.5 target too, even beside a prominent value. Secondary #a6aaae gives 6.33:1 on panel. Choose an appropriate stronger role or record a contrast finding rather than exempting short text.
- K-5. Field-border contrast is 1.91:1 Dark / 2.18:1 Light against panel, and 2.21:1 / 2.78:1 against field. If that edge is the sole identifying boundary, below 3:1 is a finding. Recessed material may supply additional evidence but is not an automatic pass. A focus cue does not repair resting-boundary contrast. This finding alone authorizes no palette or behavior change.
- K-6. Light focus #126b8f gives 3.60:1 against the corrected #c9c9c9 workspace and 3.94:1 against band. These pairs meet the local 3:1 target. Actual cue eligibility, geometry and supported surfaces still require their own scope.

### 17.2 Keyboard and focus

- K-7. Preserve the control's admitted keyboard route and logical traversal. Current eligible cues follow HAL-328 and its selector, integrated and application-policy qualifications. Navigation and activation are distinct. Apply the same routing boundaries to the app-owned shortcut candidates in [25.3](#253-general-navigation-rules).
- K-8. Passive text has no focus target or ornament. A real caption-backed Button retains its own focus and activation (W-4). The proposed current-crumb display and separate help controls retain that distinction in [25.4](#254-proposed-flat-breadcrumb-appearance) and [25.9](#259-contextual-help).
- K-9. Follow the actual owner's Tab, arrow, activation and structural Escape paths. Escape and CaptureLeave are not universal semantic Cancel commands. Text cancellation, popup closure, modal dismissal and application draft policy retain their adopted precedence. No new global key handler follows from this advice. Navigation, palette and Help candidates in [25](#25-navigation-command-palette-help-and-guided-procedures) add no global binding or fallback after claim.
- K-10. Check the actual control and row hit allocation for its input mode. Compact's stock data-row reference is 20 px, not a universal touch-target guarantee. A roomier preset may suit the application.

### 17.3 No color-only signals

- K-11. Every status has a second cue: shape (badge, triangle, square), text (HIGH, TRIPPED), position, or pattern (dashed outline for offline).
- K-12. Check the screen in greyscale: alarms, selection, focus and pending changes MUST remain distinguishable.

### 17.4 Text and scaling

- K-13. Layout MUST survive 125%, 150% and 200% UI scale and the Relaxed density without clipping.
- K-14. [HAL-125](specs/SPEC-HAL-125-Accessibility-State-Projection-Layer.md) defines a projection boundary. Its presence does not establish a working platform accessibility adapter or end-to-end assistive-technology support. State those capabilities only with their own implementation and target evidence.

---

## 18. Light theme mapping

Light uses the same metrics, typography, density modes, grouping, widgets and status semantics. Only ink changes.

| Role | Dark | Light |
|---|---|---|
| Workspace | #111213 | #c9c9c9 |
| Top bar / footer | #1c1d1f | #c9c9c9 |
| Pane header | #1f2022 | #d0d0d0 |
| Panel | #26282a | #e1e1e1 |
| Toolbar / action bar | #222325 / #222325 | #e1e1e1 / #d8d8d8 |
| Band | #303234 | #d2d2d2 |
| Data well | #17181a | #f4f4f4 |
| Field | #1b1c1e | #fcfcfc |
| Dropdown | #34363a | #efefef |
| Button / hover | #3b3d40 / #474a4d | #ededed / #f7f7f7 |
| Primary button | #b9bec2, text #121314 | #383b3d, text #ffffff |
| Checked | #bcc1c5, mark #151617 | #3d4245, mark #ffffff |
| Active segment | #5b6268 | #484e52 |
| Focus / pending | #86c1dc | #126b8f |
| Selection / bar | #3c4247 / #d5d8da | #c5cdd1 / #303538 |
| Text primary / secondary / tertiary / disabled | #e3e5e7 / #a6aaae / #7b7f83 / #5c5f62 | #1d1d1d / #424242 / #555555 / #969696 |
| Critical / text / tint | #c8372f / #f08078 / #4a2422 | #bf3029 / #a9231d / #f4d9d5 |
| Warning / text / tint | #e0a526 / #eab648 / #45381c | #e8b43e / #7a5100 / #f5e7bf |
| Healthy / feedback ink / tint reference | #62b077 / #7cc48f / #25382b | #28733d / #28733d / #dcecde |
| Advisory | #7fb0c8 | #276b88 |

- LT-1. Pressed neutral controls darken in light theme; disabled ones recede; hover keeps a clear outline.
- LT-2. Light destructive faces blend the current control surface with semantic error at .10 rest, .18 hover and .24 press. The edge and resolved contrasting ink come from that semantic role. Board #f3dedb / #b85850 / #9e2720 samples do not fix stock output.
- LT-3. Switching theme MUST preserve layout, drafts, focus, selection and scroll.
- LT-4. Review every screen in both themes. A defect that appears in only one theme (for example a clipped column) is still a defect.

---

## 19. Focus, selection and pending: quick reference

| Fact | Cue |
|---|---|
| Keyboard focus | current eligible owner outline / field edge under the active policy |
| Keyboard Capture | distinguishable current owner indication, independent of pointer capture |
| Selection | neutral fill + 3 px neutral leading bar |
| Pending edit | 3 px cyan leading bar + counter in action bar |
| Checked | filled indicator with mark |
| Active tab / segment | neutral fill + 2 px neutral edge bar |
| Alarm | status fill + shape + word |

These facts are independent and MAY combine; each keeps its own cue.

---

## 20. Optional office and records application patterns

These are optional application-design examples beyond the boards. They create no universal shell, default theme, density, workflow or framework admission. Choose by task and audience while preserving adopted control contracts.

### 20.1 Defaults

- O-1. An application may choose Comfortable (30 / 28 / 14) and Light for its audience, or Regular and Dark for a denser workstation. This is an authored application preference, not a change to the framework's Regular/Dark default.
- O-2. Navigation beside records and an inspector is one useful composition. Short forms, document work and other tasks may need a different shell.

### 20.2 Empty states and first run

- O-3. An empty view MUST say what is missing and offer the next action: a short title (13 px semibold), one sentence (secondary), and one primary or neutral action ("No invoices yet" · "Create the first invoice or import a file." · [Import invoices]).
- O-4. "No results" for a filter is distinct from "no data": show the filter text and a "Clear filter" action.
- O-5. Loading shows a busy indicator or skeleton rows in the table tone; errors show the cause and a retry action.
- O-6. Empty states sit on the data surface, centered in the pane, without decorative illustrations and without cards.

### 20.3 Long text and reading zones

- O-7. Descriptions, notes, articles, comments and message threads use reading text: 14/21 at Regular (15/23 at Relaxed), primary ink, line length 60–90 characters.
- O-8. Reading zones sit on the data well or field tone, with 16 px padding. Paragraph spacing 8–12.
- O-9. Rich text uses weight and size for hierarchy, not color. Links MAY use the advisory blue with an underline; they MUST NOT use the focus cyan.
- O-10. Editors for long text are TextAreas with the field tone and border; their toolbars are flat buttons on a 36 px toolbar.

### 20.4 Typed entity chips and dependencies

- O-11. Entity chips (customer, order, document, user) are 18 px high, radius 1, neutral fill (#3b3d40 dark, #d0d0d0 light), 12 px text, with a small mono type prefix or a 1.8 px stroke icon for the entity type. Type is shown by the prefix or icon, not by a rainbow of colors.
- O-12. Chips MAY be removable (trailing ×) or link to the entity.
- O-13. An application dependency pane may show what links to a record and what a change affects. A pane or inspector tab can group relation types with counts, identity, state and updated time.
- O-14. Status in business records (Paid, Overdue, Draft, Blocked) follows the status rules: words plus markers; solid fills only for states needing action.

### 20.5 Bulk operations

- O-15. A bulk-operation interface can show the selected count and actual actions. Where its risk policy requires confirmation, name the affected count. Selection alone neither edits Boolean data nor authorizes the command.

---

## 21. Anti-patterns

Apply these findings within the chosen stock profile and actual task. A deliberately authored product style is not rejected merely for differing from that profile.

| Anti-pattern | Why it fails |
|---|---|
| Accidental floating cards or gutters in a docked workspace | breaks shared contacts and wastes working space |
| Nested rounded cards, radius above 2 px | soft consumer look; hierarchy becomes decoration |
| Blue primary buttons, accent colors spread across the UI | color stops meaning state |
| Decorative effects without a task or hierarchy purpose | compete with meaningful state and data |
| Huge padding and empty "safe spaces" | lowers information density for all-day work |
| Color as the only signal | fails for color-blind users and greyscale printouts |
| Proportional figures in numeric columns | digits do not align; scanning slows |
| Numbers without units, sliders without values | the reader cannot judge the value |
| Unexplained blank selectors, empty tables without an empty state | looks unfinished |
| Framework internals as demo content (WindowId(0), "Transient UI surfaces") | shows the framework, not the user's work |
| Labels inconsistently left or right of controls; floating label-column widths | breaks scanning; each screen looks solved differently |
| Each tab or screen solved with its own style | no family resemblance |
| More than two grouping levels | visual noise; unclear hierarchy |
| Swatches without outlines | samples disappear into the background |
| Measurement numbers not attached to what they measure | the annotation cannot be read |
| Content under a scrollbar, clipped column headers | information lost silently |
| Focus ring on static text | implies interactivity that does not exist |
| Disabled inputs used as readouts | looks unavailable; confuses editing with display |
| SpinBox for ports or IDs; toggle for two named options | widget contradicts the task |
| A projection that misrepresents the application's Apply or immediate policy | misleading timing, regardless of the chosen control |
| Unbounded gauges filling space | size implies importance that is not there |
| Fixing a framework defect in one demo | hides the defect elsewhere |
| Declaring a screen done from a passing test or a zoomed-out glance | visual defects survive |

---

## 22. Review checklist

Start with a screenshot at 1× in Regular density. Compare the same content in Light and Dark. For a new layout, also compare Compact and Comfortable. Reuse matching captures. Look at controls at rest, then try a real task such as editing a value, cancelling it and reopening the pane.

Mark each applicable item **Yes** or **No**. A No is a finding. Use **N/A** for an item outside the screen's scope and **Unverified** when the evidence is missing. A screenshot shows appearance. Checking keyboard routing, edits and continuity requires interaction.

**Structure**

1. Within a stock docked workspace, do panes share single 1 px seams without accidental gutters or outer margins?
2. Do ordinary stock panes, bands, tables and controls retain their admitted radii and explicit exceptions?
3. Is grouping shallow enough to scan, with deeper ordinary structure placed in tabs or panes where appropriate?
4. Are ordinary stock panes flat and any rounded, shadowed rejected counterexample explicitly labelled?
5. Do tone and grouping keep data surfaces distinct from their containing panel?

**Color**

6. Is stock chrome neutral, with semantic and channel colors assigned explicit meanings?
7. Is the focus accent reserved for current eligible focus and pending feedback, with neutral decorative annotations?
8. Is the stock primary action neutral and the principal action clear within its area?
9. Does each status have a shape, word or marker besides color, including in greyscale?
10. Are normal readings neutral and solid alarm fills tied to an actual declared condition?

**Typography and numbers**

11. Do configured stock sans/mono roles use the actual available face or identified fallback, with overrides respected and appropriate tabular figures?
12. Do numeric values and their separately authored units align through the actual editor or readout owner?
13. Does each measurement identify its unit and each abnormal reading its applicable state?
14. Does meaningful text, including small units, hints and metadata, meet the local contrast target?

**Alignment and metrics**

15. Does each related aligned group use one measured maximum caption plus 10, with spare width assigned to content?
16. Are labels on the same side for equivalent rows, with control-owned labels kept intact?
17. Do spacings follow the chosen scale or a justified authored/content-derived metric?
18. Do controls, data rows and text use the current density's actual metrics, including separate Intermediate30 treatment?

**Integrity**

19. Are required headers, final digits, units, badges and captions visible or intentionally reachable through the admitted overflow policy?
20. Does the scrollbar leave trailing values and units fully visible while the row highlight still spans the row?
21. Are decorative swatches visibly framed without inventing interaction indicators?
22. Are measurement brackets attached to their real spans with readable aligned captions?
23. Is passive text free of focus rings, with keyboard focus visible on interactive captions when eligible?
24. Are ordinary selector cues indicator-local when eligible, with explicit/integrated exceptions preserved?

**Content**

25. Does the content represent the task with plausible, consistent values and no irrelevant internal details?
26. Are initial, empty, loading and no-results states intentional, with actual choice and reading state shown truthfully?
27. Do action labels name their actual outcome?

**States and forms**

28. Are the component's admitted hover, focus, Capture, pressed, disabled, pending, feedback and read-only facts distinguishable without synthetic state?
29. Are validation messages attached to the correct editor and do they explain the issue?
30. Where Apply-gated editing exists, are pending data, indicators and actions truthful and independently owned?
31. Where the application requires destructive confirmation or authorization, does its real command policy enforce it without inferring it from appearance?

**Themes and scale**

32. Does the available evidence support the same applicable claims in the other palette without losing retained state?
33. At 125%, 150% and 200% scale and in a narrow window, can you reach all content without clipping, overlap or lost edits?

**Navigation and help**

Apply the adopted HAL-220 location/overflow and HAL-012 flat stock treatment within their declared scopes. Apply the remaining proposed palette and guidance questions only to an expressly selected profile, otherwise use N/A. Explicit custom styles retain their owners. Use Unverified for missing evidence rather than claiming implementation or acceptance.

34. Within the selected navigation pattern, is current location projected from final resolved state, with history Back distinct from Up and any domain relationship explicitly supplied by the application?
35. Does a cross-location jump use one complete same-root NavigatePath or an explicit application-routed target-host context, without splicing paths or merging history?
36. After denied, unavailable or no-op navigation, are history, path, selection and drafts unchanged, with replacements projected only after their actual final commit?
37. Where visible primary navigation is the selected pattern, are its sections and navigation controls discoverable at rest without depending on a title menu or shortcut?
38. For HAL-220 constrained paths, are genuinely hidden levels reachable through labelled overflow, with real text measurement, no hard clipping and no empty … menu?
39. For stock flat Breadcrumbs, is geometry the same in both palettes, with current text distinct and eligible keyboard cues visible inside their allocation?
40. Do effective navigation and Help shortcuts preserve Capture and text, tree and property-editor routes, with no global interception or fallback after a claim?
41. Does the command palette use the invoking context, request close before token revalidation, run nothing on stale/refused input and follow the real focus-return owner?
42. Are essential instructions visible in the workspace without requiring a tooltip?
43. Where anchored guidance is selected, does it follow the same live target, hide when placement is invalid and keep its separate controls reachable without covering the target?
44. Is proposed dotted guidance emphasis neutral, distinct from focus/pending/alarms in greyscale and omitted wherever it would cover a more authoritative cue?
45. Does each action step advance only on confirmed success for its intended target, with Show me/reveal owned by the application and all procedure controls separate from the passive callout?
46. Can the user see alarms and operate the workspace during guidance, with no procedure timer, dimming, blocked input or implicit focus transfer?
47. Where training is selected, is data isolated from live writes and the persistent band clearly labelled, with a reachable Exit action and enough room for its focus cue?

Record accepted for the named scope, needs correction with concrete findings, or unverified with the missing evidence. Do not infer completion of framework contracts from this advisory checklist.

---

## 23. Implementation names in Halcyon

Use actual public components and checked composition rather than application copies of their paint or routing.

- [Theme](../src/core/theme.rs) supplies `Theme::dark()`, `Theme::light()`, `Theme::dark_with_density(DensityMode::Compact)` and `Theme::light_with_density(DensityMode::Comfortable)`. `DensityMode::Regular` is the default. `Intermediate30` is distinct.
- [Composition](../src/core/composition.rs) supplies `split_pane`, `scroll_area`, `viewport_content`, `form_row`, stacked `form_field`, `underlay` and `inline_frame`. Use the real [Flex](../src/widgets/flex.rs), [SplitPane](../src/widgets/split_pane.rs), [ScrollArea](../src/widgets/scroll_area.rs) and [Divider](../src/widgets/divider.rs) owners.
- Leading forms use [FormRow and FormCaption](../src/widgets/form_row.rs), [ControlAlignmentGroup](../src/widgets/control_alignment_group.rs) and [RetainedSlot](../src/widgets/retained_slot.rs). [ControlCaption](../src/widgets/control_caption.rs) retains its separate right-caption contract.
- Grouping uses [DisclosureSectionHeader](../src/widgets/section_surfaces.rs) and [GroupBox](../src/widgets/groupbox.rs). Explicit [Panel](../src/widgets/panel.rs) relief remains opt-in.
- Data uses [ListView](../src/widgets/list_view/mod.rs), [List](../src/widgets/list.rs), [TreeView](../src/widgets/tree_view/mod.rs), [PropertyEditor](../src/widgets/property_editor/mod.rs) and [ReadoutTable](../src/widgets/readout.rs). TreeView node checks are not a synthetic CMS data column.
- Passive readings use [StatusMarker, PriorityBadge and ValueReadout](../src/widgets/readout/indicators.rs), [ValuePresentation](../src/widgets/readout/numeric.rs), [RangeIndicator and RangePresentation](../src/widgets/linear_gauge.rs), [LineChart and Sparkline](../src/widgets/sparkline.rs), and [InlineHint](../src/widgets/tooltip_surface.rs).
- Actions use [Button](../src/widgets/button.rs) with `with_tone(ButtonTone::Primary)`, `ButtonTone::Destructive` or `ButtonTone::Danger` from the [appearance owner](../src/core/appearance.rs), plus [Toolbar](../src/widgets/toolbar.rs) and [TabBar](../src/widgets/tab_bar.rs). Presentation never supplies permission or a callback.
- [ControlPreview](../src/widgets/control_preview.rs) supplies inert stock state illustrations. It is not a live interaction override.

The stock default is Dark with Regular density. Source names establish available declarations, not completed runtime or platform qualification.

---

## 24. Resolved differences between sources

These seven editorial decisions defer to the adopted owning contracts.

- **Joined parts.** The 2 px board interval is a spacing example. An admitted joined treatment shares one 1 px edge through its owner, not a consumer CSS overlap.
- **Large readout weight.** Use the HAL-012 target of 500 for the large scalar reading, with the actual available value face and authored overrides. A board's 600 sample does not replace it.
- **Density name.** Standard is the board caption for Regular. Relaxed names Comfortable on the board. Intermediate30 remains a different recipe.
- **Label column.** Use one measured maximum caption per related aligned group plus 10. The value 130 is an authored reference only.
- **Action bar.** The stock desktop reference is 40. A 40–42 sketch range does not replace that scope or remove actual content-fit requirements.
- **Tertiary contrast.** Shortness is no exemption. Required units, hints and metadata need the same local text target. Record the supplied low-contrast pairs as findings where applicable (K-4 and K-5).
- **Dialog backdrop.** The rgba samples in X-1 and Appendix A are board references only. The real modal owner resolves its admitted scrim, shadow and lifetime.

---

## 25. Navigation, command palette, help and guided procedures

**Section review baseline** 5464d56f979c6d6b31523aa899cf03661552a724, 2026-12-31. Sections 0–24 retain their earlier review baseline.

This section is advisory application design under [HAL-404 §6.1 and §12](specs/SPEC-HAL-404-Application-Chrome-and-Command-Surfaces.md). The patterns are choices for a task, not a universal shell. New dimensions are proposed Regular references in logical px, with the same geometry in both palettes. Existing Theme roles and explicit styles retain their owners.

Keep three scopes distinct. Breadcrumbs project one externally resolved path under [HAL-220](specs/SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md), including an explicitly supplied domain location. The 2026-12-31 scoped amendments adopt hidden-level overflow, flat stock [HAL-012](specs/SPEC-HAL-012-Theming.md) presentation and the corresponding [HAL-328](specs/SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md) route after this section's review baseline. Remaining palette, badge and guidance proposals are design directions, not declarations of implemented controls. Review only the applicable scope, with N/A or Unverified where appropriate.

### 25.1 Location, history and structural parent

| Concept | Question it answers | Owner or proposed presentation |
|---|---|---|
| Current Breadcrumbs | What is the current resolved path? | External NavigationHost projection, without hierarchy discovery or a chronological history list |
| Declared domain location | Where is this object in the application's declared structure? | Application-authored complete path such as Plant › Area › K-2102, admitted by HAL-220 §3 |
| Back / Forward | Which retained committed location precedes or follows this one? | Host-local HistoryBack / HistoryForward |
| Up | What preceding entry is the intended parent in this application's path? | Explicit NavigateUp, separate from history traversal |

- NV-1. HAL-220 Breadcrumbs project the supplied resolved path, which can be a declared domain location or an ordinary navigation sequence. They do not infer taxonomy or display the host's chronological history list. Any root-to-object relationship is supplied by the application.
- NV-2. Keep HistoryBack, HistoryForward and NavigateUp distinct. In the existing host mechanics, accepted Back/Forward move the history cursor. An accepted state-changing Up creates one new committed state. Guard and commit ownership remain with the navigation application, not the controls.
- NV-3. A same-host alarm-to-equipment jump changes Plant › Alarm log to Plant › Area › K-2102 through one guarded NavigatePath. From the compressor, Back returns to Alarm log, whereas Up opens Area. If Up commits, the next Back returns to K-2102. These are separate choices from the same compressor state, not successive edits to a history list. The [native example](../examples/breadcrumbs.rs) uses one host and complete declared entries.
- NV-4. The application supplies complete entries and any declared domain relationships. Breadcrumbs project the final resolved path without computing, reordering or discovering it from widgets or focus. Empty input still produces no output under HAL-220.
- NV-5. Use one NavigatePath with the complete destination path for an alarm-to-equipment, related-record or object-search jump. NavigateTo mechanically appends a new entry or returns to an equal ancestor. It does not discover a domain edge. Use it for a child only when the application has explicitly established that relationship.
- NV-6. A supplied path begins with the owning host's exact immutable root NavigationEntry and contains no duplicate complete entry. Preserve node identity, parameters and restoration key. Matching a route ID alone is insufficient. Do not splice a destination path into the old path or duplicate its root.
- NV-7. Reproject only after the actual final commit, including an accepted replacement. Denied, unavailable and no-op requests consume no history or drafts. Under [HAL-310 §22](specs/SPEC-HAL-310-Navigator.md), Navigator emits semantic intents and receives the committed projection with its resolved source. Ordinary activation observations are not commit acknowledgements.
- NV-8. Leaving a location with pending changes follows the application's existing guard and draft policy under F-19 and F-20. A navigation widget does not discard drafts. A replacement must pass the same final-destination qualification as an ordinary request.
- NV-9. Returning to a list should restore filters, selection and scroll only when the application has retained the required data and its restoration policy supports it. An optional restoration key is part of the complete entry identity. It does not guarantee restoration.
- NV-10. Each host keeps independent history and an explicitly bound destination context. A cross-host operation is routed by the application to a target-local path under the [237/247 boundary](specs/SPEC-HAL-247-Runtime-Authority-Map-Post-Navigation.md). It is not cross-host Back, ambient routing by focus or an unconditional HAL-228 change.

The following conceptual entries illustrate the complete identities in the same-host example. These are application values, not a new API.

| Entry | Node identity | Parameters | Restoration key |
|---|---|---|---|
| E₀ | Plant | site=west | plant-overview |
| L | Alarm log | site=west, state=active | alarms-west |
| A | Area | site=west, area=export | export-area |
| K | Equipment | site=west, tag=K-2102 | equipment-K-2102 |

The exact E₀ value is the host's root in every path. From [E₀, L], request NavigatePath([E₀, A, K]) once through the guard. On commit, the host records that one destination state. From [E₀, A, K], Back can select the retained [E₀, L] state. Alternatively, Up can commit [E₀, A], after which Back selects [E₀, A, K]. No caller constructs history entries or infers domain links. [NavigationEntry and NavigationHost](../src/model/navigation_host.rs) own the actual mechanics, including complete-entry equality.

### 25.2 Choosing a composition pattern

Choose by the main task under HAL-404 §6.1. A hybrid application can use different patterns in different sections while keeping each section understandable.

| Pattern | Use when | Suggested elements |
|---|---|---|
| Operations and control room | People monitor a process and move from overview to area, equipment and faceplate | Visible primary sections, overview first, a declared location presentation, separate history controls and priority badges, alarm list reachable in one activation |
| Record-centric administration | People manage lists and records of several types | Labelled section rail, list/detail when both fit or a list-to-record transition, explicit location and return context |
| Document and tool work | People edit documents, models or configurations | Project/object tree, document or peer-view tabs, selected-object inspector and active-document commands |
| Settings | People change groups of preferences | Visible groups, measured settings rows and hints, a pending count plus Revert/Apply where editing is deferred |

- NV-11. In an operations pattern, prefer a faceplate in a suitable inline pane or nonblocking panel. Use NV-5 for a cross-location jump and retain access to urgent alarm information. Opening a faceplate never implies acknowledgement.
- NV-12. In a record-centric pattern, keep current-section and selected-record cues independent. Use W-24 where the actual row owner admits that treatment. A Customers › Customer 1042 location is explicitly authored under NV-1. Details, Orders and History are peer views of that record.
- NV-13. In a document pattern, keep the selected object, its tree projection and inspector subject consistent. Unsaved document tabs can use the F-19 pending cue where admitted. Closing a document is distinct from changing its view and follows the application's guard.
- NV-14. In settings, keep groups visible and search supplementary. A domain breadcrumb is useful only for a sufficiently deep chosen hierarchy, such as three levels, explicitly authored under NV-1. A flat settings page needs no decorative path.

### 25.3 General navigation rules

- NV-15. For the selected visible-navigation pattern, expose primary sections at its declared minimum size through a labelled rail, tree or small peer TabBar. A menu or shortcut can supplement it. This design target does not invalidate a conforming stock control or require every application to use that shell.
- NV-16. A collapsible rail or tree needs a visible labelled way to restore it. Prefer visible primary navigation on first use. Below the supported layout size, keep an explicit reachable overflow route rather than silently dropping destinations.
- NV-17. Use tabs for peer views and avoid nested strips or using one strip as a multilevel hierarchy. A small flat application's primary screens can be peers too. Preserve [TabBar's ownership](specs/SPEC-HAL-219-TabBar-Control-Invariants.md).
- NV-18. Control Room's current 40 px [header](../examples/control_room/heading.rs) uses one visible stock TabBar with 01 Widgets, 02 Fields, 03 Forms, 04 Composition and 05 Density. Its intrinsic Regular strip is 28 px and vertically centered. Each entry's passive hint retains the full sheet title, description and actual shortcut. A compact supplementary all-sheets chooser and the [Normal Ctrl+Shift+1–5 screen actions](../examples/control_room/navigation.rs) remain available in the [application](../examples/control_room/main.rs). This records the implementation after this section's review baseline, not a universal shell.
- NV-19. Make navigation legible at rest. Use familiar names on rail/tree rows and an accessible name plus tooltip for an icon-only action. Stock Breadcrumbs use › separators. A navigation target should not become discoverable only on hover.
- NV-20. Show the current primary section with the actual owner's neutral selection treatment. A proposed rail can use the W-24 leading bar. Tabs keep their own W-23 cue. Do not substitute focus cyan for current-location state.
- NV-21. Name sections with the user's nouns, such as Alarms, Customers and Invoices. Framework names and internal IDs are not destination labels.
- NV-22. For a selected hierarchy/history shell, the proposed 40 px bar orders Back, Forward, optional Up, a 1 px strong divider with 4 px margins, the location presentation and trailing application controls. Use 12 px side insets and vertically centered controls. Other shells keep Y-1.
- NV-23. Where history exists, keep Back and Forward visible with independent mechanical can_history_back/can_history_forward projections. Those flags indicate a possible traversal, not permission or guaranteed guard acceptance. A shell with no history needs no invented history buttons.
- NV-24. Proposed compact navigation buttons use 26×26 at Regular, 22 at Compact and 30 at Comfortable, a 2 px gap and 14–16 px icons. Resolve real button roles and measure captions or tooltips from actual content. Name the action and available destination, such as Back to Alarm log or Up to Area, and display only its effective shortcut.
- NV-25. App-owned history candidates remain Alt+Left/Right on Windows/Linux and Cmd+[ and Cmd+] on macOS, only where the existing action policy admits them. The Breadcrumbs and Navigator examples bind structural Up to Normal App-layer Alt+Up on Windows/Linux. They leave Cmd+Up unbound on macOS, where TreeView and PropertyEditor routes include MoveFocusPrevious. Each example retains visible Up and palette access. Bind no unconditional global navigation handler and display only effective bindings.
- NV-26. Preserve HAL-020B/D and [HAL-328](specs/SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md) priority, Capture and the focused owner's existing navigation/editing routes. An app navigation action can run only if the key remains unclaimed and that action is available. There is no navigation fallback after another owner claims or refuses it.
- NV-27. Keep destinations keyboard-reachable through their admitted controls. An accepted content change follows the actual focus/restoration owner. It does not universally move focus to the first child or treat navigation as activation.
- NV-28. Navigation rows or tabs can show A-7 priority counts. An ancestor-badge extension remains a separate design proposal, measured as part of its item. Keep the whole badge visible and do not turn crumb text into alarm color. The scoped Breadcrumbs adoption adds no badge API.
- NV-29. For the proposed responsive shell, let lower-priority commands and the middle path yield before losing current location and history access. Use labelled overflow where needed. Measure controls and their focus clearance at the actual width rather than assuming a nominal minimum fits.

### 25.4 Proposed flat breadcrumb appearance

The flat stock treatment below was adopted in the scoped 2026-12-31 HAL-012/HAL-220 amendments. The heading and section review baseline retain the proposal's history. Additional planning references and accessibility advice do not assert implementation or platform support. Explicit custom styles and the optional current-crumb menu retain their owners.

- NV-30. Flat stock Breadcrumbs use actual themed typography. Planning references are single-line 13/18 at Regular, 12 at Compact and 14 at Comfortable, subject to the configured face and metrics. Ancestors use weight 400 and secondary ink (#a6aaae / #424242). Current uses true 600 and primary ink (#e3e5e7 / #1d1d1d). The decorative › uses the theme's muted role, with the contrast considerations of K-1..6.
- NV-31. The adopted stock profile omits the capsule, gradient, resting fill, border and rounded corners. Keep radius 0 and identical geometry in both themes. Preserve explicit nonstock appearance and typeface choices.
- NV-32. Stock crumb height follows the density's 22/26/30 controls, with horizontal inset 4/6/8 for Compact/Regular/Comfortable. Center the real text vertically and account for its measured font.
- NV-33. Put 2 px between each padded crumb and its adjacent separator. At Regular, the two 6 px paddings plus two 2 px gaps give 16 px in addition to the separator glyph. Omit a trailing separator.
- NV-34. Stock hover uses primary underlined text without changing metrics. The earlier proposed hover (#474a4d / #f7f7f7) and pressed-face (#2a2c2e / #d8d8d8) examples remain styling references, not extra stock Breadcrumbs states. Opening a menu does not invent a pressed fact.
- NV-35. The current crumb is passive by default, with no navigation activation or focus target. Keep HAL-220's explicitly configured current-crumb menu independent of the hidden-level menu. Neither menu gives the widget routing authority.
- NV-36. The adopted scoped route has one focus owner and an internal target. Left/Right skips disabled or passive entries. Eligible ancestor and overflow cues use the focus role (#86c1dc / #126b8f), 2 px with 1 px clearance inside allocation. Only explicit menu activation may request its existing Capture lifecycle. Preserve actual activation precedence and add no global shortcut.
- NV-37. Treat separators as decoration, not part of a destination's accessible name. Project location/group semantics only through supported accessibility owners under K-14. This is not a platform-support claim.
- NV-38. Hover never navigates. A qualified ancestor activation requests that explicit path prefix through its bound navigation context. Only an actual final commit changes the displayed location.

### 25.5 Proposed long-path overflow

HAL-220 §3 now admits measured overflow from the supplied preceding entries. It remains distinct from the explicitly configured current-crumb menu. Further presentation advice below stays advisory.

- NV-39. Show the complete supplied path when it fits. Otherwise prefer root, parent and current, then root and current, then overflow with current. Replace omitted preceding entries with one … control in path order. References of 64 px for root and 96 for current are planning offers, not forced widths or guarantees. Do not shorten a short label to meet those numbers. At an extreme width, prioritize reachable overflow where it fits rather than paint or publish hits outside allocation.
- NV-40. Widening reverses the collapse choices from the full supplied path. Resolve from current measurement at Layout, not an accumulated hidden-path copy. Theme swaps preserve the current committed identity.
- NV-41. Do not hard-clip, fade or wrap path labels. Shortening must preserve graphemes and shaped clusters, with complete identities reachable under T-8. Stock shortening currently uses a trailing ellipsis. Middle ellipsis where an ID's end distinguishes it remains additional design advice, not an implemented option. Keep units and badges intact. A passive current crumb needs a page/pane heading or another admitted display of its full name.
- NV-42. The … target shares the ancestor height and admitted states. Explain its hidden-level meaning, using the supported accessible projection under K-14 without claiming new platform delivery. A richer visible label such as Path remains profile advice where supported. Show the control only when at least one preceding entry is hidden, never for an empty menu.
- NV-43. The hidden-level menu lists those supplied entries in order, with full labels, enabled state and exact original IDs. Use W-26 menu roles, 1 px edge (#62666a / #929292), 3 px vertical inset and 24 px Regular rows. Bound both axes to the real window and scroll when necessary. Do not infer new targets or overload an application ID as an overflow sentinel.
- NV-44. Choosing an overflow entry requests that explicit prefix. Opening, closing or dismissing the menu does not navigate. Escape and focus return follow the actual popup/focus owner, not a global handler.
- NV-45. Keep the stock 2 px cue plus 1 px clearance inside the target allocation. An authored 40 px bar can leave 3 px outside each side of a 26 px control, giving a 32 px planning offer. That outer space does not enlarge the control or its hit target. Measure wider labels and narrow allocations instead of relying on the reference alone.

### 25.6 Wizards and steppers

[HAL-233](specs/SPEC-HAL-233-Step-Oriented-Surface-Progression-Contract.md) remains Draft. These are application-design choices, not adoption of its proposed progression system.

- NV-46. Prefer a grouped form. Consider a wizard when later fields substantially depend on earlier answers, an external validation must precede further work, or an infrequent consequential task needs a final review. Commission device and Import customer records are examples. Length alone is insufficient.
- NV-47. A useful proposed wizard has 2–6 task-named steps. Name a consequential final action for its result, such as Import 120 records, after showing the entered values.
- NV-48. A proposed passive step band has a 30 px minimum, band tone (#303234 / #d2d2d2), 12 px side padding and one bottom seam. Grow for actual content. Use numbers and 13/18 labels with 12 px gaps and fine separators. Current can use 600 primary text and a 2 px neutral underline. Completed can show a check, future secondary text, and error a word plus semantic ink. Avoid decorative connected circles or cyan progress.
- NV-49. A step is interactive only when the application declares that jump as valid. Retain the HAL-233 draft distinction between visited-step jumps and ordinary progression, with complete destination paths. At narrow widths, Step 3 of 5 · Map fields is a readable summary. Passive steps gain no focus target.
- NV-50. Group Cancel, Previous and Next or the final action at the trailing edge of the F-21 bar. Previous is a declared backward step transition, not HistoryBack. It uses the intended complete path and guards rather than editing navigation history.
- NV-51. Preserve entered values according to the declared step/draft policy. Cancel does not report partial completion. Explain actual loss before leaving when required by that application, without inventing a universal confirmation or authorization policy.

### 25.7 Command palette appearance

Current [ActionPalette](../src/widgets/action_palette.rs) owns its query. [ActionPaletteModal](../src/core/action_palette_modal.rs) uses a centered preferred 600×400 offer with 30 px result pitch. The 560 px, top-anchored, stock-field and rich-row design below is a proposed profile. It does not describe the current owner or authorize a second query/editor.

- CP-1. Use the existing palette and action/modal owners for current commands, not a local copy. Where useful, offer a visible Command palette action displaying its effective shortcut. The proposed richer profile needs its own explicit owner decision.
- CP-2. Proposed profile only, use a 560 px preferred width and a top position 48 px below the window top, after the 40 px shell plus 8. Clamp both axes with 12 px window insets. At short heights reduce content capacity. Typing should not cause unnecessary horizontal movement.
- CP-3. Proposed surface uses menu roles (#2e3033 / #f5f5f5), the 1 px menu edge (#62666a / #929292), radius 2 and only an admitted detached shadow. It is not a new stock palette material.
- CP-4. The proposed query presentation is one stock TextField, inset 8, 26 px high at Regular, with Run a command… and a fine seam below. An owner revision must preserve one palette query source, not mirror it into a second draft. Current query and focus behavior remain unchanged.
- CP-5. Proposed results use 24 px Regular rows, 20 Compact and 28 Comfortable, with 3 px vertical inset. Twelve single-line rows is a maximum, not a guarantee. Short windows, multiline reasons and headers reduce that count. Keep reachable scrolling and real scrollbar clearance.
- CP-6. Proposed rich rows have 8 px side padding, 13/18 primary command text, an optional category 8 px after it in readable 12 px secondary ink, and a trailing effective shortcut. Measure the parts and let the name yield before clipping a required reason or key label.
- CP-7. Proposed selected results use neutral menu highlight (#4a5056 / #c5cdd1) and a 3 px neutral leading bar (#d5d8da / #303538), distinct from pointer hover. Preserve existing actual marks and selection semantics. Do not infer checked state or use focus cyan.
- CP-8. A proposed unavailable result pairs disabled command ink with a readable reason such as Select a pump first. Increase row height for a second line rather than clipping the reason. This display does not grant authorization or require a stale picker to remain open.
- CP-9. Proposed group headers use passive 24 px band rows (#303234 / #d2d2d2), 12 px primary text at 600. Their height counts against available capacity.
- CP-10. A proposed 24 px footer uses outer-chrome roles (#1c1d1f / #c9c9c9), a top seam, 8 px side padding and readable 12 px hints such as ↑↓ Select · Enter Run · Esc Close. Show only routes actually admitted by the active owner and platform.
- CP-11. Show an explicit no-results message naming the actual query, such as No commands match "query". Do not represent an empty result as an unexplained blank list.

### 25.8 Command palette behavior

[HAL-020B](specs/SPEC-HAL-020B-Contextual-Action-Resolution-and-Dispatch-Contract.md) and [HAL-020D](specs/SPEC-HAL-020D-Action-Execution-and-Scope-Lifecycle.md) own resolution and execution. Proposed presentation does not change picker close or token revalidation.

- CP-12. Preserve existing Cmd+Shift+P on macOS and Ctrl+Shift+P on Windows/Linux through their admitted action route. Opening retains the qualified invoking context and follows the palette's query/focus owner. No global interception or bypass of a higher-priority claimant follows from this guide.
- CP-13. Project commands from the explicit invoking context and current Action projections. Do not add unrelated scopes or treat the opening snapshot as permanent permission.
- CP-14. Use the same verb-and-object name as menus/toolbars, such as Acknowledge alarm or Export invoice. Use an ellipsis consistently when the command opens further input.
- CP-15. Rank through the existing deterministic search for a given current input and projection. Live availability/context changes may re-evaluate results even when the query is unchanged. Preserve a surviving selected identity where valid rather than freezing stale rows.
- CP-16. Up/Down and Enter follow the palette's admitted result-navigation/activation route while query editing remains with its owner. A qualified result click may activate; hover does not. Keep current input priority and exactly-once action handling.
- CP-17. Submit the existing context-bound activation token. The execution owner revalidates the target, scope, availability and permission. An ActionId or a visible row alone is not authority.
- CP-18. The current picker requests closure, then queues its token for execution revalidation under HAL-020B/D. A stale or refused token runs nothing and never retargets. Do not require the closed picker to remain open or invent an inline refusal reason there. A keep-open/reason workflow would need a separate contract.
- CP-19. Palette activation preserves each command's actual confirmation and authorization policy. It neither bypasses required confirmation nor introduces confirmation where the application has none.
- CP-20. Escape closure, release of Capture and focus return follow the active owners. Restore the qualified invoking target only where still valid and eligible. A command that navigates or opens another surface follows that destination's focus policy, not a universal first-child rule.
- CP-21. A palette is an accelerator. Keep essential commands discoverable through appropriate visible controls or menus and primary navigation visible within the selected application pattern.

Domain-object search is future capability, separate from current commands and not an implementation requirement.

- CP-22. A future Go to object mode needs its own label and placeholder, such as Go to tag, equipment or record…. Cmd+P or Ctrl+P is only a possible app-owned binding when unclaimed and permitted by context. It is never a new global shortcut.
- CP-23. Future object rows can show type, name/tag and declared domain path, such as Compressor · K-2102 · Plant › Area. Use the path to distinguish identical names. That text does not change current Breadcrumbs semantics.
- CP-24. Recheck access and complete destination identity before a future object jump. Use an explicit same-host NavigatePath or the application's explicit target-host route under NV-10. Do not reveal objects the user is not allowed to know about.
- CP-25. If a future design combines commands and objects, keep them under distinct labelled groups rather than an ambiguous result list. Preserve existing command marks and execution tokens.
- CP-26. Future loading and failure rows identify current work, the actual cause and an available retry. Do not present stale results as current.

### 25.9 Contextual help

- H-1. Make ordinary navigation and actions understandable from the workspace. Help does not repair hidden primary navigation within a selected visible-navigation pattern.
- H-2. Put essential ranges, units, prerequisites and consequences beside their control in normal flow. Use readable 12 px secondary ink with a 6 px reference gap. Do not repeat the label.
- H-3. A tooltip may add explanation or an effective shortcut. It is not the sole location of instructions needed to complete the task or work safely.
- H-4. TooltipSurface and InlineHint remain passive under W-28. Ordinary tooltip padding stays 8 horizontally and 4 vertically. Separate reachable help controls do not turn the informational surface into an action target.
- H-5. Longer help can occupy an ordinary pane/inspector area with panel roles (#26282a / #e1e1e1), one seam, 12 px padding and 13/18 text. Longer reading follows 20.3. Offer a visible Help control. F1 on Windows/Linux or the application's Help menu/Cmd+? on macOS is conditional on its actual action policy, availability and unclaimed input. Show only the effective shortcut, with no fallback after another owner claims it.
- H-6. Describe the current location and selected object, naming it when ambiguous, such as K-2102 · Compressor. Reproject from current application context unless the user explicitly pins that help.
- H-7. Write actions and results in domain language, such as Enter a setpoint between 0 and 85.0 bar, then choose Apply. Keep framework internals out of task help.
- H-8. Empty states follow O-3/O-4. Errors follow F-13 and state a known corrective action. Do not invent a remedy or imply a retry is authorized.
- H-9. Avoid automatically opening help on first launch. A visible nonblocking offer can invite explicit start. Remember dismissal only through the application's declared persistence.

### 25.10 Proposed anchored callouts and guidance emphasis

[HAL-227 §§7–8](specs/SPEC-HAL-227-Tutorial-Coachmark-Guided-Hint-Sequencing.md#8-placing-an-explicit-passive-hint-2026-12-31) admit the existing linear controller and explicit passive placement in a qualified workspace. The richer material, connector and dotted emphasis below remain a desired visual profile, not implemented HAL-316 facilities or an extension of ordinary tooltip payloads.

- H-10. Use the existing [passive hint placement](../src/widgets/tooltip_surface/anchored.rs) for TooltipSurface, retaining [native popover placement](../src/core/app/anchored_popover.rs) for its interactive scope. The application maps each active step to its current mounted target in a declared workspace. The presentation owner requalifies that same offer after layout, scroll, resize, density, scale or splitter changes. Do not advance/restart the controller to reposition it or infer a generic annotation implementation.
- H-11. Qualify against the target's current visible region and inherited clips. If it is unmounted, obscured or entirely out of view, hide the callout and emphasis until the same intended target is valid again. Do not retain a stale coordinate or switch to another matching-looking control.
- H-12. Keep the instruction and separate procedure controls reachable while the target is hidden. An application-owned Reveal or Return to step action can use H-23. The passive callout owns neither operation.
- H-13. Proposed callout material uses menu roles (#2e3033 / #f5f5f5), 1 px menu edge (#62666a / #929292), radius 2 and only an admitted shadow. Use 12 px horizontal and 8 px vertical padding, a 320 px maximum width and 12 px window insets. Clamp both axes. This is distinct from ordinary W-28 tooltip material.
- H-14. Proposed content is an optional 13/18 title at 600, one to three short 13/18 instructions and an optional counter. Keep buttons, links and inputs outside the passive callout. It takes no focus, pointer hit or hover state.
- H-15. A multistep counter such as 1 of 4 uses tabular 12 px secondary text, on a first line 4 px above the instruction/title. Repeat it in the procedure bar. A standalone hint needs no invented counter.
- H-16. A proposed 1 px straight or orthogonal connector can use neutral primary ink (#e3e5e7 / #1d1d1d). It joins the facing callout edge to the qualified emphasis without covering another callout, focus cue, neighboring control or alarm. Omit it if no safe route exists, rather than invent a pointer tail or animation.
- H-17. The adopted passive placement uses an 8 px gap and tries below, above, right and left, centering toward the target and clamping along that edge inside a 12 px qualified workspace inset. The proposed richer callout may follow the same spacing. Use an admitted fitting placement, not a post-paint translation or stale rectangle.
- H-18. Never cover the target or controls, alarms and confirmation information needed for the task. If no safe placement fits, omit the floating callout and retain the full instruction in the reachable procedure bar. Emphasis also remains subject to H-19.
- H-19. Proposed emphasis is a neutral 2 px dotted outline with radius 0 and a 4 px outside offset, no fill. The 2+1 px focus reference remains independent. Neither the outline nor connector may cover actual focus, pending feedback, a neighbor or an alarm. Clip only within an admitted region and omit unsafe emphasis rather than pushing it inward over a cue. Dots distinguish it from the scoped offline/read-only dashed treatment.
- H-20. The adopted linear profile has one active step. A separate static annotation may use the proposed visual vocabulary but cannot start, advance or dismiss that procedure. It adds no sequencing authority.
- H-21. Expose instructions through the actual supported accessibility projection where available under K-14. A step change does not itself move keyboard focus or establish assistive-technology support.

### 25.11 Guided procedures, Show me and training

- H-22. A guided procedure is an explicit user-started aid to a task with declared results, such as acknowledging an alarm or confirming a setpoint change. Do not start a tour automatically.
- H-23. Show me is an application-owned action. It first requests authorized navigation through the existing guarded route, using the intended complete path for a cross-location jump. A denied or unavailable request stops with a readable reason. After actual commit, verify the final destination, including any redirect, and the intended current target. If either differs, stop. Only then may ordinary app commands select a tab, expand a section/tree and reveal the real control before projecting the hint. The controller never navigates, simulates input or falls back to coordinates.
- H-24. Reuse [TutorialController](../src/model/tutorial.rs) within HAL-227 §7's existing linear start/signal/dismiss and Show/Hide profile, with §8's passive placement. Do not adopt unimplemented graph or persistence facilities. HAL-316 remains Draft and its revised §8 leaves sequencing and action success with the existing controller and application. It supplies no second guide, timer or input route.
- H-25. Advance an action step only on the application's confirmed success signal for the intended current target at its real settlement boundary. A click, key, focus change, elapsed time or stale success for another target is insufficient. A refused operation leaves the step active and its error with the normal owner.
- H-26. An informational step may advance through an explicit Next control. A manual acknowledgement or Skip is independent of task success. Do not report a skipped action as completed.
- H-27. Put actual procedure controls in a separate in-flow bar at the pane bottom above its footer. Use a 40 px minimum, action-bar roles (#222325 / #d8d8d8), one top seam, 12 px side insets and room for eligible focus. Leading name and counter have an 8 px gap. The instruction uses readable secondary ink. Trailing Skip, Dismiss and Next/Finish have 6 px gaps where supplied. Wrap/grow when needed. If the callout is hidden, the bar retains the full instruction rather than ellipsizing its only copy.
- H-28. Next is for informational steps. An action step keeps its instruction until confirmed success. Offer Skip only where the application's declared policy permits it, and record it independently. Omit it for safety-critical work where that policy forbids skipping. Keep an ordinary reachable Dismiss action.
- H-29. The linear procedure owns no timer, delayed appearance, expiry or auto-advance. A hint remains until the step/context changes or explicit dismissal. This does not alter an ordinary tooltip manager's separate dwell policy.
- H-30. Guidance does not dim the workspace, block input or displace urgent operations. Keep critical alarms visible and usable through their actual surface/order owners. An annotation introduces no emergency or authorization policy.
- H-31. If the application context leaves the intended step, keep the current linear step and a reachable Return to step action where appropriate. Requalify through H-23 before showing its target again. Never pull the user back automatically. Required navigation can itself be the declared action.
- H-32. The controller executes no app action, changes no data, simulates no input and reads no widget tree. Explicit Show me/reveal belongs to the application. Removing the guidance composition leaves normal commands and task behavior intact.
- H-33. After the declared sequence finishes, remove its callout/emphasis and show a short result with a Close control. Distinguish skipped steps from confirmed success. Restart begins at the first linear step.
- H-34. Training is an optional application direction using isolated data and storage, with no write connection to live equipment, messages or production records. The application owns that separation. Neither a banner nor the tutorial controller creates it.
- H-35. A training band carrying Exit training has a 40 px minimum, actual measured Button and focus clearance, growing as needed. Use band roles (#303234 / #d2d2d2), a bottom seam and 13/18 text at 600 reading TRAINING · Simulated data. A passive band without an action can have a 30 px minimum. Preserve both palettes and a noncolor label.
- H-36. Enter and exit are explicit application actions. State whether training data will be retained or discarded and prevent it entering the live workspace. Training must not hide live alarms for which that user remains responsible. Their presentation stays with the live application.
- H-37. An application can reset training for a known start or explicitly offer resume under its own persistence policy. TutorialController keeps the active step in memory. The application owns any saved progress and must verify the intended target before resuming.

### 25.12 Profile-specific anti-patterns

Judge adopted stock Breadcrumbs within the scoped HAL-220/HAL-012 clauses and respect explicit custom styles. Other proposed profiles still require selection before review.

| Anti-pattern within the selected scope | Why it fails | Use instead |
|---|---|---|
| Presenting visit history as the domain location | Back and declared parent become ambiguous | App-authored resolved location under HAL-220, with separate host-local history |
| Capsule or gradient in stock Breadcrumbs | Conflicts with the adopted scoped stock treatment | Flat stock text, retaining explicit custom styles |
| Hiding primary sections in a title menu when visible primary navigation was selected | Conceals the chosen workspace structure | Labelled rail/tree/tabs or admitted labelled overflow, not an automatic rejection of the current Control Room menu |
| Hard-clipped paths or an empty … menu | Loses identity or invents an affordance | Measured overflow with actual hidden entries and full labels |
| Timer-driven or blocking task tours | Confuses interaction with success and interrupts work | Explicit start, confirmed intended-target success and independent Skip |
| Emphasis covering a focus cue, neighbor or alarm | Hides more authoritative information | Safe neutral dotted emphasis or omission |
| Essential instructions only in a tooltip | The task depends on transient discovery | Normal-flow instructions and reachable help |
| Actions inside a passive callout | Adds a conflicting input owner | Separate ordinary procedure controls |
| Training connected to live writes | Practice can alter real records/equipment | Explicit application-owned isolation and a persistent labelled band |

### 25.13 Relationship to rules, specifications and source

The cross-references in earlier sections preserve their existing meanings.

| Existing rule | Section-specific relationship |
|---|---|
| W-23 | Peer tabs retain their owner. NV-18 records Control Room's visible five tabs in its 40 px header, with the supplementary chooser and Normal screen shortcuts preserved. Entry hints use the adopted opt-in TabBar owner. |
| Y-1 | NV-22 supplies one optional application-shell arrangement, not a universal replacement title. |
| A-7 | NV-28 can project existing priority badges without changing alarm or navigation authority. |
| K-7, K-8, K-9 | Current key routing, passive text and focus remain authoritative. New shortcut candidates need explicit app availability and an unclaimed route. |
| C-7 | Location and proposed emphasis stay neutral. Eligible focus and pending feedback retain the accent. |
| F-12 and W-28 | Essential help stays in flow. Current tooltip/InlineHint owners stay passive. A proposed callout does not revise their payload or manager. |

| Reference | Current status and consequence |
|---|---|
| [HAL-219](specs/SPEC-HAL-219-TabBar-Control-Invariants.md) and [HAL-220](specs/SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md) | Binding controls. HAL-220 §3 admits externally declared domain locations and measured hidden-level overflow, without hierarchy discovery or history ownership. Its current-crumb menu remains separately explicit. |
| [HAL-012](specs/SPEC-HAL-012-Theming.md) | Binding adopted appearance. The scoped 2026-12-31 Breadcrumbs addition replaces the stock capsule with flat treatment in both palettes and preserves explicit custom styling. |
| [HAL-228](specs/SPEC-HAL-228-NavigationHost-Navigation-State-Authority-and-Resolution.md), [229](specs/SPEC-HAL-229-NavigationHost-Surface-Scoping-and-Projection-Binding.md) and [231](specs/SPEC-HAL-231-Application-Navigation-Guard-and-Resolution-Override.md) | Retain Draft headers and their applicable existing scoped mechanics/guard boundaries. This guide grants no blanket adoption or change. Complete entries, exact root and final committed projection remain necessary in the current owner. |
| [HAL-232](specs/SPEC-HAL-232-Navigation-and-UI-Governance-Constitution.md) and [247](specs/SPEC-HAL-247-Runtime-Authority-Map-Post-Navigation.md) | Binding navigation governance and runtime ownership. No ambient host discovery, history merging or routing by keyboard focus follows from a design choice. |
| [HAL-233](specs/SPEC-HAL-233-Step-Oriented-Surface-Progression-Contract.md) and [237](specs/SPEC-HAL-237-Multiroot-Navigation-Isolation-and-Delegation-Contracts.md) | Draft step and multiroot contracts. Their explicit backward/jump and target-context distinctions inform the examples without new adoption. |
| [HAL-020B](specs/SPEC-HAL-020B-Contextual-Action-Resolution-and-Dispatch-Contract.md), [020D](specs/SPEC-HAL-020D-Action-Execution-and-Scope-Lifecycle.md) and [328](specs/SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md) | Binding scoped resolution, execution, focus and Capture. Picker close precedes queued-token revalidation. Availability is not permission. No global shortcut or fallback after claim is added. |
| [HAL-227 §§7–8](specs/SPEC-HAL-227-Tutorial-Coachmark-Guided-Hint-Sequencing.md#8-placing-an-explicit-passive-hint-2026-12-31) | The existing linear consumer profile and explicit passive placement are adopted. The parent Draft's unimplemented graph/persistence facilities are not adopted. |
| [HAL-310 §22](specs/SPEC-HAL-310-Navigator.md) | Binding scoped navigation migration. Current [Navigator](../src/widgets/navigator/navigator.rs) consumes a committed projection and application-resolved source and emits into its dedicated intent sink. All current modes consume bounded order windows; Details/List retain their existing grid realization. The other Draft facilities remain unadopted. |
| [HAL-316 §8](specs/SPEC-HAL-316-Annotation-Layer.md#8-relationship-to-guided-procedures) | The proposal remains Draft. Its revised visual-only relationship removes competing sequencing, timing and input authority. No annotation API is adopted or implemented. |

The 2026-12-31 scoped HAL-220, HAL-012 and HAL-328 revisions admit declared locations, flat stock presentation, measured hidden-level menus and their ordinary activation route. The optional current-crumb menu remains a separate explicit choice. Valid same-root NavigatePath mechanics do not themselves change HAL-228. This adoption does not approve the other proposed palette, badge, guidance or product migrations.

The separate HAL-227 §8 addition admits passive target placement through the existing TooltipSurface owner. It does not adopt the proposed richer callout material, connectors, emphasis, training mode or other product directions.

Current [Breadcrumbs](../src/widgets/breadcrumbs.rs), [NavigationHost](../src/model/navigation_host.rs), [NavigatorBody](../src/widgets/navigator/body.rs), [ActionPalette](../src/widgets/action_palette.rs), [ActionPaletteModal](../src/core/action_palette_modal.rs), [TutorialController](../src/model/tutorial.rs) and [anchored placement](../src/core/app/anchored_popover.rs) remain their actual owners. References establish source locations, not runtime conformance.

### 25.14 Open product directions

The remaining application choices below stay open. The scoped Breadcrumbs amendments are adopted separately by their SPECs. This guide approves no further control, binding, contract revision or application migration.

1. Choose each application's declared locations and complete paths within the adopted HAL-220/HAL-012 profile. Ordinary navigation sequences remain valid. The scoped native example is not a product-wide Navigator migration or automatic discovery of domain relationships.
2. Choose whether commands alone suffice or a separate future object-search mode is useful. Define participating objects, authorized target contexts, unclaimed app shortcuts and any combined result view before implementation.
3. Choose which visual-only annotations, if any, to pursue under the revised HAL-316 Draft. Keep HAL-227 §§7–8 as the existing linear sequence and passive placement scope. Connectors and emphasis remain proposals and acquire no timer, input or navigation authority.
4. Other HAL-310 Draft facilities, including distinct Details/List presentation subtrees, remain separate product choices. The projected semantic navigation and bounded order migration is adopted by section 22.

---

## Appendix A. Tokens

Role snapshots below defer to HAL-012 and the linked Theme owners. A board-only sample is explicitly labelled. Derived Light variants and alpha materials are not fixed CSS tokens or sampled pixels.

### A.1 Dark

| Token | Hex |
|---|---|
| workspace | #111213 |
| data well | #17181a |
| field | #1b1c1e |
| active cell | #141516 |
| focused field face | #161718 |
| pressed field face | #141516 |
| track | #151617 |
| top bar / footer | #1c1d1f |
| pane header / tab strip | #1f2022 |
| table row / alternate | #212224 / #242527 |
| toolbar / action bar | #222325 / #222325 |
| panel | #26282a |
| table group row | #2b2d2f |
| disabled fill | #2d2f31 |
| menu | #2e3033 |
| band | #303234 |
| dropdown / neutral banner | #34363a |
| button / hover / pressed | #3b3d40 / #474a4d / #2a2c2e |
| selection | #3c4247 |
| selection bar / active edge bar | #d5d8da |
| toggle on | #4a5056, border #8a9096 |
| active segment | #5b6268 |
| checked | #bcc1c5, mark #151617 |
| menu highlight | #4a5056 |
| seam | #3a3c3f |
| strong line | #4b4e51 |
| field border | #505357 |
| button border / hover | #56595d / #6c7074 |
| control indicator border / hover | #7a7e82 / #c0c4c8 |
| menu edge | #62666a |
| menu separator | #45484b |
| row line | #2c2e30 |
| header right separator | #3d3f42 |
| readout row line / read-only dashed line | #303234 / #45484b |
| text primary / secondary / tertiary / disabled | #e3e5e7 / #a6aaae / #7b7f83 / #5c5f62 |
| section label | #c3c6c9 |
| focus / pending | #86c1dc |
| text selection | #3f6a80, text #ffffff |
| primary button / border / text | #b9bec2 / #cfd3d6 / #121314 |
| primary hover / pressed | #d3d7da / #9a9fa3 |
| destructive / border / text | #4a2624 / #b8483f / #f4a59f |
| destructive hover / pressed | #5e2c29 with #d65a50 edge / #2a1c1c |
| critical / text / tint | #c8372f / #f08078 / #4a2422 |
| error border / face | #e0524a / #2a1c1c |
| warning / text / tint / on-warning text | #e0a526 / #eab648 / #45381c / #1a1405 |
| warning field border / face | #c9962a / #27221a |
| healthy / text / tint | #62b077 / #7cc48f / #25382b |
| healthy tag fill / edge | #222f26 / #3f7a4f |
| advisory / tag text / tag fill / tag edge | #7fb0c8 / #9ccbe0 / #22303a / #4d7387 |
| neutral tag border / text | #5a5d61 / #c3c6c9 |
| chip | #3b3d40 |
| board channel references A–D | #e0a526 / #86b6d6 / #8fc7a0 / #c3a6d6 |
| scrollbar thumb / hover | #4b4e51 / #6c7074 |
| slider extent / thumb | #9a9fa3 / #d5d8da |
| board dialog scrim sample | rgba(8,9,10,.8), not a stock prescription |

### A.2 Light

| Token | Role value or derivation |
|---|---|
| workspace | #c9c9c9 |
| top bar / footer | #c9c9c9 |
| pane header / tab strip | #d0d0d0 |
| panel / toolbar | #e1e1e1 / #e1e1e1 |
| band | #d2d2d2 |
| data well | #f4f4f4 |
| field / active field | #fcfcfc / #fcfcfc |
| pressed field | #f4f4f4 |
| dropdown | #efefef |
| button / hover / pressed | #ededed / #f7f7f7 / #d8d8d8 |
| action bar | #d8d8d8 |
| table row / alternate | #f1f1f1 / #eaeaea |
| disabled control / field fill | #eaeaea / #eaeaea |
| disabled field edge | #b2b2b2 |
| menu | #f5f5f5 |
| seam | #b2b2b2 |
| strong line | #a2a2a2 |
| field border | #999999 |
| button border / hover | #929292 / #777777 |
| scrollbar thumb / hover | #929292 / #777777 |
| control indicator border | #777777 |
| menu edge | #929292 |
| menu separator / row line | #b2b2b2 / #d7d7d7 |
| text primary / secondary / tertiary / disabled | #1d1d1d / #424242 / #555555 / #969696 |
| section label | #424242 |
| primary button / hover / pressed | #383b3d / current accents.hover / primary blended toward typography.primary by .18, with resolved inverse ink |
| destructive rest / hover / pressed | current control face blended with semantic.error at .10 / .18 / .24 |
| destructive edge / ink | semantic.error and the owner's contrasted foreground, not fixed CSS variants |
| checked | #3d4245, mark #ffffff |
| active segment | #484e52, white text |
| focus / pending | #126b8f |
| text selection | #c5dfe9 with owner-resolved contrasting dark text |
| selection / bar | #c5cdd1 / #303538 |
| critical / text / tint | #bf3029 / #a9231d / #f4d9d5 |
| field error feedback | semantic.error edge when not focused/captured, no_match surface blended toward semantic.error by .06 |
| warning / text / tint | #e8b43e / #7a5100 / #f5e7bf |
| field warning feedback | semantic.warning edge when not focused/captured, content surface blended toward semantic.warning by .12 |
| healthy / feedback ink / tint reference | #28733d / #28733d / #dcecde |
| advisory / tag text | #276b88 / actual tag role derivation |
| chip | #d0d0d0 |
| board channel references A–D | #8a5c00 / #256c96 / #2c7946 / #79549b |
| board dialog scrim sample | rgba(35,35,35,.34), not a stock prescription |

### A.3 Geometry (Regular)

Control 26 · row 24 · text 13/18 · gap 6 · pane padding 12 · pane header 30 · band 24 · table header 26 · tab strip 28 · toolbar 36 · action bar 40 · top bar 40 · footer 24 · form pitch 32 · measured caption maximum +10 per related group (130 authored reference only) · form padding 16 · tree indent 18 · shared seam 1 · separate spacing sample 2 · radius control 2, chip/check/tag 1, pane 0 · eligible focus reference 2 with offset 1 · pending bar 3 · selection bar 3 · advisory ring 1.5 · caret 1×15 and selection on the common mark axis.

Compact is 22 / 20 / 12 / 4 / 8. Regular is 26 / 24 / 13 / 6 / 12 and is labelled Standard on the board. Comfortable is 30 / 28 / 14 / 8 / 16 and is labelled Relaxed. Intermediate30 remains separate.
