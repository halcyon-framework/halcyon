# SPEC-HAL-362 real macOS conformance capture

The executable uses the production macOS lock adapter and relative-motion conversion with a diagnostic ingress binding. It does not open a production semantic lease or change `RelativePointerPlatform::support`; macOS remains `NormalizationUnavailable` until the real-backend evidence is reviewed.

From the repository root on macOS, run `cargo run --bin relative_pointer_macos_conformance`. The program prints an absolute `.jsonl` evidence path under `target/relative_pointer_macos_conformance/`. Move the pointer inside its window before each `L`, especially after moving the window or ending a lock, so a fresh window-local logical `DownAnchor` is available. The window need not render content; event and operation traces are written to the log.

Use these keys while the harness window has focus:

| Key | Operation and evidence |
| --- | --- |
| `L` | Acquire the actual macOS cursor lock and hide the cursor. Press again while locked to record the adapter's denial of a second acquisition. |
| `R` | Restore the saved `DownAnchor` while hidden only if focus, monitor and backing scale still match; then release and show. |
| `U` | Release and show without restoration. |
| `X` | Simulate the owner unmount cleanup trigger. This tests adapter cleanup, not a real engine unmount. |
| `D` | Clean up, destroy the window and exit. The close button exercises the same path. |
| `Q` | Clean up on normal shutdown and exit. |

Capture separate 1× and 2× sessions. At each scale, move right, left, down and up while unlocked, then lock and repeat. Push toward every window edge while locked, then reverse direction. The `device_mouse_motion` records contain the winit-native delta, the adapter's logical delta, the fused relative delta, the window scale and the unconverted Quartz global cursor location. `cursor_moved` records contain physical and logical window positions and the count of fused absolute pointer moves. Review the ordered samples and aggregate runs for correct signs, identity conversion at both scales, continued edge motion, constant Quartz location while locked, and zero fused absolute moves while locked. The native source and unit are specified in §10.1; the log alone does not establish their provenance.

Repeat a lock followed by `R`, `U`, `X`, `D`, and `Q` in separate runs. Lock then use Cmd-Tab to test focus loss and application switching. Move the unlocked window between displays and repeat the lock/edge/release sequence on each. Check that the pointer is visible and usable after each termination; the JSONL records cannot alone prove that it is not stranded. A scale or monitor change while locked triggers cleanup without a warp. `R` also skips the warp if the recorded safe context no longer holds.

`L` twice proves adapter-level duplicate-lock denial. The harness cannot force a native OS denial, a real engine unmount, or a monitor switch during an active lock. Record those as unproven if they are not observed through a real backend path. Do not mark §12.2 complete or enable `Supported` solely because this executable ran.
