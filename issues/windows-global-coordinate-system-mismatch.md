# Windows: Global coordinate system mismatch

**Status:** open

## Symptom

All demos on Windows exhibit misplaced/dislocated rendering. Every widget, text element, and visual component appears at incorrect positions. This is a systemic issue affecting all rendering, not isolated to specific widgets.

## Reproduction

```bash
cargo run --release --example <any demo>
```

All demos affected on Windows. Same demos render correctly on macOS.

## Observed Behavior

- All visual elements displaced from expected positions
- Text, rectangles, clip regions all affected
- Consistent across all widget types
- macOS rendering is correct

## Root Cause Hypothesis

Fundamental coordinate system mismatch between:
- Layout system (widget positions)
- Renderer (GPU draw commands)
- Platform window coordinates

Likely candidates:
1. **Y-axis direction**: DX12 may expect Y-down while code assumes Y-up (or vice versa)
2. **Origin location**: Top-left vs bottom-left disagreement
3. **NDC transformation**: Normalized device coordinates calculated differently
4. **Viewport setup**: DX12 viewport configuration incorrect
5. **Scale factor handling**: Physical vs logical pixel conversion

## Key Code Paths to Investigate

- `src/renderer/wgpu_renderer.rs` - viewport setup, coordinate transforms
- Vertex shader coordinate transformation
- `viewport_size` uniform usage
- NDC conversion: `(x / viewport.width) * 2.0 - 1.0` style transforms
- Any platform-specific branches (`#[cfg(windows)]` or backend detection)

## Related Issues

These are likely symptoms of this root cause:
- `windows-textfield-text-not-visible.md`
- `windows-text-quality-coordinate-corruption.md`
- `windows-list-content-bleeds-above-header.md`

## Priority

**High** - This blocks all Windows functionality. Fixing this may resolve multiple child issues simultaneously.
