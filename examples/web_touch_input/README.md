# Touch Input in a local browser

The Web example runs the same Halcyon screen as `cargo run --example touch_input`.
All controls render to the Halcyon canvas. The HTML hosts that canvas and reports
startup errors.

## Start a foreground session

From the Halcyon repository root on the Mac, use the registered Grip workspace
and the verified isolated `wasm-bindgen` 0.2.127 executable that matches `Cargo.lock`.

```sh
CMAKE=/opt/homebrew/bin/cmake python3 scripts/web_dev.py examples/web_touch_input/live_reload.json \
  --the project workspace \
  --wasm-bindgen "wasm-bindgen"
```

Type `build` and press Enter in that terminal. Once the tool prints `published`,
open [the local example](http://127.0.0.1:8794/) in a WebGPU-capable desktop
browser on the same Mac. A later `build` reloads the page after publication and
resets the demo state. Ctrl+C stops the foreground session. The tool refuses
an occupied port. The loopback address limits access to the host Mac.

## Manual checks

- On a qualified physical touch device, tap the Email field once and observe
  whether the software keyboard opens. Enter and delete text, try IME
  composition, then edit Notes with a newline and an emoji.
- Tap Profile with a finger on a supported host. Choose an option in the
  system picker, then reopen it and dismiss it. Start a pan on Profile and
  check that the page scrolls. Use the mouse or physical keyboard to open
  and navigate the Halcyon popup.
- Tap **Send me updates** and **Include notifications** and check that each
  toggles once. Try the Volume slider and Quantity stepper.
- At **Test tap**, note the count, tap once, and expect an increase of one.
  Two taps add two. Start a pan on the Button and expect the count to stay the same.
- Pan the page and check that it follows your finger. Flick and release to
  observe continued scrolling, then put a finger down again to stop it.
- On desktop, exercise mouse, wheel, and physical keyboard navigation and
  editing, including Tab and Escape.

Record only what was observed. The build and bindgen produce the browser files.
Browser input, rendered pixels, and physical phone acceptance each require a
separate observation. This loopback session is a desktop harness.
