# SPEC-HAL-362 real macOS conformance capture

The executable uses the production macOS lock adapter and relative-motion conversion with a diagnostic ingress binding. It does not open a production semantic lease or change `RelativePointerPlatform::support`; macOS remains `NormalizationUnavailable` until the real-backend evidence is reviewed.

From the repository root on macOS, run `cargo run --bin relative_pointer_macos_conformance`. This single synchronous command opens the capture window and, after `Q`, prints PASS/FAIL/UNPROVEN verdicts. It also prints absolute `.jsonl` evidence and `.verdict.json` report paths under `target/relative_pointer_macos_conformance/`. Move the pointer inside the window before each `L`, especially after moving the window or ending a lock, so a fresh window-local logical `DownAnchor` is available. The window need not render content.

Use these keys while the harness window has focus:

| Key | Operation and evidence |
| --- | --- |
| `L` | Acquire the actual macOS cursor lock and hide the cursor. Press again while locked to record the adapter's denial of a second acquisition. |
| `1`–`4` | While locked, mark left, right, top or bottom edge respectively; keep moving in that direction after each marker. The report counts subsequent same-direction deltas but cannot verify the physical edge claim. |
| `R` | Restore the saved `DownAnchor` while hidden only if focus, monitor and backing scale still match; then release and show. |
| `U` | Release and show without restoration. |
| `X` | Simulate the owner unmount cleanup trigger. This tests adapter cleanup, not a real engine unmount. |
| `D` | Clean up, destroy the window and create a fresh one in the same run. The close button exercises the same path. |
| `Q` | Clean up on normal shutdown and exit. |

Use a 1× and a 2× display in the same run. At each scale, move right, left, down and up while unlocked, then lock and repeat, collecting at least eight motion samples in each state. Push toward every window edge while locked, press its `1`–`4` marker, and continue in that direction for at least three samples. The `device_mouse_motion` records contain the winit-native delta, the adapter's logical delta, the fused relative delta, the window scale and the unconverted Quartz global cursor location. `cursor_moved` records contain physical and logical window positions and the count of fused absolute pointer moves. The report rejects missing samples and directions as UNPROVEN, flags conversion/leak/cleanup failures, and counts post-marker edge motion. The native source and unit are specified in §10.1; the log alone does not establish their provenance.

In that run, repeat a lock followed by `R`, `U`, `X`, `D`, and finally `Q`. Lock then use Cmd-Tab to test focus loss and application switching. Move the unlocked window between displays and repeat the lock/edge/release sequence on each. Check that the pointer is visible and usable after each termination; the JSONL records cannot alone prove that it is not stranded. A scale or monitor change while locked triggers cleanup without a warp. `R` also skips the warp if the recorded safe context no longer holds.

`L` twice proves adapter-level duplicate-lock denial. The report keeps native OS denial, a real engine unmount, actual physical edge contact, and cursor visibility/no-stranding UNPROVEN. It does not enable `Supported` or mark §12.2 complete.
