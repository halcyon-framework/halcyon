# RFC-HAL-276 Amendment B: **Inline Tag Creation with Independent Search**

### *Corrected Hybrid Interaction Model for TagInput*

**Author:** Daedalus
**Status:** Draft Amendment to RFC-HAL-276
**Amendment Type:** B (Extending) per RFC-HAL-002A
**Depends on:**

* RFC-HAL-276 (TagInput — Tag Selection Widget)
* RFC-HAL-276A (Tag Creation Mode — Types and Value Model)
* RFC-HAL-002 (Constitution & Architectural Invariants)

**Supersedes:** RFC-HAL-276A §14 `SuggestOrCreate` behavioral definition,
§18 `INV-276A-TF2` (filter doubles as creation)

---

# 1. Problem

RFC-276A's `SuggestOrCreate` mode reuses the popup search/filter field for
custom tag creation. This conflates two independent intents:

| Intent | Where user expects to type |
|--------|---------------------------|
| Create a new custom tag | Main control (inline, after chips) |
| Search/browse predefined items | Popup filter field |

Hijacking the search field for creation breaks the principle of least surprise.
The user sees a search field and expects search behavior. Creating tags from
the search field makes the Enter key ambiguous (toggle vs create) and prevents
the user from searching and creating independently.

---

# 2. Corrected Design: Three Independent Zones

### §14B.1 Zone Model

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InternalZone {
    /// Popup list navigation. Arrow keys move, Space toggles, `f` → Filter.
    List,
    /// Popup filter. Typing filters items, Down/Up → List, Escape → List.
    Filter,
    /// Inline text input after chips. Typing creates tags. Down → opens popup.
    Inline,
}
```

### §14B.2 Zone Usage by Creation Mode

| Mode | Default zone on capture | Popup available | Inline input |
|------|------------------------|-----------------|-------------|
| SelectOnly | List (popup opens) | Yes | No |
| FreeFormOnly | Inline | No | Yes |
| Hybrid | Inline | Yes (via Down arrow) | Yes |

**Hybrid** replaces `SuggestOrCreate` as the name. The enum variant is
renamed from `SuggestOrCreate` to `Hybrid`.

### §14B.3 Hybrid Mode — Complete Interaction Flow

**On capture enter:**
- `active_zone = Inline`
- Inline input activated (caret after last chip)
- Popup is NOT open
- Dropdown affordance is visible (visual signal that popup exists)

**Inline zone:**

| Input | Action |
|-------|--------|
| Regular keys | Forward to inline TextField (text appears after chips) |
| Enter | Create `TagEntry::Custom` from trimmed inline text, clear input |
| Backspace (empty input) | Remove last chip from committed set |
| Backspace (non-empty) | Delete character in inline input |
| Down arrow | Open popup → switch to List zone |
| Up arrow | Open popup → switch to List zone (highlight last item) |
| Escape (non-empty input) | Clear inline text, stay captured |
| Escape (empty input) | Release capture |
| Tab | Release capture, move focus |

**Popup open (List zone) — identical to SelectOnly:**

| Input | Action |
|-------|--------|
| j / Down | Highlight next item |
| k / Up | Highlight previous item |
| Space | Toggle highlighted item |
| Enter | Toggle highlighted item |
| `f` | Switch to Filter zone |
| Home / End / PgUp / PgDn | Navigate |
| Escape | Close popup → return to Inline zone |

**Popup open (Filter zone) — identical to SelectOnly:**

| Input | Action |
|-------|--------|
| Regular keys | Filter text, items filtered in real-time |
| Down / Up | Switch to List zone + navigate |
| Backspace | Delete filter character (or return to List if empty) |
| Escape | Return to List zone |

**Key invariant:** The popup's behavior is **100% identical** to SelectOnly.
No tag creation occurs inside the popup. The popup is purely for
browsing/toggling predefined items.

### §14B.4 Popup Activation

The popup opens via **Down arrow** from Inline zone. This is the universal
combobox pattern — no conflict with typing.

Alternatively, clicking the dropdown affordance (right edge) also opens
the popup.

When the popup closes (Escape or commit), the widget returns to Inline zone
with the inline text preserved. The search is a "side trip" — it doesn't
disrupt inline typing.

### §14B.5 Working vs Committed Selection

In Hybrid mode, the inline input operates on **committed** state directly
(like FreeFormOnly). The popup operates on **working** state (like SelectOnly).

This means:
- Inline Enter → immediately commits the new custom tag (chip appears)
- Popup Escape → reverts popup changes (predefined item toggles reverted)
- Popup closes via other means → commits popup changes

This asymmetry is intentional. Custom tag creation is an explicit commit action
(Enter). Popup selection is transactional (commit on close, revert on Escape).

### §14B.6 Chip × Removal

× removal works for both `TagEntry::Item` and `TagEntry::Custom` chips.
`ChipRect` stores `TagEntry` (not `u64`). Clicking × removes from committed
state directly.

---

# 3. Renamed Variant

`TagCreationMode::SuggestOrCreate` → `TagCreationMode::Hybrid`

```rust
pub enum TagCreationMode {
    #[default]
    SelectOnly,
    FreeFormOnly,
    /// Inline text for custom tag creation + popup for predefined item selection.
    Hybrid,
}
```

---

# 4. Invariants

### INV-276B-ZONE-ISOLATION

Inline input and popup filter are **completely independent** TextFields.
Text typed in the inline field never appears in the popup filter. Text typed
in the popup filter never appears in the inline field.

### INV-276B-NO-CREATE-IN-POPUP

Custom tag creation NEVER occurs inside the popup. The popup is exclusively
for browsing and toggling predefined items. Enter in the popup toggles the
highlighted item — it never creates a custom tag.

### INV-276B-POPUP-IDENTICAL

Popup behavior in Hybrid mode is byte-for-byte identical to SelectOnly mode.
Same zones (List, Filter), same key bindings, same commit/revert semantics.
The only difference: Escape closes the popup and returns to Inline zone
instead of releasing capture.

### INV-276B-DOWN-OPENS

Down arrow from Inline zone opens the popup. This is the only keyboard path
to the popup. No letter key opens the popup from Inline zone.

### INV-276B-INLINE-DIRECT-COMMIT

Tags created from the inline field are committed immediately (not deferred
to popup close). The inline field operates on `committed_set`, not
`working_set`.

### INV-276B-PRESERVE-INLINE

When the popup closes (by any means), the inline text is preserved. The
popup is a non-destructive side trip.

---

# 5. Escape Cascade

| Zone | Input is empty | Input has text | Action |
|------|---------------|----------------|--------|
| Inline | Yes | — | Release capture |
| Inline | — | Yes | Clear inline text, stay captured |
| List | — | — | Close popup → Inline zone |
| Filter | — | Yes | Clear filter → List zone |
| Filter | Yes | — | → List zone |

Three Escapes worst-case: Filter (clear) → List → Inline (clear) → release.

---

# 6. Layout

Hybrid mode layout is identical to FreeFormOnly: `affordance_width` is set
to the combo_box affordance width (dropdown arrow visible). Inline input
renders after the last chip, taking remaining width.

The popup, when open, renders below the control exactly as in SelectOnly.

---

# 7. Consistency Matrix (RFC-HAL-002A Required)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. All state in TagInput. |
| B — Phase Separation | Preserved. Zone switches during event handling only. |
| C — ID-based Identity | Preserved. TagEntry provides identity for both types. |
| D — Pure Data | Preserved. All types are pure data. |
| E — GPU-First | Preserved. No rendering changes to pipeline. |
| F — Sovereignty | Preserved. No OS dependencies. |

No permanent invariants weakened. No cross-widget references.
No mutation during read phases.
