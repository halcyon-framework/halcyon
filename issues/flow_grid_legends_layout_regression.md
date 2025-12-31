# flow_grid_legends visual regression

**Status:** investigating

## Symptom

Layout visually incorrect / collapsed compared to prior behavior.

## Reproduction

```bash
cargo run --release --example flow_grid_legends
```

## Confirmed Facts

- Widget tree is populated (50+ nodes observed)
- Layout executes (verified via debug logging)
- Paint executes (verified via debug logging)
- No empty tree condition
- Root rect dimensions correct (1000x800)

## What Is NOT the Cause

- Rebuild lifecycle (tree persists correctly)
- layout_transition system (not involved in this demo)
- Empty widget tree (tree is populated)

## Unknowns

- Exact widget or constraint causing visual regression
- Whether FlowGrid, Legend, or Container is source
- Specific layout constraint propagation failure
- When regression was introduced

## Investigation Notes

Debug logging confirmed:
- `layout_tree` called with populated tree
- `paint_tree` called with valid scene
- No frame-to-frame tree corruption

Visual symptom suggests layout calculation issue within specific widget(s), not lifecycle issue.

## Next Steps

- Compare current FlowGrid layout behavior against expected
- Check Legend widget constraint handling
- Review recent commits affecting layout constraints
