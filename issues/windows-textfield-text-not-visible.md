# Windows: TextField text not visible

**Status:** open

## Symptom

TextField widget renders the background box and border but no text content on Windows (DX12 backend). The same demo shows text correctly on macOS (Metal backend).

## Reproduction

```bash
cargo run --release --example text_field_demo
```

On Windows: Gray text field box visible, label below visible, but typed text does not appear.
On macOS: Text appears inside the field as expected.

## Observed Behavior

- TextField background: renders
- TextField border: renders
- Label widget below: renders with text
- Text inside TextField: NOT visible

## Suspected Areas

- Text rendering pipeline differences between DX12 and Metal
- Glyph atlas texture format or sampling
- Text positioning/coordinate transform on Windows
- Clip region preventing text from rendering

## Related

Likely symptom of: `windows-global-coordinate-system-mismatch.md`
