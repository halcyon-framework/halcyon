---
doc-id: halcyon-guide-diagnosing-a-frame
class: first-class
authority: explanatory-non-binding
halcyon-revision: b6945ecbf40837cd08723d8a7588f087657851c2
verified-at: 2026-12-27
governing-specs:
  - SPEC-HAL-029
  - SPEC-HAL-040
  - SPEC-HAL-042
  - SPEC-HAL-066
  - SPEC-HAL-266A
  - SPEC-HAL-295A
  - SPEC-HAL-354
  - SPEC-HAL-355
  - SPEC-HAL-357
  - SPEC-HAL-360
---

# Diagnose a frame before optimizing it

The viewport looks jerky. The status bar reports plenty of updates per
second. Which observation is wrong? Possibly neither. A screen can
process data frequently while the same prepared image stays on screen.
An average can also hide a single long pause.

This exercise uses the native `0.292.0-beta` source at the revision
above. You need a working GPU. Start in the checkout root. The
`render-audit` feature is optional and **off by default**.

## First find out what the number counts

~~~sh
cargo run --locked --features render-audit --example showcase
~~~

Open **Viewport 3D**. Find the target line with its physical dimensions
and device pixel ratio (DPR), the requested and committed revisions and
the lifecycle line. Look below them for the extra `cadence/s` and
`audit window` lines. Allow the initial “warming up” sample to pass.

Compare those lines with the [Showcase status bar](../../examples/showcase/README.md#L88-L101).
**screen updates/s** counts calls to `ShowcaseScreen::update`.
On standalone native builds the memory reading comes from this process.
**GPU: active** is fixed text. A “Memory Pool” progress bar in a demo
panel is sample data. None of these reports device memory residency.

### Follow the numbers from left to right

| Observation | What was counted | What to check next |
| --- | --- | --- |
| Admitted update and model revision | Viewport demo updates and changes to the model | An unchanged sample or a camera-only change can leave the model alone. Check the view revision too. |
| Custom prepare and encode | Preparation calls and command recordings | If they differ, inspect the unchanged, inactive and failed counts before assuming a dropped frame. |
| Submit and swap | Offscreen work submitted and the corresponding exchange of textures | This implementation increments the two counters together. They are not independent GPU timestamps. |
| Front publish | Publication of a viewport front | Check the target identity and whether the committed state matches the requested change. |
| Surface present call and renderer advance | Calls in the renderer's surface and frame paths | A call alone cannot tell you when the display scanned out an image. |

The [readout code](../../examples/showcase/tab_viewport_3d.rs#L753-L801)
subtracts two snapshots and divides by the actual elapsed time. The
bottom line gives **counts during that interval**. For example, 12
encodes in 250 ms correspond to 48 encodes/s. Three unchanged
preparations on the last line mean three in that interval.

The demo owns its update counters. The [3D](../../src/three_d/mod.rs#L216-L292)
and [renderer](../../src/renderer/mod.rs#L41-L88) counters are
thread-local. A sample taken on a worker cannot tell you what happened
on the UI thread. Several producers on the same thread can contribute
to one delta. Isolate the workload before attributing it to a widget.

## Run a ten-second comparison

Use the same window size and display for both runs. Record the target
size, projection, sample count and relevant revisions. Keep the scene
and camera movement repeatable. A screen recording is optional and
adds work of its own.

1. With **4x MSAA** off, observe ten seconds after warm-up. Record a
   typical interval and the worst interruption you notice. Keep the
   actual interval length with the counts.
2. Enable **4x MSAA**. Wait for the new target state to commit, check
   the lifecycle line, and repeat without resizing.
3. Restore the original setting. Change only window size and repeat.
   Compare **physical** pixel counts. If width and height both double,
   there are four times as many output pixels.
4. Repeat the same operation with `cargo run --locked --example showcase`.
   The extra labels and counters also cost work. This comparison can
   reveal an observation effect. It cannot isolate the cost of each label.

The interval readouts are a diagnostic aid. They do not retain a
ten-second trace. For a missed deadline, collect individual frame
intervals. A 60 Hz display has about 16.67 ms between refreshes. An
average of 60 calls per second permits a 40 ms gap.

### Decide which measurement would answer the question

| Symptom | Next experiment | Limit of that experiment |
| --- | --- | --- |
| Only the first interaction stalls | Separate creation and initial uploads from a warm repetition. | A faster repeat does not identify which resource was cold. |
| Scrolling is slow but rows are unchanged | Check [layout, realization and paint separately](tabular-and-hierarchical-views.md#is-a-smooth-scroll-entirely-on-the-gpu). | Reusing a row can still require another paint. |
| Input is late under an overlay | Check the [input recipient and capture](input-events-focus-and-actions.md#who-gets-a-click-over-a-3d-viewport) and time the handler on the CPU. | GPU draw calls cannot identify who handled a click. |
| Cost rises with pixel area | Compare one resolution or sample-count change at a time. Inspect GPU pass timings and overlapping layers in a GPU capture. | More pixels alone do not prove overdraw or shader cost. |
| Large upload spikes accompany small edits | Record bytes uploaded, resources recreated and accepted view/model revisions separately. | A count of submissions reveals no byte count. |
| One panel appears expensive | In your own app, keep its allocated rectangle fixed and disable only its content for a comparison. | Shared batches, caches and clipping make the delta a whole-frame effect. |

For a CPU measurement, time the code that updates state, prepares
resources or records commands. For GPU execution duration, use a
GPU trace or supported timestamp instrumentation around the work of
interest. Timing `queue.submit` with a CPU clock measures the call.
Forcing a completion wait after every submit changes the scheduling
you are trying to investigate. CPU and GPU work can overlap.

## How much memory does the atlas use?

The [ordinary renderer](../../src/renderer/wgpu_renderer.rs#L1909-L1912)
starts with a 1,024 × 1,024 glyph atlas. The
[allocation](https://github.com/halcyon-framework/halcyon/blob/1a8a505230736d741a80640e43caa4d83a01f59c/src/renderer/glyph_atlas.rs#L509-L567) has four bytes
per texel and a separate CPU mirror. At that size one texture has
4,194,304 bytes of texel payload, or **4 MiB**. The CPU mirror holds
another **4 MiB** of bytes. Counting both as GPU allocations would
double the estimate incorrectly.

Doubling both axes gives **16 MiB** per copy. During
[growth](https://github.com/halcyon-framework/halcyon/blob/1a8a505230736d741a80640e43caa4d83a01f59c/src/renderer/glyph_atlas.rs#L978-L1018) storage for the
old and new sizes can coexist. Occupancy is a different question.
Two hundred small glyphs and two hundred large glyphs need different
areas. Even adding the ink areas misses padding and fragmentation.
`GlyphAtlas::size` and `glyph_count` describe an atlas you have access
to. The renderer keeps its atlas private. The cadence feature supplies
neither an occupancy map nor a device memory total.

Run the growth and eviction checks on a Mac with a working GPU.

~~~sh
cargo test --locked --lib complete_text_realization_preserves_ -- --test-threads=1
~~~

The [fixtures](../../src/tests/renderer_z_order.rs#L4417-L4480)
deliberately constrain the atlas and compare pixels through growth
or eviction pressure. The small test dimensions are not production
defaults. For the path from font to texture see
[Where do the pixels of a letter come from?](text-and-typography.md#where-do-the-pixels-of-a-letter-come-from).

## Estimate a viewport separately

Assume a 1,024 × 512 **physical** render extent, four bytes per color
sample, one mip level and `Depth32Float`. The ordinary offscreen
[texture pair](../../src/renderer/custom_render_pass.rs) holds two
single-sample images. The [viewport attachments](../../src/three_d/viewport.rs#L640-L696)
include depth and, for four samples, a multisampled color target.

| Resource | One sample | Four samples |
| --- | ---: | ---: |
| Front and back color | 4 MiB | 4 MiB |
| Depth | 2 MiB | 8 MiB |
| Additional multisampled color | 0 | 8 MiB |
| Total modeled payload | **6 MiB** | **20 MiB** |

The four-sample case resolves into the ordinary back image. Counting
the entire front/back pair four times would overstate the cost.
These sums exclude other targets, transient effects, uploads, old
generations, driver overhead and hardware-specific storage. They
are arithmetic examples. Measure actual residency separately.

## Check the observations

The audited Showcase built on macOS arm64. The ten viewport and default
navigation checks passed, including the readout mount test. The atlas
growth and eviction checks also passed. The ten-second comparison is
a manual exercise. No frame rates, GPU timings or memory readings are
claimed from those tests.

~~~sh
cargo test --locked --features render-audit --example showcase tab_viewport_3d::tests
cargo test --locked --features render-audit --example showcase showcase_defaults_three_d_navigation_to_fly
~~~

The readouts are implemented example diagnostics (authority **none**).
HAL-266A and HAL-295A govern preparation and publication. HAL-354 and
HAL-360 govern retained updates and complete text realization. The
measurements above explain how to inspect those paths. They add no
timing, allocation or presentation guarantees.
