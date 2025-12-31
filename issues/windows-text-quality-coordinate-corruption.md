# Windows: Text coordinate corruption in text_quality_test

**Status:** open

## Symptom

`text_quality_test` demo shows severe text rendering corruption on Windows. Characters appear to stack/overlap incorrectly, with wrong vertical positioning. Text lines accumulate vertically instead of rendering at discrete Y positions.

## Reproduction

```bash
cargo run --release --example text_quality_test
```

On Windows: Text lines overlap and stack incorrectly, creating visual corruption.
On macOS: Text renders at correct positions with proper line spacing.

## Observed Behavior

- Each text size label renders
- Y-coordinate appears to accumulate incorrectly
- Characters overlap previous lines
- Effect worsens as more lines render (cumulative error)

## Suspected Areas

- Glyph Y-coordinate calculation
- Baseline offset handling differences (DX12 vs Metal)
- Scale factor or DPI handling on Windows
- Text layout cache coordinate accumulation bug

## Technical Notes

Windows uses DX12 backend with HLSL shaders (Naga transpilation).
macOS uses Metal backend.

The cumulative nature suggests an additive error in coordinate calculation rather than a one-time offset.

## Related

Likely symptom of: `windows-global-coordinate-system-mismatch.md`
