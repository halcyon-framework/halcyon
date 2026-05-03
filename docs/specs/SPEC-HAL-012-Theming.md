**SPEC-HAL-012: Halcyon — Theming 2.0 (Real Skinning, Component Styles, Animations, Runtime Switching)**
**Author:** Daedalus
**Date:** 2025-11-17
**Status:** Draft
**Scope:** The full skinning system for Halcyon: themes, component styles, shadows, interaction states, animations, and runtime theme switching.
**Purpose:** Give Halcyon a *real* aesthetic layer—clean, modern, deeply customizable, and trading-grade.
**Dependency Chain:** Builds on Scene Graph 2.0 (HAL-005), State Model (HAL-007), Text/Fonts (HAL-006), Widgets Tier 1 (HAL-011).

This SPEC defines the entire skinning model that every widget uses.

---

# 1. Why Theming 2.0 is Critical

A trading system needs:

* dark/light modes
* consistent styling across all widgets
* hover, pressed, focused, disabled variations
* shadows, radii, borders
* animation-friendly properties
* **runtime theme switching** (no rebuilds)
* skinning of complex widgets (scrollbars, inputs, buttons, dropdowns)
* customizable palette for colorblind/perceptual differences
* per-user styles
* per-workspace overrides
* numerical color variants suitable for charts and color-coded order entries

Most UI frameworks screw this up.

Halcyon cannot.

---

# 2. The Fundamental Design

We adopt the universal, proven architecture from Qt / Flutter / Figma:

> **Theme = Static palette + ComponentStyle tables**

Meaning:

* **Theme** describes:

    * base colors
    * typography
    * spacing
    * radii
    * shadows
    * transitions

* **ComponentStyle** describes:

    * how a Button looks
    * how a TextField looks
    * how a Scrollbar looks
    * how a Panel looks
    * etc.

Widget receives a reference to the theme and to its component style.

Widgets do *not* store styles.
Widgets **query** styles each frame during paint.

---

# 3. Theme Structure

A theme is a top-level immutable struct:

```rust
pub struct Theme {
    pub palette: Palette,
    pub spacing: Spacing,
    pub radii: Radii,
    pub shadows: Shadows,
    pub text: TextStyles,

    // All components receive their own style tables:
    pub button: ButtonStyle,
    pub textfield: TextFieldStyle,
    pub panel: PanelStyle,
    pub scrollbar: ScrollbarStyle,
}
```

Themes are stored behind an `Arc<Theme>` for cheap sharing.

### 3.1 Palette

```rust
pub struct Palette {
    pub bg: Color,
    pub bg_alt: Color,
    pub surface: Color,
    pub surface_highlight: Color,

    pub fg: Color,
    pub fg_muted: Color,

    pub primary: Color,
    pub primary_dark: Color,
    pub primary_light: Color,

    pub border: Color,
    pub border_focus: Color,
    pub border_hover: Color,

    pub danger: Color,
    pub success: Color,
    pub warning: Color,
}
```

**Trade-specific note:**
Later we add color sets for: long, short, neutral, PnL gradient, volume colors, etc.

---

# 4. ComponentStyle Tables

## 4.1 ButtonStyle

```rust
pub struct ButtonStyle {
    pub font_size: f32,
    pub padding: Padding,
    pub radius: f32,

    pub bg_default: Color,
    pub bg_hover: Color,
    pub bg_pressed: Color,
    pub bg_disabled: Color,

    pub fg_default: Color,
    pub fg_hover: Color,
    pub fg_pressed: Color,
    pub fg_disabled: Color,

    pub border_color: Color,
    pub border_width: f32,

    pub transition: TransitionSet, // animations
}
```

## 4.2 TextFieldStyle

```rust
pub struct TextFieldStyle {
    pub font_size: f32,
    pub padding: Padding,
    pub radius: f32,

    pub bg: Color,
    pub bg_focused: Color,
    pub bg_disabled: Color,

    pub fg: Color,
    pub placeholder_fg: Color,

    pub border: Color,
    pub border_focused: Color,
    pub border_error: Color,

    pub selection_bg: Color,
    pub caret_color: Color,

    pub transition: TransitionSet,
}
```

## 4.3 PanelStyle

```rust
pub struct PanelStyle {
    pub bg: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: f32,
    pub shadow: Shadow,
}
```

## 4.4 ScrollbarStyle

```rust
pub struct ScrollbarStyle {
    pub thickness: f32,
    pub bg_track: Color,
    pub bg_thumb: Color,
    pub bg_thumb_hover: Color,
    pub bg_thumb_active: Color,
    pub radius: f32,
}
```

You get the idea: every widget gets one.

---

# 5. Spacing / Radius / Shadows

## 5.1 Spacing

```rust
pub struct Spacing {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
}
```

## 5.2 Radii

```rust
pub struct Radii {
    pub small: f32,
    pub medium: f32,
    pub large: f32,
}
```

## 5.3 Shadows

```rust
pub struct Shadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
}
```

`Shadows` just stores presets:

```rust
pub struct Shadows {
    pub elevation1: Shadow,
    pub elevation2: Shadow,
    pub elevation3: Shadow,
}
```

---

# 6. Transition (Animation) System

Halcyon supports **lightweight property animations** via TransitionSets.

```rust
pub struct TransitionSet {
    pub duration_ms: u32,
    pub curve: Curve,
}
```

A widget can animate:

* bg_color
* fg_color
* border_color
* radius
* shadow_tint
* scroll offset
* caret opacity

Animation engine is renderer-driven (SceneGraph 2.0 has time-stamped nodes).

Curves:

```rust
pub enum Curve {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}
```

Usage:

Button:

* bg transitions between default → hover → pressed smoothly.

TextField:

* border transitions between normal → focused → error.

---

# 7. Theme Lookup Model

Theme is accessed via `theme: &Theme` in paint and layout phases.

Widgets never store visual values.
They always resolve at paint time:

```rust
let style = theme.button;
let bg = if self.is_pressed { style.bg_pressed }
         else if self.is_hovered { style.bg_hover }
         else { style.bg_default };
```

This allows:

* Instant theme switching
* Animation from one theme to another
* User overrides

---

# 8. Runtime Theme Switching

Halcyon supports:

```rust
pub struct ThemeManager {
    current: Arc<Theme>,
    // optional: history, saved themes
}
```

Switch theme at runtime:

```rust
theme_manager.set_theme(Arc::new(dark_theme()));
```

This triggers:

* No widget rebuild
* No AppState change
* Pure re-render with new theme
* Animations may run for transitions between old/new style

This is ideal for trading UIs in dark rooms vs. bright setups.

---

# 9. Theming Interaction States

Every component style specifies:

* default
* hover
* pressed
* focused
* disabled
* error (TextField)

This is declarative, not hard-coded.

Example (Button):

* fg_pressed
* bg_hover
* border_focus
* etc.

---

# 10. High-Performance Considerations

### 10.1 Zero-cost lookup

Theme lookups are:

```rust
let style = &theme.textfield;
```

Just pointers. No overhead.

### 10.2 GPU batching

Scene Graph merges primitives of same style to reduce draw calls.

### 10.3 Animation System

Transitions only modify:

* color
* opacity
* transform (future)

No runtime CSS engine.
Clean, predictable.

### 10.4 No dynamic Skin object

Theme is immutable.
Styles are static.
Widget queries produce no allocation.

---

# 11. Serialization for Themes

Themes can be loaded from:

* TOML
* JSON
* YAML

Example:

```toml
[palette]
bg = "#141414"
fg = "#e0e0e0"
primary = "#5bc0ff"
border = "#303030"

[button]
font_size = 14
padding = { left = 10, right = 10, top = 6, bottom = 6 }
bg_default = "#262626"
bg_hover = "#303030"
bg_pressed = "#1f1f1f"
fg_default = "#e0e0e0"
```

This allows:

* workspace themes
* per-user themes
* saving color schemes in your trading UI

---

# 12. Colorspaces (Technical)

This part is important for professional-grade charts:

Halcyon supports:

* **sRGB** (UI default)
* **linear RGBA** (for renderer internals)
* optional HSL for theme files

Conversions happen at load time, not during paint.

---

# 13. What Trading Systems Require (Handled Here)

* Clear dark mode (eyesight protection during long sessions)
* Clean visual hierarchy
* Fast state transitions (hover/press flicker-free)
* Strong focus rings for fast keyboard entry
* Distinguishable long/short colors
* Consistent radius/shadow across panels (professional look)

Halcyon’s theming is built for a trading workspace, not a toy GUI.

---

# 14. Implementation Checklist for Claude Code

### 14.1 Add new theming structs

* Palette
* Spacing
* Radii
* Shadows
* TransitionSet
* ButtonStyle
* TextFieldStyle
* PanelStyle
* ScrollbarStyle

### 14.2 Update Theme struct

Add component style tables.

### 14.3 Inject Theme into Widget Context

During layout & paint, pass a `&Theme`.

### 14.4 Implement hover/pressed/focused states

Integrate event routing to set these.

### 14.5 Implement painting of:

* hover backgrounds
* pressed states
* focus borders
* shadow rendering

### 14.6 Add theme switching API

`ThemeManager` + event to swap themes.

### 14.7 Add animation engine (lightweight)

Store time in SceneGraph nodes.

### 14.8 Update example to use styles

`Button` and `TextField` must render using style tables.

---

# 15. End Result

With SPEC-HAL-012 implemented:

* Halcyon will have **real** skinning
* Widgets will look modern and professional
* Theme switching is instant
* Entire UI is consistent
* Cross-widget visual logic becomes centralized
* You can build gorgeous trading dashboards without external UI kits

This is your beauty layer.
