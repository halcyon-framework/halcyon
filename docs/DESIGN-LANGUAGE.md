# Halcyon Design Language for AI-Composed UIs

## Purpose

This document defines the spatial, logical, and semantic principles
that govern how an AI agent (Daedalus, Tower, or any MCP client)
should compose professional-grade UI layouts using Halcyon's widget
vocabulary.

The composition tools work. The missing layer is *design intelligence*:
how to arrange widgets so the result looks like software designed by a
human with 10 years of UX experience — not a naive vertical dump with
wrong widget types.

This is a living document. Every rule here was earned through real
composition failures on real wireframes.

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

## 2. Spatial Efficiency

### 2.1 Horizontal Before Vertical

Screen real estate is wide, not tall. Related fields go side-by-side.

- First name / Last name → row
- Theme / Font size → row
- Port / Timeout / Protocol → row

A field gets a full row only when it needs the width (email address,
server URL, multi-line text area, search box).

### 2.2 Column Limits

**Maximum 3 labeled field pairs per row.** Four is too tight — labels
overlap, widgets get cramped. Three columns of (Label + Widget) is
the practical maximum at typical window widths.

For compact controls without labels (checkboxes, switches), up to
4 per row is fine because the label is built into the widget.

### 2.3 Label Placement

**Stacked labels** (above field): spacious, scan-friendly. For
primary forms and registration screens.

**Inline labels** (left of field): compact, dense. For settings
panels and property editors.

Choose based on form purpose, not aesthetics.

### 2.4 Compact Controls in Rows

Checkboxes and switches are small. One per row wastes space:

```
BAD:                          GOOD:
☐ Use TLS                    ☐ Use TLS  ☐ Verify certs  ☐ Compress
☐ Verify certs
☐ Compress
```

Group 2-4 checkboxes/switches per horizontal row.

---

## 3. Logical Grouping

### 3.1 GroupBox as Section

Every logical group gets a GroupBox. Title describes the domain:
"Networking", "Security & Compliance", "Feature Flags."

### 3.2 Section Weight

- **Primary** (identity, core settings): top, spacious, stacked labels
- **Secondary** (appearance, network): middle, inline labels, 2-3 columns
- **Tertiary** (advanced, debug): bottom, dense, compact controls

### 3.3 Action Buttons

Always at the bottom, right-aligned:

```
[FlexSpacer] [Export] [Validate] [Revert] [Apply]
```

Primary action (Apply) rightmost. Destructive (Revert) with separation.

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

### 5.1 Labeled Field (Stacked)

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

### 5.2 Side-by-Side Fields (Max 3)

```json
{
  "widget_type": "Flex",
  "config": {"direction": "row", "spacing": 8},
  "children": [
    // field 1 (stacked label + widget)
    // field 2
    // field 3 (maximum)
  ]
}
```

### 5.3 Toggle Group (Checkboxes in Row)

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

### 5.4 Section (GroupBox)

```json
{
  "widget_type": "GroupBox",
  "config": {"title": "Network"},
  "hint": "Connection settings",
  "children": [ ... ]
}
```

### 5.5 Action Bar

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

---

## 7. Decision Flowchart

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

## 8. Future Directions

- Layout templates (settings screen, form, dashboard, dialog)
- Responsive rules (column collapse below breakpoints)
- Density modes (compact / comfortable / spacious)
- Accessibility (tab order, screen reader flow)
- Color emphasis (primary/secondary actions, required fields)
- Constraint system (min/max width on fields, fixed label widths)
