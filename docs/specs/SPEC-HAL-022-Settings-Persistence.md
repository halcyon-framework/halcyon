**SPEC-HAL-022: Halcyon — Settings, Persistence & Configuration Layer**
**Author:** JC
**Date:** 2025-11-17
**Status:** Draft
**Scope:** Application settings, profiles and candidate storage mechanisms. This
Draft does not own semantic work-session restoration.
**Purpose:** Persist explicitly selected settings without making controls depend
on a settings system.

Preferences such as theme, keybindings and user-authored defaults remain
distinct from where the user last worked. A common application storage adapter
can store both, with separately owned data and keys. The proposed restore
contract, including unavailable destinations and partial recovery, is
[HAL-412](SPEC-HAL-412-Work-Session-Restoration.md). A saved layout or last
workspace value here is not a command, runtime identity or guarantee of exact
reconstruction. The sketches below are not an implemented Halcyon API.

---

# 1. Philosophy

Halcyon must support **long-running**, **stateful**, **real-world apps**.

Persistence must be:

* **Explicit** (nothing auto-magical)
* **Safe** (no corruption)
* **Minimal** (only what apps choose to persist)
* **Stable** (versioned schemas)
* **Serializable** (JSON/TOML)
* **Zero global singletons**

No hidden “global SettingsRegistry,” no magic sync.
We explicitly define *what is saved*, *how*, *when*, and *where*.

---

# 2. High-Level Architecture

```
+-------------------------+
|     AppState (runtime) |
+------------+------------+
             | read/write
             v
+-------------------------+
| SettingsManager        |
| - profiles             |
| - versions             |
| - serialization       |
+------------+------------+
             | disk I/O
             v
+-------------------------+
| config/halcyon/…       |
| - settings.json        |
| - profiles/…           |
| - layouts/…            |
+-------------------------+
```

Everything revolves around **SettingsManager**.

---

# 3. What Should Be Persisted?

For trading-grade apps:

### App-Level Configuration

* theme preference (dark/light/custom)
* user profile name
* chart defaults (candle spacing, smoothing)
* hotkeys
* notifications
* network endpoints
* trading parameters

### UI Layout

* window positions
* panel sizes
* docking state
* split ratios
* collapsed/expanded panes
* last open workspace

### Widget Settings

Each widget can define a struct:

```rust
#[derive(Serialize, Deserialize)]
struct WidgetConfig {
    some_flag: bool,
    column_widths: Vec<f32>,
    sort_order: SortKey,
}
```

Widgets can load/save this via `SettingsManager`.

### Profiles

Multiple independent user environments:

```
profiles/
    default/
    scalping/
    swing/
    dev/
```

Each maintains:

* app settings
* workspace layout
* widget configs

Switching profile = full environment swap.

---

# 4. SettingsManager

Central component owned by Halcyon runtime.

```rust
pub struct SettingsManager {
    base_dir: PathBuf,
    profile: String,

    // current in-memory loaded settings
    app_settings: serde_json::Value,
    layout_settings: serde_json::Value,
    widget_settings: HashMap<WidgetTypeId, serde_json::Value>,
}
```

### Core Methods

```rust
impl SettingsManager {
    pub fn load_profile(&mut self, name: &str) -> Result<()>;

    pub fn save_profile(&self) -> Result<()>;

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T>;

    pub fn set<T: Serialize>(&mut self, key: &str, value: &T);

    pub fn save_widget<T: Serialize>(
        &mut self,
        widget_id: WidgetId,
        value: &T
    );

    pub fn load_widget<T: DeserializeOwned>(
        &self,
        widget_id: WidgetId
    ) -> Option<T>;
}
```

Widgets explicitly load their configs in constructor and save when changed.

---

# 5. File Layout on Disk

Inside user’s OS config directory:

### Linux

`~/.config/halcyon/`

### Windows

`%AppData%\Halcyon\`

### macOS

`~/Library/Application Support/Halcyon/`

### Directory Structure

```
halcyon/
    settings.json         (global)
    profiles/
        default/
            app.json
            layout.json
            widgets/
                ChartWidget.json
                LadderWidget.json
                …
        scalping/
        swing/
        …
```

No binary blobs unless explicitly needed (images, custom themes).

---

# 6. Settings Format

**JSON** as default.
**TOML** optional.

Schema versioning and migration supported.

Top-level:

```json
{
  "version": 1,
  "theme": "dark",
  "last_workspace": "main",
  "keybinds": {
    "enter_order": "Ctrl+E",
    "flatten": "Shift+F"
  }
}
```

Layouts:

```json
{
  "windows": [
    {"id": "main", "x": 230, "y": 140, "w": 1400, "h": 900}
  ],
  "dock": {
    "left": ["MarketWatch", "Positions"],
    "right": ["Chart1", "Chart2"]
  }
}
```

Widgets:

```json
{
  "column_widths": [120, 80, 90],
  "show_bid_ask": true,
  "sort": "PriceDesc"
}
```

---

# 7. Autosave

### When?

* On profile switch
* On clean exit
* After layout changes (debounced)
* After widget config change (direct or debounced)

### Debounce Strategy

```rust
save_after(300ms)
```

Every change schedules a save 300ms later.
If another change happens inside that window, timer resets.

---

# 8. Profile Switching

### Benefits:

* “scalping” profile: aggressive ladder layout
* “analysis” profile: big charts, multiple monitors
* “dev” profile: debug UI

### Model:

A profile change is an explicit application operation. Checkpoint the old
scope according to its owner policy, load the chosen profile's preferences
as data, and apply them through normal retained updates and scoped
composition. A profile change neither implies clearing the widget tree nor
authorizes replacement of the user's current destination.

If the application elects to resume a different profile's working context,
load that profile's separate session record and admit it through
[HAL-412 section 5](SPEC-HAL-412-Work-Session-Restoration.md#5-startup-resolution).
Do not transfer the old profile's pending restore, native handles or
application data to the new profile.

---

# 9. Versioning & Migration

Every settings file has:

```json
"version": 1
```

When loading:

* if version == runtime version → OK
* if version < runtime → run migration chain
* if version > runtime → refuse or downgrade

Migration example:

```rust
fn migrate_v1_to_v2(json: &mut Value) {
    json["new_field"] = json!("default");
}
```

---

# 10. Integration With Halcyon Runtime

An application may use a settings/profile service to load its own preferences
and supply values to the current App, Screen and view owners. Neither the
`SettingsManager` sketch nor its storage or profile API is adopted into App
startup by this Draft. It is not a second navigation owner or a required
application shell.

A candidate storage service can also publish separate owned session checkpoints
for the app's chosen scope. It must not apply them from storage callbacks or
infer that a profile switch, settings import or old workspace key is a request
to restore a prior view. [HAL-412](SPEC-HAL-412-Work-Session-Restoration.md)
describes the proposed startup, admission and fallback boundary.

---

# 11. Widget & Settings Interaction

Widgets and view components can export declared configuration values through
the ordinary owner boundary. They consume values supplied by the current
app/view during lawful construction or update. Persistent keys refer to
semantic application/configuration slots, not the widget's current internal
ID, pointer or tree position.

The application owns the mapping from scoped keys to current consumers and
the persistence operation. A widget does not keep a SettingsManager handle,
read or write storage during a widget callback, or choose a route at load
time. Configuration retains its declared scope independently of transient
live interaction state.

---

# 12. Trading-Specific Requirements

Halcyon must persist:

### Chart:

* timeframe
* zoom level
* viewport
* overlays
* indicators
* color scheme

### Ladder:

* visible levels
* column widths
* colors
* hotkey modes
* bracket orders config

### Panels:

* pinned states
* split ratios
* tab positions

### App:

* last profile
* last workspace
* risk settings
* routing settings

These are candidate preferences and session values, not an exact restart
guarantee. Application or domain settings retain their own owners. Recovery of
an outdated route or layout uses the appropriate current owner and the
proposed [HAL-412](SPEC-HAL-412-Work-Session-Restoration.md) boundary.

---

# 13. Performance Requirements

* ZERO allocations in widget code for persistence
* Disk I/O async or off main thread
* JSON encode/decode <1ms for typical size
* Autosave does not stall frame loop
* Must work with multiple profiles (1–10 MB total data)

---

# 14. Draft Implementation Checklist

This checklist tracks candidate settings work. It adopts no API and is not
evidence of session restoration.

- Define application-owned profile keys, storage schema versions and explicit
  migration for preferences. Choose the backing format at that boundary.
- Supply approved settings to the current owners through their normal
  configuration or update paths. Do not store values by runtime widget ID.
- Verify ordinary startup, profile isolation, valid legacy settings and
  corrupt/missing storage outcomes.
- If the same adapter stores sessions, verify complete publication and separate
  scope/ownership against the proposed
  [HAL-412 storage contract](SPEC-HAL-412-Work-Session-Restoration.md#8-capture-and-storage).
  Settings round-tripping alone is not session qualification.

---

# 15. Result

After implementing SPEC-HAL-022:

* Halcyon becomes a *real* application framework
* Trading dashboards restore perfectly
* Multi-profile workflows exist
* UI customizations persist
* Chart & ladder widgets reload exactly as used last session
* Layouts behave like professional terminals

This is the baseline that every serious application — especially a trading system — absolutely requires.
