# Windows: Window resize reverts to original size

**Status:** open

## Symptom

Some demo windows revert to their pre-resize dimensions after a resize attempt on Windows. The window momentarily resizes, then snaps back to the original size.

## Reproduction

```bash
cargo run --release --example <various demos>
```

Attempt to resize the window by dragging edges/corners.

## Observed Behavior

- Window resize drag begins
- Window visually resizes during drag
- On release, window snaps back to original dimensions
- Not all demos affected (conditions unclear)

## Unknown Conditions

- Which specific demos are affected
- Whether it depends on resize direction (width vs height vs corner)
- Whether it depends on initial window size
- Whether it correlates with other Windows rendering issues

## Suspected Areas

- Window size constraints (min/max size enforcement)
- Event handling order (resize event followed by contradicting set_size)
- winit window attribute configuration on Windows
- Surface reconfiguration triggering size reset
- Layout system requesting specific size that overrides user resize

## Investigation Notes

May be related to the pipeline rebuild fix in `reconfigure_surface()`. Check if resize handling path has any size-setting side effects.

Check for:
- `window.set_inner_size()` calls during resize
- `request_inner_size()` calls
- Conflicting size sources between layout and window manager
