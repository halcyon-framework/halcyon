# 27 live numbered control recipes

Run the ordinary example from the repository root:

    cargo run --locked --example style_gallery

All 27 panels are mounted together in one scrollable space. The original four
occupy the first row at1360 ×820; narrower windows reflow to two or one column.
Every panel retains independent values and editor mounts through ordinary scroll
and layout. There is no global style selector.

The visible panel headings are 1 through 27; new editor values are `Note 1` through
`Note 27`. These are independent starting values,
not a reset of text already edited in a running panel.

- 1–4: square relief, relaxed capsules, selected cards and rotary instrumentation.
- 5–9: compact raised frames with small variations in relief and contrast.
- 10–12: colored shells and related glazed constructions.
- 13–15: flat tiles, outlines and rounded plates.
- 16–20: rocker switches, oblong faces, framed choices and deep bevels.
- 21–23: shaped gradients, open spacing and generous pill forms.
- 24–27: related glossy capsules, silver grooves and quieter rounded plates.

The constructions are independently authored vector examples. Related panels
honestly share construction with small explicit variants. They are not native
wrappers, external assets or a change to Halcyon's default language.

Each panel has a real action/count, immediate on/off value, level0..100,
three individually mounted named choices, a stock editable TextField, and an
availability/recovery control. The level display shows its panel's value.
A drag marked PREVIEW commits on release and rolls back on framework cancellation.
Panel2 uses relative horizontal movement; panel3 uses five-unit steps from its
initial70; panel4 uses vertical rotary adjustment. All other rails use absolute
adjustment. Arrow keys, Home and End edit the focused scalar.
Tab and Space/Enter use the normal application keyboard policy. Escape is not
handled by the example.

## Owners

Controls embed WidgetEnabledState and DiscreteActivationState or declare a
static Drag gesture. Halcyon owns routing, focus, capture and cancellation.
Each family owns one model, panel-anchored LocalCommands receiver and FormBinder
slot. Callbacks hold weak emitters; checked original handles project values.
The Screen explicitly retains its mounts instead of rebuilding on every update.

Each panel declares its complete eight child subtrees through the existing
public closed MAIN composition API. Canvas0, panel body1 and the child interval2
have strict external placement. Each child has finite surface/decor/text order;
the standard focus operation uses its actual face geometry with one uniform
clearance, framework color/width and LAYER_FOCUS below enclosing scrollbar chrome.
Rounded capsules and rotary knobs therefore keep their own contours.

## Focused example tests

    cargo test --locked --offline -p halcyon-rs --example style_gallery --features test-harness

Tests exercise the real public tree/layout/router owners. Native appearance and
input qualification are distinct from these structural and behavioral tests.
