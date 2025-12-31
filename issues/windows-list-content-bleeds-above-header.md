# Windows: List content bleeds above header/clip region

**Status:** open

## Symptom

ListView and virtualized list demos show content ("Slot 0 -> Item 0") rendering above the header region on Windows. Content should be clipped but appears outside the intended viewport bounds.

## Reproduction

```bash
cargo run --release --example list_view_demo
cargo run --release --example virtualized_list_minimal
```

On Windows: First item partially visible above header area.
On macOS: Content properly clipped to body region.

## Observed Behavior

- ListView header (yellow/olive): renders at top
- List content: first row bleeds above header
- Clipping: appears to fail or use wrong coordinates
- Rest of list: renders correctly below header

## Suspected Areas

- Scissor rect calculation on Windows
- Coordinate system origin differences (Y-up vs Y-down)
- Viewport offset calculation
- Physical vs logical coordinate conversion for clip rects

## Technical Notes

This may indicate a coordinate system mismatch between:
- Widget layout coordinates
- Renderer scissor/clip coordinates
- DX12 viewport conventions

The partial visibility (not full row) suggests an offset error rather than complete clipping failure.

## Related

Likely symptom of: `windows-global-coordinate-system-mismatch.md`
