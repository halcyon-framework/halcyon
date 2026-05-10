# Halcyon Design Intelligence

## Purpose

This document defines the spatial, logical, and semantic principles
that govern how an AI agent (Daedalus, Tower, or any MCP client)
should compose professional-grade UI layouts using Halcyon's widget
vocabulary.

Two layers of intelligence:
1. **Widget selection** — choosing the right widget for each value
2. **Layout paradigm** — choosing the right spatial arrangement
   for the screen's purpose

Every rule here was earned through real composition failures on
real wireframes, and validated against how macOS, Windows, and
professional desktop applications actually lay things out.

---

## 1. Widget Selection — The Hard Rules

### 1.1 The Cardinal Rule

**Ask: "What would a human do with this value?"**

Not "what data type is it" — what does a person PHYSICALLY DO when
they edit it. Type a number? Pick from a list? Toggle on/off? Drag
a range? That physical action determines the widget.

### 1.2 TextField (The Default)

TextField is the most versatile input widget. When in doubt, use
TextField. It handles:

- Port numbers (80, 443, 9090) — user types the value
- IP addresses (1.1.1.1, 192.168.0.1) — user types it
- URLs, hostnames, paths — user types or pastes
- UUIDs, API keys, tokens — user pastes
- Large numbers (250000, 1715284140) — user types
- Any free-form string

**Rule**: if the value is typically typed or pasted, it's a TextField.

### 1.3 SpinBox — VERY Narrow Use

SpinBox has +/- buttons. The user clicks to increment/decrement.

**ONLY use SpinBox when ALL of these are true:**
1. The range is small (≤50 meaningful values)
2. Incrementing by one step is a natural interaction
3. The user will rarely type the value directly

**Good SpinBox uses:**
- Font size (8-32, step 1) — user clicks up/down a few times
- Compression level (1-9) — small bounded range
- Retry count (0-5) — tiny range
- Thread count (1-16) — small range, step meaningful

**BAD SpinBox uses (use TextField instead):**
- Port numbers (1-65535) — nobody clicks 443 times
- Max connections (1000-500000) — absurd with +/-
- Build timestamps — not even a configurable number
- Version numbers — typed, not incremented
- Timeout in milliseconds — range too large
- Key rotation days (1-365) — too many clicks

**The Test**: if reaching the target value from 0 takes more than
10 clicks, it's not a SpinBox.

### 1.4 Slider — Visual Ranges

Slider is for values where the POSITION in a range matters more
than the exact number. The user drags to "about here."

**Good Slider uses:**
- Opacity (0.0-1.0) — visual, approximate
- Volume (0-100) — feel-based, not exact
- Sensitivity/threshold (0.0-1.0) — tuning parameter
- Sidebar width (100-400px) — visual adjustment

**BAD Slider uses:**
- Port numbers — exact value matters
- Timeout seconds — user knows exactly what they want
- Any value where the user thinks in exact numbers

### 1.5 ComboBox — Enumerated Choices

ComboBox (dropdown) is for selecting one option from a known list.

**Good ComboBox uses:**
- Environment (production/staging/dev) — fixed enum
- Encryption algorithm (AES-256/ChaCha20) — fixed list
- Locale (en_US, fr_FR, ...) — known set
- Load balancing strategy — policy enum

**BAD ComboBox uses:**
- Free-form text with suggestions — use TextField
- Only 2 options — use Checkbox or Switch instead
- Very long lists (100+ items) — need search, not dropdown

### 1.6 Checkbox vs Switch — The Critical Distinction

This is the most commonly violated rule.

**Checkbox = preference saved later.** The user checks boxes, then
clicks Apply/Save. The checkbox state is not live — it's a pending
change. Use for:
- Feature flags (enabled/disabled)
- Config booleans (use_tls, verify_certs, mask_pii)
- Permission grants (log_all_requests)
- Settings that take effect on save

**Switch = immediate live toggle.** Flipping the switch changes
system state RIGHT NOW, no Apply button needed. Use for:
- WiFi on/off
- Dark mode (visual change is instant)
- Real-time features (live_update, auto_refresh)
- Master kill switches

**The Test**: does this value take effect immediately when toggled,
or does the user click Apply first? If Apply → Checkbox. If
immediate → Switch.

**In a settings panel with an Apply button**: almost everything is
a Checkbox. The Apply button is the commit action. Individual
Switches in an Apply-gated form are semantically wrong.

### 1.7 Gauge and LinearGauge — Read-Only Display

Gauges show current measured values. They are NOT inputs.

- Gauge: circular display for a single prominent metric (CPU load)
- LinearGauge: horizontal bar for comparative metrics side-by-side

**Never use Gauge for a configurable threshold.** A threshold the
user adjusts is a Slider or SpinBox. A measured value the user
observes is a Gauge.

### 1.8 Sparkline — Trend at a Glance

Sparkline shows a trend line from a data series. Read-only.
Use when the user needs to see the shape of data over time.

### 1.9 ProgressBar — Completion

Shows progress toward completion. Value 0.0-1.0. Read-only.
Use for tasks with known endpoints (download, migration, build).

### 1.10 BusyIndicator — Indeterminate Work

Animated indicator for work without a known endpoint.
Use for "loading" states, not for values.

---

## 2. Layout Paradigms

Before placing a single widget, decide the paradigm. The paradigm
determines everything: row structure, label placement, spacing,
grouping, and density. Using the wrong paradigm is worse than
using the wrong widget.

### 2.1 Settings Layout

**When:** preferences, configuration, system settings, feature flags.

**Pattern:** vertical list of full-width rows. Each row: label on
the left edge, control on the right edge, same horizontal line.
One setting per row. Generous breathing room.

This is what macOS System Preferences, Windows 11 Settings, VS Code
settings, and every professional settings screen uses.

**Characteristics:**
- Single column of full-width rows
- Label left-aligned, control right-aligned (same row)
- Optional description text (muted) below the label
- Sections separated by plain text headers, not heavy borders
- Switches for live toggles, no Apply button needed
- Spacious vertical rhythm (12-16px between rows)

**Example row structure:**
```
┌─────────────────────────────────────────────────────┐
│ Screen Sharing                              [═══]   │
│ Off                                                 │
├─────────────────────────────────────────────────────┤
│ File Sharing                                [═══]   │
│ ● On                                               │
└─────────────────────────────────────────────────────┘
```

### 2.2 Form Layout

**When:** data entry, registration, configuration editing with
an Apply/Save button, dialogs.

**Pattern:** labeled fields arranged to use horizontal space
efficiently. Multiple fields per row when they're related and
short. Label above field (stacked). Apply/Save button at bottom.

**Characteristics:**
- 2-3 fields per row for short values (name, city, zip)
- Full-width row for long values (email, URL, description)
- Label above field (stacked), not inline
- GroupBox or section header for grouping
- Checkboxes for boolean flags (Apply-gated)
- Action bar at bottom: right-aligned buttons

**Example:**
```
┌ Personal Information ─────────────────────┐
│ First name          Last name             │
│ [________________]  [________________]    │
│                                           │
│ Email                                     │
│ [______________________________________]  │
│                                           │
│ ☐ Subscribe to newsletter                 │
└───────────────────────────────────────────┘
           [Cancel] [Save]
```

### 2.3 Dashboard Layout

**When:** monitoring, analytics, overview screens, status displays.

**Pattern:** zones of read-only display widgets. KPI cards at top,
charts in the middle, tables at bottom. Multiple columns for
side-by-side metrics.

**Characteristics:**
- Content zones, not rows of fields
- Gauge, LinearGauge, Sparkline, ProgressBar for metrics
- Tables for detailed data
- Minimal input widgets (filter dropdowns, date pickers)
- Dense information, compact spacing

### 2.4 Property Editor Layout

**When:** inspector panels, object properties, debug views.

**Pattern:** compact two-column grid. Narrow label on left,
narrow control on right. Very dense, minimal spacing. Unity
Inspector, VS Code properties, Photoshop panels.

**Characteristics:**
- Fixed-width label column, remaining width for control
- Every row is label + control, no stacking
- Minimal vertical spacing (2-4px)
- Scroll for overflow
- Collapsible sections

### 2.5 Choosing the Paradigm

```
Is it preferences/settings with toggles?
  → Settings Layout (§2.1)

Is it data entry with Save/Apply?
  → Form Layout (§2.2)

Is it monitoring/status/analytics?
  → Dashboard Layout (§2.3)

Is it a side panel showing object properties?
  → Property Editor Layout (§2.4)
```

---

## 3. Spatial Rules

### 3.1 Content-Aware Sizing

Widgets have constraints — controls with known content (ComboBox,
SpinBox, Checkbox) should size to their content. Flexible controls
(TextField, TextArea) take remaining space.

- **Constrained (grow=0):** ComboBox, SpinBox, Checkbox, Button —
  size to content, don't stretch
- **Flexible (grow=1):** TextField, TextArea, Slider —
  take remaining space after constrained siblings are allocated

### 3.2 Horizontal Grouping (Form Layout)

In form layout, related short fields go side-by-side:

- First name / Last name → row
- City / State / Zip → row
- Port / Protocol → row

A field gets a full row when it needs the width: email, URL,
file path, description, search box.

Maximum 3 labeled field pairs per row. For compact controls
(checkboxes), up to 4 per row.

### 3.3 Vertical Rhythm

Consistent spacing creates visual hierarchy through whitespace:

- Between items within a section: 8px
- Between sections: 16-24px
- Between groups: 12px
- Row padding inside settings rows: 8-12px vertical

### 3.4 Right-Alignment for Controls

In settings layout, controls (switches, dropdowns, values) are
RIGHT-ALIGNED. This creates a clean vertical edge on the right
that the eye follows. Labels are left-aligned.

```
Label text                              [Control]
Another label                           [Control]
A longer label text here                [Control]
```

### 3.5 Section Separation

Three approaches, from lightest to heaviest:

1. **Section header** — bold text, optional separator line below.
   Lightest. Used by macOS, many modern desktop apps.

2. **Subtle container** — soft background with rounded corners.
   Windows 11 style. Groups related settings visually.

3. **GroupBox** — bordered fieldset with legend. Heaviest.
   Traditional desktop (Qt, WPF, WinForms). Clear boundaries
   but visually dense. Appropriate for forms with many sections.

Choose based on density: settings screens → headers or containers.
Dense forms → GroupBox. Don't mix approaches in one screen.

### 3.6 Inline Descriptions

Settings and form fields benefit from a second line of muted text
explaining what the field does. This answers "what does this do?"
without requiring a tooltip hover.

```
File Sharing                                    [═══]
Share files and folders with other devices
```

The description uses `typography.muted` at ~11px. It sits below
the label in the left column, before the FlexSpacer. The control
stays right-aligned, vertically centered with the label (not the
description).

Use descriptions when:
- The label alone is ambiguous ("Auto-remediation" — of what?)
- The setting has non-obvious consequences
- First-time users need guidance

Skip descriptions when:
- The label is self-explanatory ("Dark mode", "Port")
- Space is tight (property editor layout)
- The setting is common knowledge for the target audience

### 3.7 Contextual Warnings and Info

Colored text below a field providing urgency-appropriate context.
Uses theme semantic colors:

- **Info** (`semantic.info` / blue): neutral context.
  "Changes take effect after restart."
- **Warning** (`semantic.warning` / amber): caution, not blocking.
  "This disables encryption for all connections."
- **Error** (`semantic.error` / red): problem, needs attention.
  "Port 8080 is already in use."
- **Success** (`semantic.success` / green): confirmation.
  "Connection verified."

Warnings appear below the field, at ~11px, same position as
descriptions. They are contextual — shown when relevant, not
always visible.

### 3.8 Emphasis — Required vs Optional

Fields have importance. Communicate it visually:

**Required fields:** red asterisk after the label. The standard
across all desktop and web UI. `Label("Port *")` with the
asterisk in `semantic.error` color. Convention: if most fields
are required, mark only the optional ones instead.

**Optional fields:** "(optional)" suffix in muted text after
the label. `Label("Description (optional)")` with the suffix
in `typography.muted`.

**Convention choice:** pick one approach per screen:
- Most required → mark optional ones "(optional)"
- Most optional → mark required ones with "*"
- Never mark both on the same screen

### 3.9 Value-Level Emphasis

Draw attention to specific values based on state:

- **Normal value:** `typography.primary` (default)
- **At capacity:** `semantic.warning` (amber) — "250,000 / 250,000"
- **Critical:** `semantic.error` (red) — "0 connections"
- **Healthy:** `semantic.success` (green) — "All systems operational"
- **Muted/disabled:** `typography.muted` (gray) — inactive values

Use sparingly. If every value is colored, none stand out.
Color should be exceptional, not decorative.

---

## 4. Common Sense Heuristics

### 4.1 Would a Human Click +/- For This?

Before placing a SpinBox, imagine clicking +/- to reach the value.
Port 443? 443 clicks. Ridiculous. TextField.
Font size 14? 6 clicks from 8. Reasonable. SpinBox.

### 4.2 Is This Value Typed or Chosen?

- **Typed**: TextField (IPs, URLs, UUIDs, large numbers, free text)
- **Chosen from list**: ComboBox (enums, locales, algorithms)
- **Adjusted visually**: Slider (opacity, sensitivity, volume)
- **Toggled**: Checkbox or Switch (booleans)

### 4.3 Does This Need Precision or Feel?

- **Precision** (port 8080, key rotation 90 days): TextField
- **Feel** (opacity 0.7ish, sensitivity around 0.85): Slider

### 4.4 How Many Options?

- 2 options → Checkbox or Switch (never ComboBox for 2 items)
- 3-15 options → ComboBox
- 15+ options → ComboBox with search (future) or TextField

### 4.5 Is It Read-Only?

Display values the user observes but doesn't edit:
Gauge, LinearGauge, Sparkline, ProgressBar, BusyIndicator, Label.

Never use an input widget (Slider, SpinBox) for a read-only value.

---

## 5. Composition Patterns

### 5.1 Settings Row (Label-Left, Control-Right)

```json
{
  "widget_type": "Flex",
  "config": {"direction": "row", "spacing": 8},
  "children": [
    {"widget_type": "Label", "config": {"text": "Screen Sharing"}},
    {"widget_type": "FlexSpacer"},
    {"widget_type": "Switch", "config": {"label": ""}}
  ]
}
```

The FlexSpacer pushes the control to the right edge.

### 5.2 Settings Row with Description

```json
{
  "widget_type": "Flex",
  "config": {"direction": "row", "spacing": 8},
  "children": [
    {
      "widget_type": "Flex",
      "config": {"direction": "column"},
      "children": [
        {"widget_type": "Label", "config": {"text": "File Sharing"}},
        {"widget_type": "Label", "config": {"text": "Share files with other devices", "size": 11, "color": "muted"}}
      ]
    },
    {"widget_type": "FlexSpacer"},
    {"widget_type": "Switch", "config": {"label": ""}}
  ]
}
```

### 5.3 Settings Row with Warning

```json
{
  "widget_type": "Flex",
  "config": {"direction": "row", "spacing": 8},
  "children": [
    {
      "widget_type": "Flex",
      "config": {"direction": "column"},
      "children": [
        {"widget_type": "Label", "config": {"text": "Encryption"}},
        {"widget_type": "Label", "config": {"text": "⚠ Changing encryption requires restart", "size": 11, "color": "warning"}}
      ]
    },
    {"widget_type": "FlexSpacer"},
    {"widget_type": "ComboBox", "config": {"options": ["AES-256", "ChaCha20"], "default": "AES-256"}}
  ]
}
```

### 5.4 Required Field (Form Layout)

```json
{
  "widget_type": "Flex",
  "config": {"direction": "column"},
  "children": [
    {
      "widget_type": "Flex",
      "config": {"direction": "row", "spacing": 4},
      "children": [
        {"widget_type": "Label", "config": {"text": "Port"}},
        {"widget_type": "Label", "config": {"text": "*", "color": "error"}}
      ]
    },
    {"widget_type": "TextField", "config": {"placeholder": "8080"}}
  ]
}
```

### 5.5 Labeled Field (Stacked — Form Layout)

```json
{
  "widget_type": "Flex",
  "config": {"direction": "column"},
  "children": [
    {"widget_type": "Label", "config": {"text": "Server address"}},
    {"widget_type": "TextField", "config": {"placeholder": "192.168.1.1"}}
  ]
}
```

### 5.4 Side-by-Side Fields (Form Layout, Max 3)

```json
{
  "widget_type": "Flex",
  "config": {"direction": "row", "spacing": 12},
  "children": [
    {"widget_type": "Flex", "config": {"direction": "column", "grow": 1}, "children": [
      {"widget_type": "Label", "config": {"text": "Organization"}},
      {"widget_type": "TextField", "config": {"placeholder": "Acme Corp"}}
    ]},
    {"widget_type": "Flex", "config": {"direction": "column", "grow": 0}, "children": [
      {"widget_type": "Label", "config": {"text": "Environment"}},
      {"widget_type": "ComboBox", "config": {"options": ["production", "staging", "dev"]}}
    ]}
  ]
}
```

Note grow=1 on the TextField column (fills remaining space),
grow=0 on the ComboBox column (content width only).

### 5.5 Toggle Group (Checkboxes in Row)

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

### 5.6 Section Header (Lightweight)

```json
{"widget_type": "SectionHeader", "config": {"text": "Networking"}}
```

Or for settings layout with separator:
```json
[
  {"widget_type": "Divider"},
  {"widget_type": "SectionHeader", "config": {"text": "Networking"}}
]
```

### 5.7 GroupBox Section (Form Layout)

```json
{
  "widget_type": "GroupBox",
  "config": {"title": "Network"},
  "children": [ ... ]
}
```

### 5.8 Action Bar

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

## 6. Anti-Patterns (Proven Failures)

### 6.1 SpinBox for Large Numbers
Port 443 as SpinBox. Max connections 250000 as SpinBox. Build
timestamp as SpinBox. All wrong. Use TextField.

### 6.2 Switch in Apply-Gated Forms
A settings form with an Apply button should use Checkboxes for
boolean flags, not Switches. Switch implies immediate effect.

### 6.3 Four Column Crunch
Four labeled field pairs in one row. Labels overlap, widgets are
too narrow to be useful. Three max.

### 6.4 Gauge Without Size Constraint
Gauge expands to fill available space. Without a containing
layout that limits its height, it takes the entire screen.
Always place Gauge in a size-constrained container.

### 6.5 Vertical Dump
Every widget on its own row. Checkboxes stacked vertically when
they could share a row. Wastes space, forces scrolling.

### 6.6 "It's a Number Therefore SpinBox"
The data type (integer, float) does not determine the widget.
The INTERACTION determines the widget. Most numbers are typed.

### 6.7 Form Layout for Settings
Using multi-column label-above-field layout for a preferences
screen. Settings screens use label-left/control-right in full-
width rows. Forms and settings are different paradigms.

### 6.8 Equal Flex Division for Mixed Content
Giving a ComboBox and a TextField equal width in a row. The
ComboBox only needs content width; the TextField should get
the rest. Use grow=0 for constrained, grow=1 for flexible.

---

## 7. Decision Flowchart — Widget Selection

```
Is it read-only?
  YES → Gauge / LinearGauge / Sparkline / ProgressBar / Label
  NO ↓

Is it boolean?
  YES → Does it take effect immediately?
    YES → Switch
    NO → Checkbox
  NO ↓

Is it one of a fixed list?
  YES → How many options?
    2 → Checkbox or Switch (not ComboBox)
    3-15 → ComboBox
    15+ → TextField (or ComboBox with search)
  NO ↓

Is it a number?
  YES → Is the range ≤50 values AND is +/- natural?
    YES → SpinBox
    NO → Is approximate position more important than exact value?
      YES → Slider
      NO → TextField
  NO ↓

TextField.
```

---

## 8. Spatial Awareness Protocol

Before composing any UI, follow this sequence:

### 8.1 Query the Canvas

1. Call `halcyon_get_window_size` — know the available space
2. Set window size if needed: `halcyon_set_window_size`
3. Decide: is this a full application or a dialog?

### 8.2 Choose the Paradigm

Based on the content purpose (§2.5), pick: settings, form,
dashboard, or property editor.

### 8.3 Plan Sections

List the logical groups. Decide section separation (headers,
containers, GroupBox) based on the paradigm.

### 8.4 Assign Widget Types

For each value, run the decision flowchart (§7). Assign widget
types based on interaction, not data type.

### 8.5 Assign Proportions

For each row with multiple widgets:
- Constrained widgets (ComboBox, SpinBox, Checkbox): grow=0
- Flexible widgets (TextField, TextArea): grow=1
- The Flex distributes remaining space to flexible widgets

### 8.6 Compose

Build the tree in one or few `halcyon_compose` calls.

### 8.7 Evaluate (Future)

After composing, evaluate space utilization. If too sparse,
increase density. If too cramped, reduce columns or add space.

---

## 9. Future Directions

- ComboBox intrinsic width from widest option (layout improvement)
- Space utilization coefficient (filled vs empty)
- Layout templates (settings screen, login form, dashboard)
- Responsive rules (column collapse below breakpoints)
- Density modes (compact / comfortable / spacious)
- Color config for Label via named tokens ("muted", "warning", "error", "success")
- Required field indicator as first-class composition pattern
