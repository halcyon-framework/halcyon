# SPEC-HAL-403: Damage-Aware Retained Surface Composition

**Author:** Halcyon Architect
**Date:** 2026-11-30
**Status:** Adopted / Binding architecture and initial execution profile; implementation and qualification pending
**Owner:** Halcyon renderer
**Inspected baseline:** `9358da3ef9e38051d5ca8cd11186c9ea9fec78ec`
**Scope:** Ordinary single-sample SDR target composition, physical damage, retained composed pixels, exact source evidence and original-command custody.

## 1. Purpose and governing authority

A retained UI shall not repeatedly rasterize and blend an entire surface merely because a small foreground primitive changed. Retained widget state, scene fragments, GPU geometry and producer textures do not themselves retain their composed pixel result. This contract makes pixel composition locally repairable without changing what the application presents.

The motivating workload is a small animated vector stroke alongside large stable GPU-produced images. Those images must neither be recomputed by their producers nor sampled across their complete destination on every stroke update when their unchanged content is proven. The same mechanism serves text, caret, hover, selection and small data updates, not a particular widget or application.

HAL-385 sections 14-15 already eliminate unchanged backdrop filtering and intermediate full-target copies. Their optical checkpoint is not the final composed surface. A further checkpoint at an arbitrary draw boundary does not solve general damage.

### 1.1 Dependencies

- [HAL-002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md): immutable scenes, ownership and phase isolation.
- [HAL-083](SPEC-HAL-083-Unified-SceneGraph-Diff-Engine-v2.md) and [HAL-083A](SPEC-HAL-083A-SceneCache-Dispatch-Mandatory-Wiring.md): existing scene diff, dispatch and Build-only consumption.
- [HAL-354](SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md): retained fragments, frame admission, proportional preparation and quiescence.
- [HAL-084](SPEC-HAL-084-RenderGraph-v2.md), [HAL-359](SPEC-HAL-359-Cross-Pipeline-Z-Order-Execution.md), [HAL-150](SPEC-HAL-150-Compositor-Authority-and-Limits.md): immutable topology, final admitted order and projection-only authority.
- [HAL-040](SPEC-HAL-040-GPU-Resource-Lifetime-Management.md), [HAL-030A](SPEC-HAL-030A-Swapchain-Queue-Depth-and-High-Refresh-Cadence.md): backing, command custody, queue ordering and presentation.
- [HAL-263A](SPEC-HAL-263A-Image-Alpha-Contract-Correction.md), [HAL-263B](SPEC-HAL-263B-Image-Registration-Lifetime-Correction.md), [HAL-266A](SPEC-HAL-266A-Per-Target-Custom-Render-Preparation.md), [HAL-295A](SPEC-HAL-295A-Custom-Render-Pass-Authority-Reconciliation.md), [HAL-360](SPEC-HAL-360-Complete-Text-Realization.md): actual sampled content, target binding, complete realization and source lifetime.
- [HAL-385](SPEC-HAL-385-True-Frosted-Backdrop-Glass.md), [HAL-395](SPEC-HAL-395-Selective-Bloom-and-HDR-UI-Composition.md): optical graph, dependency domains, admission and shared budget.

The coordinated amendments to HAL-040, HAL-084, HAL-354, HAL-385, HAL-295A, HAL-263B, HAL-266A and HAL-030A form one authority unit with this SPEC. HAL-015 and HAL-039 remain drafts except for their previously adopted clauses. Proposed HAL-363/364 historical-presentation contracts are not adopted by reference.

### 1.2 Non-goals

No new compositor, scene graph, semantic layer, UI phase, scheduler, public widget damage API, frame cap, hidden production switch, independent rendering service, platform window, canvas or secondary GPU queue. No application-specific exception, image substitute, lower-resolution mode, skipped animation sample, assumed swapchain preservation or platform partial-present requirement. No general historical-image API.

Section 5 defines the initial execution profile. General regional recomputation of nonlocal optical effects requires a subsequent explicit extension using section 4's dependency law; it is not implicitly adopted here.

## 2. Observable invariants

**INV-403-RESULT:** Given identical complete admitted current scene, target, resource contents, shader inputs and presentation state, repaired output equals ordinary full composition at the same stored attachment representation, pixel coordinates, clipping, sample/coverage, color conversion, alpha and effective paint order. No new numerical tolerance is admitted. A pre-existing material-specific oracle remains governed by its own SPEC. Failure to establish equivalence selects ordinary composition.

**INV-403-OUTSIDE:** Every pixel outside the selected repair union must already equal its current ordinary result. Widget dirtiness, a stable resource ID, a prior present, or a hash alone is not a proof.

**INV-403-INSIDE:** Every pixel inside the union is reconstructed from an exact current lower-order seed, then the current ordered intersecting operations. Drawing changed translucent content directly over its old final pixels is invalid. All old coverage that can disappear is repaired.

**INV-403-PROPORTION:** On admitted local repair, composition rasterization and target-local intermediate writes are restricted to the conservative physical repair union. No full-size intermediate copy, full-suffix rasterization outside it, or recomputation of unchanged admitted optical/producer content. The complete final presentation transfer is a separate cost. Driver tile traffic, vertex processing, uploads and display/compositor work are not inferred from scissor area.

**INV-403-CURRENT:** Retention is reconstructible renderer-owned cache state, never authority over widgets, producer semantics, target visibility or which scene is current. Complete current ordinary admission remains mandatory, with its existing failures and required content.

**INV-403-QUIESCENCE:** No changed visual state and no existing presentation requirement means no new rendering or presentation. Optional allocation, expiration, miss or completion does not introduce frame demand or a wake loop.

## 3. Retained result and exact visual evidence

### 3.1 Target identity and ownership

The existing WgpuRenderer may own one useful retained complete color attachment R per eligible live target and a bounded immutable CPU witness of its contents. R includes ordinary MainUnderlay and Overlay composition. It is not a public registered Image, a producer output, SceneCache object, native surface or widget texture. R is nonswapchain, with exact current physical extent, attachment-view format, alpha interpretation, sample count one, and baseline device/Queue. Use only its required attachment/sampling and actually declared transfer usages.

Suitability includes the renderer/device lifetime, exact live SurfaceId and allocation/configuration incarnation, logical/physical extent, exact DPR, view/color/alpha/sample contract, effective frame constants, shader/pipeline interpretation and ordinary target class. Reconfiguration, retirement, incompatible interpretation or device loss revokes suitability. Reusing a numeric SurfaceId never inherits content.

The CPU witness records the actual ordered admitted operations, their conservative physical coverage and common lower-order seed proof for a specific content generation of R. It is not another scene graph. It retains no borrowed WidgetTree, SceneCache, glyph layout or producer state. Existing exact immutable CPU evidence may be shared if its actual retained allocation is accounted for.

R stores already-composed pixels. Its witness does not keep a historical producer front registered, retain old GPU source handles or pin old source textures. Repair samples the current source, not a historical front.

### 3.2 Witness construction and equality

Use final executable per-target HAL-359 commands after ordinary target binding, complete text realization, image admission, clip projection, resource/pipeline revalidation, optical marker elimination and actual draw-range calculation. A record includes all actual output-affecting inputs:

- Emitted geometry/indices, transform, UVs, raster/coverage inputs, effective order/scope, clip and current scissor.
- Material, blend and alpha interpretation, all used shader inputs including dynamic values, actual uniforms/instances. A gradient stroke includes its mapping and all stops.
- Exact sampled Image content and sampling evidence, or explicit unqualified/volatile classification.
- Realized text quads and exact actual sampled glyph atlas content/allocations, raster profile, color and target inputs.
- The clear, target/pipeline interpretation, and relevant destination-dependent operations.

Use the smallest independently attributable ordinary primitive or executable draw subrange preserving the actual geometry and order. If a batch cannot be decomposed without ambiguous ranges, use the complete draw and union of its coverage. No mesh/texture duplication per region. The final admitted schedule, not widget keys, is the replay authority.

Exact equality requires all canonical finite input bits or proven exact immutable owner identities, plus all source content proofs. A digest accelerates candidate lookup but never establishes equality by itself. A SceneNodeKey, stable Arc address, registration serial, GPU handle or DrawBatchKey alone is insufficient. Unkeyed paint is not intrinsically ineligible.

Text follows HAL-360 complete ordinary realization. The existing atlas owner qualifies sampled allocation/content identity; unproved content is conservatively changed. Atlas growth, repacking, slot reuse, raster changes or unknown writes must not silently reuse old pixels. A coarse atlas-wide change is allowed to dirty affected text until finer existing-owner evidence is available. No duplicate atlas, persistent shaping references or production readback.

### 3.3 Image content classes

Registration establishes which view may be sampled, not whether its texels remain equal. Admit exact equality only for:

1. Renderer-private immutable CPU uploads with the existing HAL-385 section 14 provenance.
2. Current fronts from a qualified owner-managed publication under section 7, with actual content generation, view, sampling, target and producer/renderer lifetime.

All other textures/views, including publicly writable aliases, are volatile for comparison. Every admitted comparison marks their old/current output coverage as needing repair, even with equal texture_id and registration generation. Volatility does not request another frame or change ordinary Image rendering.

A new generation, withdrawal, replacement, sampling change, moved occurrence or admission change dirties affected coverage. A volatile occurrence with proven finite coverage can be replayed regionally; unknown coverage declines local repair. All actually sampled current sources retain their ordinary admission and read custody, including unchanged intersecting draws.

## 4. Physical damage law

### 4.1 Coverage

Physical regions are half-open integer rectangles clipped to the actual target extent. Use checked arithmetic and existing canonical logical-to-physical conversion/current metrics. Coverage includes complete possible nonzero write support: actual transformed geometry, stroke expansion, AA/sample support, effective clip/scissor, shadow/glow outsets, glyph quad extents and admitted material output domain. Layout and hit bounds are not raster proof. Clipping can reduce bounds only with actual admitted coverage evidence. Unknown or invalid coverage becomes full-target damage or declines repair.

A destination-local operation writes pixel p as a function of its own admitted source/material and prior destination at p; it has no dependency on another destination pixel. Texture filtering in a separate source image does not make an operation nonlocal in destination space. A changed source still dirties its complete affected destination coverage.

### 4.2 Ordered comparison

Let O and N be old retained and current ordered operation records above one common exact seed. Keep an order-preserving subsequence of paired records with complete exact equality. D0 is the union of every unpaired old operation's conservative coverage and every unpaired current operation's coverage. Volatile operations compare unequal even to themselves. Insertion, removal, movement, reorder, material, geometry, clip and source changes use the same rule.

Initial deterministic algorithm: trim exact equal prefix/suffix records; find unique exact equality-class representatives on both sides of the remaining middle and keep an increasing subsequence of their old indices in current order. Confirm every match by exact equality. No old record can be matched twice; no order reversal. Ambiguous identical duplicates may remain unmatched. Bound comparison work and memory under section 8; on exhaustion choose ordinary composition. No quadratic all-pairs diff or promise of minimum edit/pixel damage.

Proof: outside the union of unmatched old/new write supports, only the kept subsequence contributes. Its actual values, order and common seed are equal. Induction over destination-local operations proves equal final pixels outside D0. Inside the repaired union, reset to the current seed and replay all current intersecting operations; this proves the ordinary current result independently of previous translucent pixels. Old support is essential for removed or moved geometry, and unchanged intersecting higher-order draws cannot be omitted.

### 4.3 Nonlocal effect dependencies

The general contract distinguishes each operation's write support W_i and complete lower-order target read set R_i(p) for each written pixel p. Given lower-order damage D, add every current effect output pixel p whose R_i(p) intersects D, plus old/current affected support of changed effects, inputs, clip, transforms or parameters. Propagate in actual ordered graph dependency order. A proven complete replacement may remove dependencies only where its actual overwrite/source/coverage law proves independence; the initial profile does no occlusion pruning.

A future regional effect evaluation must also close required input regions backward through every current read dependency, including filter/interpolation support, halo and exact original lower-order source. Forward propagation alone cannot reconstruct valid pixels. Unknown influence or input support requires full recomputation.

HAL-385 V/Q/S, actual kernel/displacement/bilinear domains and HAL-395 source/filter/composite domains remain authoritative. Never truncate a filter to the repair rectangle, use old final pixels as lower-order backdrop, sample stale intermediate content, or assume effects commute. Section 5 initially admits only a common exact seed followed by destination-local operations. All nonlocal effects outside that seed remain on their full ordinary graph.

### 4.4 Bounded regions

Use a target-local physical grid of 32 x 32 pixels, with edge cells truncated at actual extent. Mark every cell intersecting D0; D is the conservative union, not a new damage authority. Merge horizontal runs and vertically adjacent runs having identical x interval into deterministic nonoverlapping rectangles, ordered by y then x. Process all of D exactly once. Checked integer area and membership; no duplicate blend, uncovered cell or out-of-extent scissor.

The grid is metadata only, not a GPU tile atlas, per-tile scene or tiled swapchain. The union need not be minimal. Bounds and ordinary fallback are in section 8.

## 5. Initial execution profile

### 5.1 Exact current seed

After complete ordinary admission, select one common seed:

- Exact ordinary clear value for a surface with no effective Frosted Glass, Bloom or other nonlocal graph operation.
- Exact current qualified immutable HAL-385 section 14 checkpoint after the final effective MainUnderlay glass replacement, with equal complete current prefix witness, compatible target and lawful live read lease. Section 15's same-format identity seed and order apply. The remaining MainUnderlay suffix and Overlay contain only destination-local operations.

Changed seed, prefix witness, boundary, effect or target interpretation invalidates the incremental comparison. The existing complete current graph executes. No partial optical filtering, wider section 14 source eligibility or stale seed is authorized. Text, paths and current GPU-produced images can occur in the final retained result above the optical boundary because their current proof is independent of checkpoint eligibility.

Unproved companion/occurrence graphs or target formats retain their complete ordinary routes. This is not adoption of historical-presentation or new source capability.

### 5.2 Initialize R

Optional initialization uses an otherwise admitted ordinary frame. Draw the full exact current result directly into R, using the existing clear or optical seed and ordinary ordered schedule. Present through the existing identity transfer to the acquired output. Do not draw the full scene twice or read/capture the swapchain. Do not allocate an extra full-size accumulator merely to obtain R.

Preserve required Main/Overlay storage and blend boundaries when needed for exact parity. The current frame's normal presentation proceeds; the retained generation is eligible only after its original initialization command and resource validation qualify under section 6.

If retention is not admitted or useful, keep the existing ordinary path including HAL-385 section 15 direct output. Optional allocation qualification demands no second App attempt or independently presented frame.

### 5.3 Repair R

For qualified nonempty D:

1. Begin a declared pass loading R. This preserves pixels outside D; a whole-attachment Clear is forbidden in a repair pass.
2. For each disjoint repair rectangle, reset its pixels to the exact current seed. Clear uses a scissored nonblending replacement proven identical to ordinary stored clear. A checkpoint uses the existing pixel-address identity seed clipped to the rectangle. Checkpoint and R are distinct; R is not its own sampled seed.
3. Replay the exact current MainUnderlay suffix (whole MainUnderlay for clear) and current Overlay operations whose conservative coverage intersects the rectangle. Preserve order, blending, current source resources, geometry, transform, text realization, clip parameters and UVs. Intersect every actual ordinary scissor with the repair rectangle; skip empty intersections. Keep full original viewport/projection and fragment coordinate origin, never remap to a small viewport or change AA/filter derivatives. Every admitted pipeline must obey the additional physical scissor. A pipeline without this proof cannot participate.
4. Store R. Preserve a separate ordinary Main/Overlay boundary where exact storage/blend parity requires it, with the same disjoint union. One pass may process several rectangles only under the destination-local and ordering proof. Replay unchanged intersecting lower and higher contributions, not just changed draws.
5. Present the complete result through section 9.

All work is declared RenderGraph topology. R has an incoming logical content version, unique version for every ordered writer and final read-only presentation dependency. Versions may alias the same physical R only through proven ordered attachment Load/Store and explicit dependency order. No multiply-written logical handle, sampled read of an attachment being written or hidden renderer pass. The acquired output remains a sink.

### 5.4 Empty damage and fallback

D empty proves the complete retained result is current. If presentation is otherwise required, transfer R once; existing frame admission decides whether presentation is required. No new skip-present policy.

When optional retention cannot qualify or is not useful under section 8, use the existing complete ordinary current graph with unchanged content/admission/failure semantics. A miss is not a degraded material, missing draw, stale frame, lower resolution or suppressed error. A full ordinary route bypassing R revokes R's usable witness; reclaim or initialize only under lawful custody. Do not compare against a scene never written into R. Independent targets remain independent.

## 6. Content transaction and GPU custody

### 6.1 Original command and initialization

Extend the existing original-command wrapper and Queue handoff (currently EncodedTargetCommands and consuming MultiTargetRenderOutput submission path). Generalize private use attachment only as needed; no parallel submitter, raw-command reattachment or second queue. Each use binds exact R allocation, target incarnation, base generation if any, proposed result generation, immutable witness, actual seed/source reads and exact original command.

Complete current Compile qualification precedes encoding. Execute consumes only declared immutable graph/ranges/bindings; no allocation, admission change, SceneCache access or retained-result authority mutation.

Track independently: allocation and target/format validation; latest authenticated scheduled content generation and witness; initialization/content qualification; actual unsubmitted, handing-off, submitted, completed, cancelled, retired or unconfirmed custody.

A prepared or encoded command cannot become the next base. Initialization first qualifies after its exact actual submission, completion observation, successful allocation/validation and healthy compatible device/target. A cancelled, failed or uncertain initialization never publishes valid pixels.

### 6.2 In-place successor writes without frame waits

After qualified initialization, one private R may be advanced by successive exact original commands on the one baseline Queue. This is an explicit ordered-update contract, not completion-free reclamation.

- At most one prepared/encoded not-yet-authentically-submitted retained use names the backing. No earlier unsubmitted command may later read/write it. A successor names the exact latest authenticated scheduled generation.
- All predecessors that read/write R have actually submitted to the same Queue in the proven order before the successor is admitted. Each predecessor's terminal read follows its writers; it precedes the successor's writes in that Queue timeline.
- Advance scheduled head and witness only at the actual original-command handoff after Queue::submit returns and all mandatory submission custody is successfully installed. Never advance on Compile, Encode, raw extraction, present call, callback for another command or CPU epoch. Completion bookkeeping is separate.
- A same-Queue successor may use that scheduled generation before its GPU completion callback solely for ordered update of this same private R. It may not reclaim storage, reuse it for another target, return it to a pool, expose an external alias, sample it on another Queue or claim the predecessor was displayed.
- Bound outstanding uses by three submitted unresolved uses plus one unsubmitted use per backing. Track each through existing authenticated completion; coalesce completed serials only with proof of the actual ordered submissions covered. If this optional bound is unavailable, choose ordinary composition rather than wait, add buffers, slow animation or change the scheduler.

This narrow permission avoids either a wait per color sample or a complete copy into another texture per frame. HAL-040/HAL-385 completion-only backing reclamation and other resource overwrite rules remain unchanged.

### 6.3 Failure and retirement

Dispose of the exact still-sealed unsubmitted command before marking cancellation. A known cancellation publishes no new generation and preserves the earlier valid one. If custody is uncertain or raw command escapes, revoke suitability before escape and quarantine the actual allocation/uses until safe device retirement. Another command's completion, reconstruction or later raw drop does not settle it. No unbounded replacement allocation workaround.

Submission and presentation are separate observations. A failed presentation neither proves nor disproves submitted writes to R and must not advance last-presented semantic state. Failure of validation, qualification, device health or actual producer command invalidates affected scheduled/completed content and dependent successor proofs. A completion callback establishes settlement, not content success by itself. On known failure do not submit dependent work; when an asynchronous failure is first learned, revoke the chain and recover through complete ordinary current composition using existing recovery authority. Do not assert successful pixels from uncertain work or introduce a retry loop.

Resize, target/device retirement, supersession, abandonment, eviction and optional rejection revoke affected suitability; reclaim only on lawful terminal observations. No UI wait or historical source pin solely to keep an invalid R alive.

## 7. Exact current producer content publication

### 7.1 Existing missing proof

HAL-295A INV-295A-008 requires same-Queue writes, swap and registration order and forbids writing a registered sampled front. HAL-266A owns current target-specific binding. These laws are necessary, but ordinary ImageBinding generation and CustomRenderPass::swap_count do not authenticate immutable content. Public CustomRenderFrame::encoder_and_view exposes an actual writable view; a borrowed wgpu handle can be cloned. Arbitrary view ingress cannot promise immutability through a numerical generation.

Extend the existing CustomRenderPass and Image registration authority. No separate producer registry, public immutable flag, caller-supplied revision assertion or permanent historical front pin.

### 7.2 Qualified current-front publication

Private provenance may certify the exact existing producer backing, its actual final writing command, baseline device/Queue and current registered view. Issue a non-reused publication identity only on successful authenticated submission-and-swap, not request, begin_frame, allocation, arbitrary registration or paint. Initial unwritten fronts and unproved/escaped writers do not qualify. Same-Queue publication does not wait for GPU completion.

The existing producer/frame owner must enforce:

1. Reserve the actual back and one live original final writer. Seal producer identity, backing incarnation and Queue into the frame. Foreign, superseded or duplicate writers cannot publish qualified content.
2. Keep private writable front/back textures and views out of external aliases. Add a sealed back-render-pass operation in the existing CustomRenderFrame: supply the ordinary wgpu RenderPass, not the private attachment or original encoder. Accept existing color load/store, optional depth/stencil and optional caller-owned multisample color attachment resolving into the private back. Owner selects the actual final view, validates compatibility, finishes/submits original encoder and owns swap. Producers bind their existing pipelines/resources and draw in the pass. Necessary owner-local pre-final work retains its lawful order; only sealed private helpers that cannot export final write authority qualify. Do not introduce a general command-wrapper subsystem. A complex unsupported producer remains ordinary/unqualified until its real existing final write seam is migrated.
3. Keep public encoder_and_view and arbitrary raw registration APIs functional. Before exposing a writable private view/encoder alias, irrevocably mark that backing incarnation unqualified for content equality. Do not infer restored exclusivity from dropping a reference, successful submit, swap or new registration. A newly allocated unescaped backing may qualify. Ordinary raw use is not a new rendering refusal just because it cannot enable retention.
4. Authenticate actual successful submit, swap, view and sampling at the existing direct/deferred registration transaction. Attach private provenance to ImageTextureEntry/current admission. Use existing synchronized registration channels; a qualified private view must not escape through a publicly writable registration queue. Public raw entries cannot attach/revive provenance. Replacement, withdrawal, raw re-registration, incompatible target or queued known supersession revokes current proof at the existing admission cutoff.
5. Protect the current registered front and every unsubmitted sampled use through actual ordinary current Queue submission. A former front may become writable only after withdrawal/replacement and authenticated ordering of prior sampled commands on that Queue, with no outstanding unsubmitted or uncertain reader/writer that can act later. Preserve stronger special-producer lifetime/pin rules. The retained pixel witness is not a continuing sampled use.

Publication, view registration and absence of escaping writers are distinct. A Rust reference lifetime alone does not prevent wgpu cloning. Device/backing retirement, raw escape, publication mismatch, incompatible target or writer failure/uncertainty revokes proof. Without proof, ordinary sampled content is volatile, not silently frozen.

### 7.3 Integration

Reuse CustomRenderPass, ImageBinding, existing per-target binding table and ImageTextureEntry. Provenance follows the actual current binding, not another target's publication. No extra Image occurrence, callback, private scene, semantic revision, second publication table, source snapshot registry or GPU readback to discover equality. No historical source retention merely because already-composed pixels remain.

The representative workload must include genuinely published stable custom images and real changed publication, withdrawal/resize and ordinary producer activity. Migrate necessary actual producer seams through their lawful owners. A synthetic immutable CPU image alone does not qualify the original workload. Third-party raw producers retain ordinary current semantics. Consumer-specific source changes require their own owner/scope, not an application whitelist.

## 8. Bounded admission, selection and cost

### 8.1 CPU and repair bounds

Initial internal engineering ceilings (not product switches): 1,048,576 physical grid cells per target, 64 merged repair rectangles, 8 MiB damage evidence per target, 32 MiB renderer-wide. Charge actual allocated capacity, retained payloads, temporary comparison/index/region storage and pending witnesses; count a shared allocation once. Use checked sizes and bounded allocation. Comparison work is linear in witness bytes plus O(n log n) in admitted operation records and bounded region construction, not quadratic in scene size or target pixels. No unbounded historical list or per-pixel CPU scan. Exhaustion declines local repair.

Select local repair only if D covers at most one quarter of actual target area, contains at most 64 disjoint rectangles, and total replay draw invocations across rectangles do not exceed complete ordinary current replay draw count. Seed invocations are separately counted and bounded by rectangle count. Check actual admitted schedule; no layout-only cost guess. Empty D follows section 5.4. Use checked exact integer comparisons. These initial limits prevent amplification, not guarantee wall-clock savings; measured changes require explicit SPEC amendment.

### 8.2 GPU backing

Use existing WgpuRenderer physical owner and HAL-040 custody. At most one useful live full-size R per target, plus only the bounded retired/in-flight allocations actually required by resize/failure and small binding/uniform storage. No per-frame full-size ping-pong, full-frame copy to obtain write ownership, per-tile texture, second final-output cache, duplicate producer texture or extra scratch pool. Reuse compatible backing only through lawful custody.

R, optional checkpoint and existing optical scratch/accumulator/Bloom storage share the existing HAL-385 256 MiB complete-plan and 768 MiB resident composition ceilings. Charge actual distinct allocations and all prepared, encoded, submitted, pending, retired, free-but-resident and uncertain capacity once. No additional allowance for R. Ordinary non-optical graphs acquire no new mandatory backing; their optional retained composition shares these ceilings. Other producer/device budgets remain authoritative.

Establish complete current ordinary mandatory resource minima and existing non-reclaimable resident floor across targets first. Optional retention must not displace another target's otherwise admissible current ordinary requirement. Evict safely reclaimable unused optional storage before new optional allocation. A declined unencoded reservation is released. Genuine outstanding/uncertain charges remain; if a non-reclaimable floor prevents ordinary admission, report the actual resource refusal rather than false fallback or CPU wait. Native/WASM allocation/validation readiness uses existing renderer owner qualification. Pending/failed optional allocation selects normal graph without a new frame demand; avoid repeated failed allocations on unchanged admission evidence.

### 8.3 Automatic initialization and measured benefit

Consider initialization after two consecutive actual ordinary admitted comparisons establish the same qualified seed and useful bounded nonempty repair under section 8.1. Observe ordinary frames; no synthetic presentation, extra animation sample or warm-up frame. When optional allocation qualifies, initialize on the next otherwise admitted eligible frame. Incompatible seed/geometry, broad volatile coverage or capacity failure resets suitability. Reuse safe allocated capacity without assuming old pixels are current.

No user-facing retention mode. Preserve HAL-385 section 15 direct output when retention is ineligible or not useful. Large changes and active interaction must not incur repeated full copies merely to maintain unprofitable retention. Qualification must establish net benefit in the real representative workload; do not mask a slower path with fewer submitted frames, reduced animation or quality changes.

## 9. Presentation and platform limit

The acquired output remains a sink. Use the existing exact same-format identity terminal transfer to initialize its complete extent from R. Swapchain storage, including browser canvas textures, may be new or undefined at each acquisition. Never Load or copy an assumed prior presented image as current source. No required COPY_SRC/COPY_DST or buffer-age capability is added to a window surface.

Separate current preparation, region-local repair and complete output transfer/presentation costs. The last can remain proportional to target area even with tiny damage. Smaller scissor area or pass counts are not proportional power or physical display/compositor guarantees. A platform damage/partial-present hint requires a separate transport contract with actual capability and preservation proof.

No change to existing acquisition, submission, present-mode/queue-depth, visibility, occlusion, frame admission, animation or wake authority. A required re-presentation may use a complete current retained result; retention cannot suppress required presentation or demand a new one.

## 10. Integration boundaries

Existing seams: ordinary App scene diff/dispatch and retained fragments; DrawPlanBuilder; SurfaceCompiledData, SurfaceDrawCommand, SurfaceDrawRanges after current admission; existing HAL-359 range-aware encoder; WgpuRenderer optical witness/FrostedSurfacePlan/FrostPool and section 15 identity seed; existing Image registration, text/geometry preparation, target binding, custom publication; consuming output and authenticated submit/present/completion.

Extend the existing shared dispatcher with a region restriction intersecting each actual pipeline's scissor, not a second draw implementation. Build remains CPU-only and consumes SceneCache at the established boundary. Select the canonical current scene before diff. Carry immutable draw/coverage descriptors; compare their final fully admitted executable counterpart against renderer-owned prior witness at the existing Compile-owned CPU graph-specialization seam (already used by HAL-385). Freeze selected topology, regions, ranges and physical bindings before Execute. No late SceneCache access, new scene/callback, phase restart, graph mutation, allocation or upload in Execute.

Implement in independently qualified owner units where necessary: source provenance, composition/custody and actual affected producer/consumer integration. No intermediate unit is a claim of completed damage-aware rendering. No user-facing preview path, new switch or incomplete public feature. Existing version and public APIs remain unchanged unless an exact separately reviewed compatibility change is required. This is architecture authority, not publication authority or proof of implementation.

## 11. Qualification and closure

### 11.1 Correctness

Compare actual ordinary full and repaired output for exactly matched current admitted inputs and target interpretation. Use original complete-frame readback on actual Metal and browser WebGPU, integral and fractional DPR, admitted SDR sRGB view/storage and opaque/transparent targets. Readback is test evidence only. Identify exact source/runtime/backend, scene, source generations, target/backing and command shape. Match animation, scroll, pointer, overlays and navigation state; do not attribute different scene states to renderer output.

Required focused witnesses:

- Unchanged scene; changed gradient stroke, glyph/caret and translucent shape; insertion/removal; moved geometry and both supports; clip change; disjoint/overlapping candidate damage; tile/target boundaries. Check every output byte, actual scissors/draw selection and translucent overlap behavior.
- Actual cross-pipeline Main/Overlay order, clipping, scroll, stable/new Image generation, atlas content change, dynamic material values; independent targets and incarnation/reconfiguration; no incompatible reuse.
- Stable qualified optical checkpoint with changed ordinary suffix; changed prefix/effect/source/geometry takes ordinary fallback; preserve admitted Bloom and optics, with no widened prefix eligibility.
- Actual custom final writes, stable published front, changed content, removal, replacement, resize and raw/external mutable negatives. Reused numeric registration, escaped view, stale/foreign writer, wrong Queue, unregistered source, queued replacement and same-geometry new content must not yield false equality. Preserve real ordinary producer behavior.
- Initialization, ordered successor before completion, cancellation before actual submission, wrong-Queue/raw export, uncertain submission, delayed completion, retirement and pressure. Prove original-command identity, no false publication/reclaim, bounded actual CPU/GPU charges and optional decline preserving ordinary admission across targets.

Exercise the real ordinary execution path with controlled conditions selecting local and ordinary graphs. A private test oracle may construct the ordinary full reference; no hidden production switch. Reuse valid previous material/path/optical evidence; run focused affected boundary and original actual consumer scenario.

### 11.2 Performance and representative result

In a real mounted ordinary application with small changing foreground and large stable real GPU-produced images, establish that unaffected destinations are not sampled/recomposited by local repair and unchanged producers do not rerun. Observe representative actual high-DPR large backing, natural active cadence, stable holds, interacting/changing producer frames, route/resize/hover transitions. Include a small text/data update workload. Preserve exact output and input behavior.

Report actual dirty union/rectangle count, full target area, ordered draw ranges/scissors, seed/repair/terminal passes and copies, actual allocated/resident/uncertain bytes, upload/submission/completion counts/timings, CPU comparison/preparation cost, supported GPU timing/activity and properly isolated power where available. Distinguish Queue calls, GPU execution, browser compositor and physical scanout. Compare equivalent geometry, animation duty/cadence and source activity, with bounded workloads and background controls. The complete presentation transfer can remain dominant. Do not infer percentage energy savings from nominal pixels, pass counts or aggregate utilization.

Closure requires exact parity, bounded lawful custody, stable allocations after warm-up, no full-suffix composition outside D, preserved normal interaction/producer refresh/optics, and material measured reduction of avoidable composition work on the original workload. Report a residual presentation bottleneck or source-publication gap at its real owner boundary. This architecture is not evidence that a thermal or hidden-tab anomaly was reproduced or solved.

## 12. Permanent prohibitions

**FORBID-403-STALE:** No inferred equality from stable resource IDs, prior present, widget dirtiness or caller revisions.
**FORBID-403-OVERPAINT:** No drawing new translucent content over old final pixels without reconstructing the lower-order seed; no omission of unchanged intersecting higher-order draws.
**FORBID-403-FEEDBACK:** No sampling a destination being written, prior swapchain contents, stale optical input or incorrectly truncated effect domain.
**FORBID-403-AUTHORITY:** No new semantic owner, scene/cache reader after Build, phase restart, participant access to R, app-specific route or frame scheduling by damage.
**FORBID-403-CUSTODY:** No untracked source writer, false original-command settlement, same-Queue ordering inferred from CPU epochs, unbounded quarantine workaround or early reclamation.
**FORBID-403-CLAIMS:** No implementation, backend, physical cadence, performance, thermal, release or application-acceptance claim based only on this adopted text.
