# Experiment Editors

Run the complete current-source native example from the repository root:

```sh
cargo run --locked --example window_editors
```

Run its consumer tests:

```sh
cargo test --locked --example window_editors
```

Editor A opens normally. Click **Open second editor** to create B. Both use the
same `ExperimentEditor` Screen implementation. They share only the committed
experiment name, acquisition mode and revision; each owns its draft, FormBinder,
mounted controls, commands and close confirmation.

1. Change A's Name without applying it.
2. Open B, change its Name or choose **Detailed**, then **Apply**.
3. A shows the new committed values while preserving its draft. Its **Apply**
   reports a conflict. **Reload** explicitly replaces that draft.
4. Open B's mode popup, select/dismiss it, and resize B independently.
5. Edit B and close its window. **Keep editing** preserves the draft.
   A subsequent close followed by **Discard and close** retires B without Apply.
6. A reports the terminal receipt and enables **Open second editor** again.
   The replacement B starts from the surviving committed experiment values.

The primary window retains the ordinary application Quit policy. The example
adds no Escape handler. Form callbacks move owned field values into their local
slots; semantic Apply/Reload actions settle them through the Screen owner.

Read the complete [multi-window guide](../../docs/guide/multi-window-editors.md)
and [source](../window_editors.rs). The source's `application()` factory returns
the ordinary configuration and primary Screen without starting an event loop;
`main` runs them through `App::run`.

This is an unreleased source API, absent from the published `0.274.0-beta`
archive. Retained window opening is supported by ordinary native `App::run`.
WASM and the dedicated headless UI worker return `UnsupportedRuntime`; there
is no second-canvas substitute. Native qualification uses injected AppKit
events and actual captured output, not physical HID, scanout or OS IME proof.
