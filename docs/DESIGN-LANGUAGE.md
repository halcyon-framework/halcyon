# Halcyon Design Language for AI-Composed UIs

## Purpose

This document defines the spatial and logical principles that govern how
an AI agent (Daedalus, Tower, or any MCP client) should compose
professional-grade UI layouts using Halcyon's widget vocabulary.

The composition tools work. The missing layer is *design intelligence*:
how to arrange widgets so the result looks like software designed by a
human with 10 years of UX experience, not a flat dump of widgets in a
vertical stack.

This is a living document. It starts with foundational principles and
grows as patterns are validated through practice.

---

## 1. Spatial Efficiency

### 1.1 Horizontal Before Vertical

Screen real estate is wide, not tall. The default instinct — stack
everything vertically — wastes horizontal space and forces scrolling.

**Rule**: any two or more related fields of similar importance go
side-by-side in a row before stacking vertically.

- First name / Last name → row
- Theme / Font size → row
- Port / Timeout / Protocol → row (three columns)
- City / State / Zip → row

A field only gets a full row when it needs the width (e.g., email
address, server URL, multi-line text area).

### 1.2 Label Placement

Two patterns, chosen by density target:

**Stacked labels** (label above field): spacious, scan-friendly.
Used for primary forms where readability matters. Each label+field
pair is a vertical Flex.

**Inline labels** (label left, field right): compact, dense.
Used for settings panels, property editors, dense forms. Each pair
is a horizontal Flex with label at fixed width and field filling
remaining space.

The AI must choose based on context: a user registration form wants
stacked labels; a settings panel wants inline labels.

### 1.3 Compact Controls in Rows

Checkboxes, switches, and radio buttons are small. Placing one per
row wastes space. Group them:

- 2-4 checkboxes in a horizontal Flex row
- Switches with labels can fit 2-3 per row
- Only isolate a toggle when it's a section-level master switch

### 1.4 Proportional Columns

Forms should use a column grid, not full-width for everything:

- **Single column**: text areas, wide text fields, master switches
- **Two columns**: most label+field pairs, side-by-side fields
- **Three columns**: compact controls (port/timeout/protocol)

The column layout is achieved with nested Flex rows where each
column Flex has appropriate grow/basis.

---

## 2. Logical Grouping

### 2.1 GroupBox as Section

Every logical group of related settings gets a GroupBox. GroupBox
provides visual containment (border + title) that helps users
scan the form structure without reading individual labels.

### 2.2 Section Weight and Ordering

Not all sections are equal:

- **Primary sections** (identity, core settings): top, spacious,
  stacked labels, full-width fields
- **Secondary sections** (appearance, preferences): middle,
  inline labels, two-column layout
- **Tertiary sections** (advanced, diagnostics): bottom, dense,
  compact controls, possibly collapsed by default

The AI should assess section importance and allocate space
accordingly.

### 2.3 Dividers and Spacing

- **Between sections**: GroupBox borders handle this naturally
- **Between action buttons and content**: Divider + FixedSpacer
- **Within a section**: spacing is handled by Flex spacing prop
- **Avoid excessive spacers**: prefer Flex spacing over manual FixedSpacers

### 2.4 Action Buttons

Action buttons (Apply, Cancel, Reset) always go at the bottom in
a right-aligned horizontal row:

```
FlexSpacer | [Reset Defaults] | [Cancel] | [Apply]
```

The FlexSpacer pushes buttons to the right. The primary action
(Apply) is rightmost. Destructive actions (Reset) are leftmost
with visual separation.

---

## 3. Widget Selection

### 3.1 Input Type Matching

Choose the most semantically appropriate widget:

| Data type | Widget | Why |
|-----------|--------|-----|
| Free text | TextField | Open-ended input |
| Multi-line text | TextArea | Paragraphs, descriptions |
| Boolean on/off | Switch | Binary toggle with visual state |
| Boolean opt-in | Checkbox | Consent, feature flags |
| One of N (≤5) | ComboBox | Dropdown selection |
| One of N (visible) | SegmentedControl | All options visible |
| Numeric bounded | Slider | Visual range, approximate |
| Numeric precise | SpinBox | Exact value with step |
| Numeric display | Gauge / LinearGauge | Read-only measurement |
| Time series | Sparkline | Trend at a glance |
| Progress | ProgressBar | Completion percentage |
| Activity | BusyIndicator | Indeterminate work |

### 3.2 Read-Only vs Interactive

Distinguish between display widgets (Label, Gauge, Sparkline,
ProgressBar) and input widgets (TextField, Slider, SpinBox).
Display widgets show system state; input widgets accept user
intent. Don't use a Slider for a read-only value — use a
LinearGauge.

---

## 4. Composition Patterns

### 4.1 Labeled Field Pattern

The most common pattern: label + input widget.

```json
{
  "widget_type": "Flex",
  "config": {"direction": "column"},
  "children": [
    {"widget_type": "Label", "config": {"text": "Email"}},
    {"widget_type": "TextField", "config": {"placeholder": "user@example.com"}}
  ]
}
```

For inline (horizontal) labels:

```json
{
  "widget_type": "Flex",
  "config": {"direction": "row", "spacing": 8},
  "children": [
    {"widget_type": "Label", "config": {"text": "Email"}},
    {"widget_type": "TextField", "config": {"placeholder": "user@example.com"}}
  ]
}
```

### 4.2 Side-by-Side Fields Pattern

Two related fields sharing a row:

```json
{
  "widget_type": "Flex",
  "config": {"direction": "row", "spacing": 8},
  "children": [
    {"widget_type": "Flex", "config": {"direction": "column"}, "children": [
      {"widget_type": "Label", "config": {"text": "First name"}},
      {"widget_type": "TextField"}
    ]},
    {"widget_type": "Flex", "config": {"direction": "column"}, "children": [
      {"widget_type": "Label", "config": {"text": "Last name"}},
      {"widget_type": "TextField"}
    ]}
  ]
}
```

### 4.3 Toggle Group Pattern

Multiple boolean options in a compact row:

```json
{
  "widget_type": "Flex",
  "config": {"direction": "row", "spacing": 16},
  "children": [
    {"widget_type": "Checkbox", "config": {"label": "Use TLS"}},
    {"widget_type": "Checkbox", "config": {"label": "Verify certs"}},
    {"widget_type": "Checkbox", "config": {"label": "Compress"}}
  ]
}
```

### 4.4 Section Pattern

```json
{
  "widget_type": "GroupBox",
  "config": {"title": "Network"},
  "hint": "Connection settings",
  "children": [ ... fields ... ]
}
```

### 4.5 Action Bar Pattern

```json
{
  "widget_type": "Flex",
  "config": {"direction": "row", "spacing": 8},
  "children": [
    {"widget_type": "FlexSpacer"},
    {"widget_type": "Button", "config": {"text": "Cancel"}},
    {"widget_type": "Button", "config": {"text": "Apply"}}
  ]
}
```

---

## 5. Anti-Patterns

### 5.1 Vertical Dump

Placing every widget on its own row regardless of size. Checkboxes,
switches, and small controls should share rows.

### 5.2 Full-Width Everything

Making every field stretch to window width. Port numbers don't need
1200px. Use proportional columns.

### 5.3 Label Repetition

Writing "Port:" as a Label when SpinBox already has a label prop.
Use the widget's built-in label where available.

### 5.4 Deep Nesting Without Purpose

Three levels of GroupBox nesting. Each GroupBox level adds visual
overhead (borders, padding). Two levels max in most cases.

### 5.5 Orphaned Actions

Buttons scattered through the form instead of consolidated in an
action bar at the bottom.

---

## 6. Future Directions

- **Layout templates**: pre-built patterns (settings screen, form,
  dashboard, dialog) that the AI can instantiate and populate
- **Responsive rules**: how layouts adapt when the window is resized
  (e.g., two-column → single-column below 600px)
- **Density modes**: compact/comfortable/spacious presets that
  adjust spacing, label placement, and control grouping
- **Accessibility ordering**: tab order, screen reader flow,
  keyboard navigation considerations
- **Color and emphasis**: primary vs secondary actions, required
  field indicators, validation state visualization
