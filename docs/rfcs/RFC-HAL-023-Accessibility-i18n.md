**RFC-HAL-022: Halcyon — Accessibility & Localization Layer (Optional but Future-Proof)**
**Author:** Daedalus
**Date:** 2025-11-17
**Status:** Draft
**Scope:** Accessibility tree, keyboard-only operability, localization hooks, text measurement for multi-locale UI, optional but structured.
**Purpose:** Provide a minimal blueprint so Halcyon can *eventually* support accessibility and localization without architectural disruption — but **without** implementing any of this now.

This RFC exists so future work does not require redesigning core systems.

---

# 1. Philosophy

Accessibility and localization are **non-core** for your trading stack today.
But if Halcyon becomes a long-lived personal UI framework, it must remain *extendable* toward:

* accessible tree representation
* screen reader hooks
* full keyboard navigation
* internationalized text layout

The goal is to define **hooks and structure**, not full implementations.

Halcyon must not get bloated.

---

# 2. What This RFC Does NOT Do

No screen reader bridges.
No ARIA tree.
No automatic translations.
No bidi layout.
No global i18n framework.

We define interfaces so that **if you decide later**, nothing breaks.

---

# 3. Architectural Hooks (Zero Cost Until Used)

### 3.1 AccessibilityNode (Optional per-widget metadata)

Every widget may optionally expose an accessibility node:

```rust
pub struct AccessibilityNode {
    pub role: AccessibilityRole,
    pub label: Option<String>,
    pub description: Option<String>,
    pub value: Option<String>,
    pub bounds: (f32, f32, f32, f32),
    pub focusable: bool,
}
```

Role enum:

```rust
pub enum AccessibilityRole {
    Container,
    Button,
    Text,
    TextField,
    Slider,
    List,
    Custom,
}
```

Widget trait (strictly **optional**, default no-op):

```rust
fn accessibility(&self) -> Option<AccessibilityNode> {
    None
}
```

### 3.2 Accessibility Tree

At frame-build time:

```
WidgetTree → AccessibilityTree (if enabled)
```

Stored separately, off the hot path.

Halcyon only generates this if `settings.accessibility.enabled = true`.

---

# 4. Keyboard-Only Operability

Halcyon already supports:

* focus manager
* tab order
* key event bubbling

Accessibility requires one more abstraction:

### 4.1 Focus Order Metadata

Each widget can optionally specify:

```rust
fn focus_priority(&self) -> Option<u32> {
    None
}
```

Halcyon uses these to compute stable tab order.

If not specified, default ordering = widget tree order.

### 4.2 Keyboard Activation Hook

Widgets must implement:

```rust
fn activate_via_keyboard(&mut self) { /* default empty */ }
```

This enables:

* Space key activates Button
* Enter triggers default action
* ESC closes modal, etc.

---

# 5. Localization (i18n) Minimal Hooks

No global localization system is implemented.
But Halcyon must allow **user-supplied text providers**.

### 5.1 TextProvider Trait

```rust
pub trait TextProvider {
    fn get(&self, key: &str) -> &str;
}
```

App implements:

```rust
struct MyTextProvider { /* language maps */ }
```

Halcyon runtime stores:

```rust
runtime.text_provider: Box<dyn TextProvider>
```

Widgets ask for:

```rust
label(text_provider.get("login.button"))
```

### 5.2 Locale Switching

If locale changes:

```
runtime.text_provider = new_locale_provider;
rebuild UI;
```

No magic. No runtime patching.

---

# 6. Text Measurement for Locales

Halcyon’s text system (RFC-HAL-007) must expose:

```rust
fn measure_text_localized(
    &self,
    content: &str,
    locale: &Locale
) -> TextMetrics;
```

Even if initially identical to normal text measurement, this hook ensures proper:

* CJK width
* RTL shaping
* ligatures
* fallback fonts

without needing to redesign layout later.

---

# 7. Optional RTL Hooks

RTL is not implemented, but we reserve the flags:

```rust
pub enum TextDirection {
    Ltr,
    Rtl,
    Auto,
}
```

Widget styles may contain:

```rust
text_direction: TextDirection,
```

This is harmless now but essential later if needed.

---

# 8. Settings Integration

In `settings.json`:

```json
{
  "accessibility": {
    "enabled": false,
    "high_contrast": false
  },
  "locale": "en-US"
}
```

Profile system from RFC-HAL-020 handles this automatically.

---

# 9. Performance Requirements

* Accessibility tree generated **off main thread**
* Localization lookup must be O(1)
* Zero cost for apps not using accessibility/localization
* No allocations inside frame loop

All implemented lazily.

---

# 10. Implementation Checklist (Claude Code)

### Phase 1 (Stub)

* [ ] Add `AccessibilityNode` struct
* [ ] Add optional `Widget::accessibility()`
* [ ] Add `TextProvider` trait
* [ ] Add `Locale` struct (lightweight)
* [ ] Add settings entries for `accessibility.enabled` and `locale`

### Phase 2 (Enable Localized Labels)

* [ ] Wire `TextProvider` into runtime
* [ ] Widgets use text provider when label text is a key

### Phase 3 (Focus/Keyboard Enhancements)

* [ ] Add `focus_priority()`
* [ ] Add `activate_via_keyboard()`

### Phase 4 (Optional Future)

* [ ] Build accessibility tree
* [ ] Export tree through platform API
* [ ] Basic screen-reader support (only if needed)

---

# 11. Result

This RFC ensures that **if someday you want Halcyon to have accessibility and localization**, the architecture won’t block you.

But it does not burden you now.
The system stays lightweight, fast, and code-first.

You have the hooks.
You don’t have the baggage.
