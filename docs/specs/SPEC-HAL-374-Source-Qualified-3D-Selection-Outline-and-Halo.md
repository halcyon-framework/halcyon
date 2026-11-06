# SPEC-HAL-374: Source-Qualified 3D Selection Outline and Halo

**Author:** JC; product direction recorded by PRIMARY Daedalus on 2026-11-05.
**Status:** Adopted / Active / Binding [first Outline profile S1 technical contract only].
**Authority:** PRIMARY Daedalus's attributed 2026-11-06 selections and adoption in §8, under JC's retained constitutional/product veto. Historical §5 findings do not override the selected contract. Executed source/GPU/native conformance and physical visual acceptance remain separate.
**Implementation:** the specific capability described here is NOT established as implemented. Reused primitives retain only their own verified scope.
**Owner:** existing Halcyon 3D Viewport/PBR/raster and current source/target render owners; consumer owns selection semantics.
**Governing foundation:** SPEC-HAL-002 Constitution and SPEC-HAL-002A amendment law; canonical Work Doctrine, adopted SPEC-HAL-309. HAL021, HAL355, HAL357, HAL358, HAL359, HAL370 and actual R024/R025/R027/R028 apply within their accepted scopes.
**Constitutional amendment:** none selected.

## Pre-Flight

- Objective: qualify the first selected-object Outline profile against current source and identify the exact remaining PRIMARY decisions before adoption and implementation.
- Standing objective: deliver excellent source-faithful native Halcyon/Fabiana presentation, without a disconnected visual demo, parallel runtime or inferred product semantics.
- Current role and delegation: JC owns product intent and final visual acceptance; PRIMARY Daedalus chooses technical architecture within the active delegation; sole Halcyon Actual implements only after a separately accepted technical contract.
- Continuation disposition: §8 closes the previously reserved decisions and records the coordinated HAL355/R027/HAL370 S1 adoption. The same PRIMARY mandate authorizes one subsequent bounded S2 after this law gate; implementation and actual proof must not be inferred from adoption. HAL372 and HAL381 retain their accepted behavior.
- Mandatory reading: current canonical Work Doctrine and Halcyon AGENTS/PRE-FLIGHT/ENGINEERING/PROJECT-ENTRY, full HAL002/002A, adopted HAL309, source-relevant existing authorities and advisory DESIGN-INTELLIGENCE.
- Governing status: HAL002/002A remain superior; only this named first Outline S1 is adopted. Adjacent Drafts remain inactive.
- Authority change: the exact private source-bound Outline extension in §8 and its coordinated parent clauses, without source-math, canonical MRT4, Device-feature or constitutional changes.
- Target owner and verified existing boundary: HAL358 is Adopted/Binding for analytic screen-space 2D LuminousContour, not a 3D object silhouette. HAL357 §12 excludes generic picking/selection. HAL372 owns whole-source Object Reveal; HAL381 owns its named loading presentation. Neither supplies selected-occurrence membership or an Outline evaluator.
- Owned mechanism/files: this Markdown SPEC only. No existing authority, code, tests, assets, consumer state or unrelated document changes.
- Reuse and dependencies: existing HAL355 Context/source/target, R-series geometry/material/depth, and registered immutable-front ownership. The first Outline is static and creates no animation demand. Section8 selects the mechanism; adoption alone proves no runtime execution.
- Named invariants: INV-374-SOURCE current source/group membership must be exact. INV-374-DEPTH visible/hidden silhouette uses real depth. INV-374-PBR original materials, depth and normal/shadow paths remain unchanged. INV-374-INPUT canonical picking/focus/capture preserved. INV-374-LIFETIME correct source/current-front/target/cancellation. INV-374-BOUNDED finite GPU costs and frame time.
- Forbidden behavior: FORBID-374-2D-IMAGE-EDGE-AS-OBJECT; FORBID-374-ORDINAL-AS-PART; FORBID-374-POSTIMAGE-FADE; FORBID-374-SELECT-IN-RENDERER; FORBID-374-DEPTH-LIE; FORBID-374-R028-DERIVATIVE-DRIFT; FORBID-374-UNBOUNDED-BLUR.
- External boundary: Fabiana remains sole owner of product identity, real physical components, source facts, configuration and domain semantic state. Halcyon owns qualified visual execution and its existing input, text, layout, GPU and target mechanisms.
- Verification here: source/draft-classification, exact file and reference checks; no code, Cargo, backend, native or physical visual proof follows.
- Future test placement: actual nearest engine source tests and existing canonical native owner, as determined during S1 by source inspection.
- Output boundary: the exact selected first profile and coordinated technical S1; actual implementation and executed proof remain explicit later stages.
- Release effect: S1 law recording changes no binary or public API by itself; S2 follows the repository's actual additive-API release policy.
- External/destructive effects: NONE.
- Out of scope: halo blur, pulse, picking/semantic selection, source import, Fabiana changes, R024/R026 shading changes, HAL381 redesign and physical JC acceptance inferred from technical tests.

## 1. User-visible capability

A source-qualified selected 3D object receives a crisp, stable external silhouette outline. The PRIMARY-selected first profile is static, visible-only, 2.0 **physical** pixels wide, display-linear RGB `(0.24,0.62,0.84)`, opacity1 on the stroke with actual subpixel edge antialiasing. Width does not scale with DPR. Halo blur, flash and pulse are excluded from this first delivery. Real occlusion and camera orbit affect the boundary; hidden geometry must not show through an occluder. Selecting a different object or replacing the source removes the stale effect immediately. Original PBR pixels inside and outside the qualified outer stroke remain unchanged. No selection uses the original canonical path with bit-identical output/behavior and no mandatory extra Image.

## 2. Existing reality and absence

HAL358's adopted scope is 2D paint/analytic shapes (`SPEC-HAL-358`, lines25–39). HAL357 §12 explicitly excludes generic picking/selection and semantic selection authority (lines1029–1054). Current HAL372 and HAL381 are distinct implemented capabilities; their existence does not establish selected-object Outline. Section5 records the current PBR membership/depth/front seams rather than treating neighboring effects as this feature.

A working neighboring primitive, an old draft, a rendered mockup, a shader compilation result, and an interactive application are different claims. None implies that this distinct feature is implemented.

## 3. Source and effect ownership

The consumer supplies already-authorized selection and explicit membership in actual admitted PBR occurrences; a HAL-owned standalone fixture can supply its own original association. Fabiana alone owns its product/physical-component semantics. HAL validates membership, source, snapshot/model, Context, viewport, target and real GPU lifetime before visual emphasis. A geometry resource reused at two placements is not by itself a selected occurrence. Packet ordinal, geometry name, proximity and GPU picking must never create product-part identity. Effect visibility is not a semantic select/deselect event.

**INV:** INV-374-SOURCE current source/group membership must be exact. INV-374-DEPTH visible/hidden silhouette uses real depth. INV-374-PBR original materials, depth and normal/shadow paths remain unchanged. INV-374-INPUT canonical picking/focus/capture preserved. INV-374-LIFETIME correct source/current-front/target/cancellation. INV-374-BOUNDED finite GPU costs and frame time.

The visual result never modifies canonical product meaning, source geometry, normal/material claims, focus, capture or semantic selection. No timing authority outside HAL021 and no cross-phase mutation or opaque global state.

## 4. Explicit refusals and prohibited shortcuts

FORBID-374-2D-IMAGE-EDGE-AS-OBJECT; FORBID-374-ORDINAL-AS-PART; FORBID-374-POSTIMAGE-FADE; FORBID-374-SELECT-IN-RENDERER; FORBID-374-DEPTH-LIE; FORBID-374-R028-DERIVATIVE-DRIFT; FORBID-374-UNBOUNDED-BLUR.

An incomplete, stale or unsupported extra effect must be refused at its actual owner without corrupting current source/target, semantic revision or existing compatible last-good front. The source, GPU, presentation and consumer-fact authorities remain separate.

## 5. Historical first-profile source qualification — 2026-11-06

PRIMARY initially selected §1's visual profile while the mechanism remained Draft. The following four rows preserve that earlier read-only source audit. Their OPEN dispositions and requests for decisions are HISTORICAL ONLY and are superseded by the selected binding §8; no source/GPU/native implementation PASS was established by that audit.

### 5.1 Four-row boundary sheet

| Row | Verified present source and fixed contract | Mechanical disposition for PRIMARY |
|---|---|---|
| **A — selected membership / currentness** | `material_api.rs:1147–1193,1196–1236,1333–1405` exposes typed geometry/material packets, opaque snapshot/model/scene Arcs, actual identity checks and complete admission. `snapshot.rs:99–149,172–176,219–238,259–291` retains real geometry/material leases and one placement per packet. These inspected public types expose no HAL-issued selected-occurrence/group token. The caller must explicitly identify its selected occurrence set; HAL must bind it to the exact admitted scene/snapshot/model and actual Context resource generations. Neither stable ordinal nor a reusable geometry handle proves semantic membership. Wrong/retired/foreign membership refuses without changing the ordinary scene. | **Source seam CLOSED; request ABI OPEN.** One narrow typed, source-bound membership admission/request boundary is required. PRIMARY must select how caller-authored membership is supplied and sealed, including repeated geometry at distinct placements and a group spanning several packets. No API spelling, new semantic ID domain or inference is selected here. |
| **B — visible winner / depth / composition** | `hdr.rs:22–55` defines exactly four R32Float planes, not a member-ID plane. `hdr.rs:675–685` creates Depth32Float with RENDER_ATTACHMENT only. `raster.rs:157–182,2905–2994` clears depth0, uses strict Greater and renders the retained full draw list into those four planes. The depth attachment exists inside the scene callback (`hdr.rs:798–840`); no selected-mask pass or immutable scene/depth lease is exposed by that callback. `HdrOutput3D::pin_front` (`hdr.rs:770–793`) pins the canonical final through its pass, not `HdrWork3D`'s separate scene/depth (`hdr.rs:503–512`). A registered final Image or color-front pin is therefore insufficient depth/winner custody. | **Existing ownership CLOSED; mask/depth ABI and pass selection OPEN.** The minimum additive private boundary must produce selected **depth-winning** sample membership tied to the exact complete frame, retain any depth/geometry inputs until its reads finish, and present only an eligible result. No fifth canonical MRT is admitted. Read-only depth reuse requires a new qualified pass/lease; equal-depth acceptance alone does not encode the winning member. See §5.2. |
| **C — 2px edge / AA / paint** | Section1 fixes outer width2.0 at the actual target's physical pixel scale, color, static behavior and visible-only scope. Current R027 Coverage records covered/uncovered samples, not continuous silhouette position or distance. A dilated visible mask alone does not prove that an expanded stroke avoids a foreground occluder. Binary N1 samples alone do not specify the geometric subpixel edge needed for the requested AA. HAL381's CanonicalOverNeutral changes the entire viewport to its neutral opaque presentation; it cannot stand in for an Outline that preserves ordinary PBR elsewhere. | **Product values CLOSED; evaluator/AA/presentation ABI OPEN.** PRIMARY must select the boundary representation, 2px distance/coverage rule, foreground rejection at expanded stroke pixels, and exact final-alpha/single-clip composition. Canonical F remains unchanged with alpha k/N. The private presentation must equal F wherever outline coverage is0; it must not independently apply inherited clipping twice or replace transparent background with HAL381's neutral B. No geometry extrusion, mask-distance algorithm, filter or private format is chosen by Actual. |
| **D — finite lifetime / error / proof** | R027 §8 (`lines327–348`) charges `P*(20*N+16)` for the ordinary scene/depth/final pair, actual objects and all retained generations. `context.rs:81–82` supplies current single536870912 and aggregate1073741824 attachment-byte caps. New effect costs belong to the same viewport and aggregate, with genuine sharing counted once and old/current/pending/in-flight/retiring overlap retained. Static Outline needs no Timeline, timer, worker or continuous redraw. Source/request/mount/view/target/N/physical-size/front-generation mismatch removes eligibility immediately; effect refusal preserves only lawful ordinary/compatible last-good output. | **Owner and refusal law CLOSED; concrete cost depends on B/C.** For added per-sample mask/depth/auxiliary byte widths `b_m,b_d,b_a` and single-sample presentation width `b_o`, extra payload is `Q(P,N)=P*(N*(b_m+b_d+b_a)+b_o)`. N1: `P*(b_m+b_d+b_a+b_o)`; N4: `P*(4*(b_m+b_d+b_a)+b_o)`. Sum every actual allocation/variant if more than one, plus aligned uniforms/buffers/uploads, source membership, pipelines/views/bindings and all overlapping leases. Reused canonical depth adds no second physical allocation but keeps its full actual charge alive. Unknown widths/pass count cannot be declared zero or a complete byte quota. |

### 5.2 Exact depth obstruction and minimum private owner extension

The stored reverse-Z value is not member identity. With strict Greater, a second fragment at the same stored depth can lose the canonical draw yet pass an Equal/GreaterEqual selected-only re-render; such a pass can mark a losing selected member. HAL355 §8.5 (`lines782–784`) calls coplanar depth ties undefined content, so this finding does not create a new tie-repair requirement. A future selected path must either prove matching winners in its supported domain or explicitly qualify/refuse ambiguity; it cannot silently call depth equality winner telemetry. Likewise, rendering only selected geometry with depth writes enabled cannot reconstruct the unselected full-scene visibility.

The narrow additive contract required for B is **one viewport-owned private selected-membership/depth evaluation and presentation lifetime**, bound to the actual current canonical frame. It must preserve original culling, geometry placements, Mask/discard, R028 derivative-valid evaluation, N1/N4 sample semantics and any actually admitted Object112/Object128 reveal state. A scene Arc alone does not capture a different view or a later reveal progress. Any replay of full geometry would need original draw/coverage equivalence and bounded duplicate work; any reuse of original depth needs real read/write exclusion for that exact generation. Neither execution mapping is selected in this Draft. Source inspection establishes an extension seam, not Device validation or a working private pass.

### 5.3 Required parent adoption and remaining decisions

- **HAL355 §§8.5/9.3 and target/publication/resource owners:** retain opaque/Mask material rules and original fragment wrapper. Explicitly admit only HAL374's chosen private membership/depth pass, selected-stroke presentation, source/frame pin and queue-safe lifetime. The named HAL381 exception in §17.2 (`lines1919–1928`) is restricted to loading presence and grants no Outline ABI.
- **R027 §§6.1–6.3/8/10:** retain the closed four-plane scene, same-sample tone, canonical F alpha k/N, existing final pair and finite caps. Any additional mask/read-only depth ownership, derived presentation alpha/output and front pin must be separately typed and charged; never repurpose RGB or Coverage as an ID. R027 §6.4 (`lines227–234`) admits HAL381 only and cannot authorize this new effect implicitly.
- **HAL370 profile/ABI boundary:** §8.1 (`lines364–371`) names HAL381's exact private layouts and eligibility. HAL374 needs its own exact selected ABI/profile keys and capability/accounting proof before implementation, without changing canonical PBR, generic Image or HAL381 keys. HAL357 §12 and HAL358's 2D authority grant neither semantic selection nor this private 3D path.

**Historical reserved decisions:** A's membership ingress, B's visibility representation, C's edge/AA/occlusion/composition and D's concrete budget were subsequently selected by PRIMARY in §8. Those decisions are no longer delegated to Actual or OPEN. Existing source APIs at the audit revision still do not establish their implementation.

### 5.4 Checked source capture

The original Draft beforeimage was SHA256 `310d0a1e11d543789a90a8847f8128fa1723518c7097f45d70b77cc291975bca`. Source coordinates above were checked against these live full-file SHA256 values; they are evidence captures, not frozen successor revisions or new authority:

| Source | SHA256 |
|---|---|
| `src/three_d/material_api.rs` | `ee11315c558428cc2b611d6aba5b9620a0777d9a37b1e19664d3e175ca1d4c21` |
| `src/three_d/snapshot.rs` | `61defc25d9621bbc1e4327ac5d38c3d200957d0de64d9615dfbf9ae180233fb2` |
| `src/three_d/raster.rs` | `5efbed343c58eb6e7295f401d214ae34183f5e2ad3e004e9d71ca93ce2452ef0` |
| `src/three_d/hdr.rs` | `d978e18ab2dca33d0d3a6c91687f12b2c69b6eb9a3dc9ad8ad506275ef3b5659` |
| HAL355 | `2b575b03a5c86501326b7f551c37ccc04070a3d3aba35bccae5ab55c9ee55708` |
| R027 | `e97afb7835f50cbd108f16901aa152610521e22c6b37be8c56f27c613de0893f` |
| HAL370, including preserved foreign work | `e926e36424f79de21cbc92c8b3c368b0a144f88847c062319a3d06e2a53579f9` |

## 6. Required independent conformance after future adoption

The authorized coherent S2 must integrate §8's membership, full replay, projected edges and exclusive presentation through existing owners. Use a real HAL-owned original two-object PBR scene with explicit A/B membership, an unrelated foreground occluder, two occurrences sharing an actual geometry lease at distinct placements, A→B→None, camera orbit/zoom,800×600 resize and source replacement at N1/N4. Prove winner association and hidden-boundary rejection,2 physical-pixel width and the selected analytic AA oracle, rounded UI clipping over a nontrivial background, unchanged original material/shadow/normal pixels away from stroke, and bit-identical no-selection output. Test wrong/retired Context/member/source, stale/front/target/sample completion, Device failure, oversized/overlap refusal and queue-safe pin retirement. HAL372 and HAL381 must not leak an incompatible mask or front.

Nearest existing source owners are `src/tests/three_d_snapshot.rs`, `src/tests/three_d_viewport.rs`, `src/tests/three_d_raster.rs` and relevant private `hdr.rs`/raster owner tests; the canonical native owner is `tests/app_frame_realization_native.rs`. Future `hal374_` tests must be real nonzero source/GPU tests of the adopted mechanism, followed by an actual stable native App sample with existing input. These are future placements/gates, not presently materialized tests or PASS receipts. No Cargo/GPU/native verification is warranted by this documentary edit.

Backend output, native App behavior, physical user input and JC visual acceptance are separate proof obligations. A text-only S1 or passing headless test is not a completed visual effect.

## 7. Boundary with adjacent work

No new generic picking/selection system. This does not amend HAL358, implement HAL372 Reveal, infer physical part boundaries, or activate any Draft related to appearance.

**Historical provenance:** original product-intent Draft2026-11-05; source-closure Draft2026-11-06. Current technical adoption is attributed in §8. It does not retrospectively turn those Drafts into implementation or visual acceptance.

## 8. Attributed first Outline S1 adoption — 2026-11-06

Independent architectural review under JC's delegated technical authority and retained constitutional/product/visual veto selects and adopts ONLY this first profile through `HAL374-FIRST-REAL-OUTLINE-OWNER-SELECTED-S1-TO-S2-01` and its in-unit `HAL374-B-N4-FLOAT-EXACT-TAG-OWNER-CORRECTION-01`. A/B/C/D below are CLOSED technical choices, not executor-selected alternatives. HAL355 §17.3, R027 §6.5 and HAL370 §8.2 admit only the coordinated private extension. No Constitution, canonical material/normal/geometry proof, source lighting/shadow, picking, ordinary Image ABI or Device feature is changed. S1 adoption, S2 engineering, S3 supported backend/domain qualification and physical JC acceptance are separate.

### 8.1 A — explicit scene-bound occurrence selection

`Context3D::admit_pbr_outline_selection(&PbrScene3D, &[u32])` returns an opaque immutable `PbrOutlineSelection3D` through existing typed source errors. Inputs are a finite nonempty unique set of CURRENT packet OCCURRENCE slots in the exact already admitted scene's snapshot/model Arc pair, not stable ordinals or geometry/material identities. Check actual indices, packet kind, independently admitted placements, real geometry/material resource leases, Context identity/generations and source revision before accepting custody; multiple slots form one selected group. Reused geometry at different placements is distinct membership. The consumer alone maps semantic/product selection to these slots.

`Viewport3D::request_pbr_outline(Option<PbrOutlineSelection3D>)` validates the same actual requested source and returns an opaque `PbrOutlineRequest3D` for selected eligibility (or no token when explicitly cleared), through existing typed source errors. The same viewport owner captures current source/request/view/mount/target/N/physical-size/front epoch before GPU publication; a token cannot rebind stale content. Equivalent selection is idempotent. None bypasses all effect work and shows ORIGINAL F, not a manufactured zero-overlay Image. Source replacement or invalid membership immediately revokes old eligibility; no global selection registry, scene writer or inference is admitted. Exact Rust receiver/result syntax and error layout do not supply alternate authority.

### 8.2 B — private complete opaque replay and exact float tags

In the SAME existing encoder and same qualified frame as actual canonical PBR geometry, replay the COMPLETE admitted opaque PBR draw list in original order with identical source positions, placements, view, culling, clip, sample count and strict reverse-Z Greater/clear0. Use a separate PRIVATE `R32Float[N]` winner-tag texture, RENDER_ATTACHMENT|TEXTURE_BINDING, and separate PRIVATE `Depth32Float[N]` attachment, both exact W/H/N. No fifth canonical MRT, canonical lighting/color/depth rewrite or equality-only selected replay is admitted. Per-packet fragment output is constant exact f32(packet_slot+1), no blend, clear0.0; never interpolate, filter, tone or convert the tag through half-float.

Decode only integer-position, matching-sample textureLoad. Zero means uncovered; nonzero must be finite positive integral, in1..packet_count and exactly equal to f32(u32(value)), with no epsilon, rounding recovery or nearest-ID guess. Refuse the effect on invalid tag/alias/generation/capability. Binary32 exactly represents all integers0..16777216. Reject Outline when actual packet_count exceeds16777216; this adds no global ordinary-PBR cap. Current configured default100000 packets is inside that range. All depth contributors, including unselected occluders, must be certified PBR OPAQUE. Mask, legacy, partial reveal/other derivative-discard state without certified replay parity refuses Outline alone, never omits the occluder or refuses valid ordinary PBR. Exact coplanar ties retain HAL355's undefined-content boundary; source/backend no-tie winner parity must be qualified.

The former R32Uint[N] choice is SUPERSEDED ONLY by this R32Float choice: actual empty-feature Metal Device rejected N4 R32Uint before allocation. The corrected isolated Metal witness rendered two distinct exact tags1/100000 plus zero, proved a later farther tag2 never won, and loaded actual mixed N4 boundary samples with no validation error at N1/N4. This is format/depth/sample feasibility, not a qualified original PBR vertical or physical display claim. No adapter-specific Device feature is requested.

### 8.3 C — true projected edges, visibility, analytic outer stroke and output

For EACH selected original source-qualified triangle at its actual checked placement/view, project and clip its three TRUE source edges into physical-screen segments. Expand each valid segment to one finite two-triangle stroke quad confined to distance<=2 physical pixels, with source-consistent interpolated reverse-Z depth. Reject nonfinite/degenerate/uncertifiable near-plane or lowering cases; never invent an AABB, vertex normal, position/depth bias or fallback geometry. Private edge raster tests Greater against the private full replay depth with writes OFF. Require a <=2px bounded neighboring sample won by the SAME exact packet slot; suppress EVERY destination sample already won by ANY selected member. Wholly hidden meshes and foreground occluders must not emit X-ray strokes; internal selected-union triangle seams must not be drawn. Unproved per-sample cases refuse the effect.

At actual fragment/sample position use continuous Euclidean segment distance d: `a=1-smoothstep(1,2,d)`, with h=clamp(d-1,0,1) and smoothstep=h*h*(3-2*h). Outer visibility masking yields opaque coverage for d<=1, feathered1..2 and zero beyond2. No binary N1 mask is called analytic AA. Overlap is MAX coverage, never additive. The PRIVATE `Rgba16Float[N]` stroke plane clears0 and stores `(.24,.62,.84)*a,a` only for qualified source/depth-visible outer samples. Original canonical RGB/material/normal/shadow and alpha remain unchanged.

One separate source/target-qualified PRIVATE `Rgba16Float[1]` output reads real post-drain registered, generation-content-pinned immutable canonical premultiplied FP16 F. Average matching stroke samples to S, then write `C.rgb=S.rgb+(1-S.a)*F.rgb`, `C.a=S.a+(1-S.a)*F.a`. When no stroke is eligible at a pixel, copy F's exact half values; None selection bypasses this target entirely. This is display-space stroke OVER resolved F, not tone/sample-before-average equivalence. Paint only ONE exclusive viewport output under inherited rounded clipping ONCE, with no second Image, neutral background rectangle, HAL381 CanonicalOverNeutral or generic Image shader change. The private C is not a canonical PBR Committed source/front. Retire incompatible output rather than relabel it.

### 8.4 D — finite source/target custody and actual costs

Extra minimum payload is4PN float tags +4PN private depth +8PN stroke +8P private output = `Q(P,N)=P*(16*N+8)`: N1=24P; N4=72P. At2048x1024,N4 this is150994944 bytes EXTRA; canonical R027 minimum201326592 gives352321536 before the separate Direct pool54525952 and actual remaining objects. Count P physical viewport pixels, not4P. Before work charge actual CPU source/selection/view transformations, expanded edge buffers and staging, uniform alignment, shaders/pipelines/views/bindings, bounded replay/neighbor/compose work and all overlapping current/pending/old/in-flight/retiring generations. Actual edge packing/vertex count and costs must be proved before allocation, not guessed from this texture minimum.

Use the SAME existing single-view536870912 and aggregate1073741824 caps, no increase, extra per-view cap, feature demand, N4 downgrade, hidden target, timer, worker or global effect manager. Original full source/view/scene and F pin, private winner/depth/stroke/output and associated resource generations remain queue-safe for every dependent read. Shared physical allocations count once while their real charges remain live. Exposure/re-tone, selection A→B→None, source replacement, resize, inactive/unmount, wrong target/sample and Device failure revoke incompatible eligibility. Typed source/capacity/capability refusal removes Outline only; independently lawful original current/compatible last-good PBR remains available.

### 8.5 Execution gate and acceptance

The exact source beforeimage and current parent bytes were checked before this coordinated adoption. The R32Float feasibility gate passed on actual Apple M4 Max Metal Features::empty at N1/N4. This records no production Outline PASS. PRIMARY expressly authorizes ONE following substantial S2 only under these exact adopted clauses; a literal new source/Device/parent conflict stops that change and returns its smallest evidence, without selecting alternatives. Section6's real original multi-object GPU/native fixture, exact source/front tuple, edge/occlusion/AA/alpha/clip oracles, same-scene no-selection identity, original HAL381/HAL372 regressions, finite failure/retirement proof and stable keyboard-driven native example are mandatory. Actual input/scanout and JC physical appearance acceptance may be claimed only when observed. No unrelated effect work is authorized.
