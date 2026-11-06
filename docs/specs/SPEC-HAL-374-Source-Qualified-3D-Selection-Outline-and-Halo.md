# SPEC-HAL-374: Source-Qualified 3D Selection Outline and Halo

**Author:** JC; product direction recorded by PRIMARY Daedalus on 2026-11-05.
**Status:** DRAFT / INACTIVE / NOT BINDING.
**Authority:** PRIMARY-selected first visual profile and source-qualified S1 findings in §5; unresolved technical selections remain explicitly OPEN. No binding adoption, source implementation, new API, renderer admission or shader ABI is authorized by this Draft.
**Implementation:** the specific capability described here is NOT established as implemented. Reused primitives retain only their own verified scope.
**Owner:** existing Halcyon 3D Viewport/PBR/raster and current source/target render owners; consumer owns selection semantics.
**Governing foundation:** SPEC-HAL-002 Constitution and SPEC-HAL-002A amendment law; canonical Work Doctrine, adopted SPEC-HAL-309. HAL021, HAL355, HAL357, HAL358, HAL359, HAL370 and actual R024/R025/R027/R028 apply within their accepted scopes.
**Constitutional amendment:** none selected.

## Pre-Flight

- Objective: qualify the first selected-object Outline profile against current source and identify the exact remaining PRIMARY decisions before adoption and implementation.
- Standing objective: deliver excellent source-faithful native Halcyon/Fabiana presentation, without a disconnected visual demo, parallel runtime or inferred product semantics.
- Current role and delegation: JC owns product intent and final visual acceptance; PRIMARY Daedalus chooses technical architecture within the active delegation; sole Halcyon Actual implements only after a separately accepted technical contract.
- Continuation disposition: this file remains Draft. PRIMARY closes the specific mechanical decisions in §5, independently adopts S1 and separately authorizes S2. Existing HAL372 Object Reveal and HAL381 Loading Presence remain supported under their own accepted contracts.
- Mandatory reading: current canonical Work Doctrine and Halcyon AGENTS/PRE-FLIGHT/ENGINEERING/PROJECT-ENTRY, full HAL002/002A, adopted HAL309, source-relevant existing authorities and advisory DESIGN-INTELLIGENCE.
- Governing status: Constitution is superior, HAL309 adopted, this document inactive. Every cited Draft/Proposed/Design remains at its original status.
- Authority change: NONE. No production edit, new feature flag, render resource allocation or new user behavior is granted.
- Target owner and verified existing boundary: HAL358 is Adopted/Binding for analytic screen-space 2D LuminousContour, not a 3D object silhouette. HAL357 §12 excludes generic picking/selection. HAL372 owns whole-source Object Reveal; HAL381 owns its named loading presentation. Neither supplies selected-occurrence membership or an Outline evaluator.
- Owned mechanism/files: this Markdown SPEC only. No existing authority, code, tests, assets, consumer state or unrelated document changes.
- Reuse and dependencies: existing HAL355 Context/source/target, R-series geometry/material/depth, and registered immutable-front ownership. The first Outline is static and creates no animation demand. No new runtime mechanism is activated by this Draft.
- Named invariants: INV-374-SOURCE current source/group membership must be exact. INV-374-DEPTH visible/hidden silhouette uses real depth. INV-374-PBR original materials, depth and normal/shadow paths remain unchanged. INV-374-INPUT canonical picking/focus/capture preserved. INV-374-LIFETIME correct source/current-front/target/cancellation. INV-374-BOUNDED finite GPU costs and frame time.
- Forbidden behavior: FORBID-374-2D-IMAGE-EDGE-AS-OBJECT; FORBID-374-ORDINAL-AS-PART; FORBID-374-POSTIMAGE-FADE; FORBID-374-SELECT-IN-RENDERER; FORBID-374-DEPTH-LIE; FORBID-374-R028-DERIVATIVE-DRIFT; FORBID-374-UNBOUNDED-BLUR.
- External boundary: Fabiana remains sole owner of product identity, real physical components, source facts, configuration and domain semantic state. Halcyon owns qualified visual execution and its existing input, text, layout, GPU and target mechanisms.
- Verification here: source/draft-classification, exact file and reference checks; no code, Cargo, backend, native or physical visual proof follows.
- Future test placement: actual nearest engine source tests and existing canonical native owner, as determined during S1 by source inspection.
- Output boundary: the fixed first profile, four-row source findings, minimum required owner extension and exact OPEN mechanism decisions; no claimed complete executable ABI or implementation.
- Release effect: N/A, inactive documentation only.
- External/destructive effects: NONE.
- Out of scope: halo blur, pulse, picking/semantic selection, source import, Fabiana changes, R024/R026 shading changes, HAL381 redesign, runtime engineering and physical visual acceptance.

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

## 5. First-profile source qualification — 2026-11-06 S1 candidate

PRIMARY Daedalus selected §1's product profile in `HAL374-FIRST-REAL-SELECTED-OBJECT-OUTLINE-S1-SOURCE-CLOSURE-01`. The previous blanket “all OPEN” applied to the historical 2026-11-05 product-intent record. The visual profile is now selected; the source findings below are verified by read-only inspection. This remains DRAFT / INACTIVE / NOT BINDING. No GPU/native execution occurred in this unit.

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

**Remaining PRIMARY decisions, before a binding-ready executable S1:** A's exact typed membership ingress; B's precise visibility pass, formats and scene/depth pin; C's exact physical edge/AA/occluder/composition rule. D's complete concrete byte/work witness follows those selections. Actual has not chosen an algorithm, ABI, fallback, tolerance or quota. No superior authority contradiction forbids a separately adopted narrow extension, but present binding law and inspected APIs do not already implement it. Mechanical closure is therefore OPEN, not an implementation authorization or an all-rows-CLOSED claim.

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

After PRIMARY closes §5 and separately adopts/authorizes S2, one coherent unit must integrate the selected membership, depth/mask, edge and exclusive presentation through existing owners. Use a real HAL-owned original two-object PBR scene with explicit A/B membership, an unrelated foreground occluder, A→B→None, camera orbit,800×600 resize and source replacement at N1/N4. Prove winner association and hidden-boundary rejection,2 physical-pixel width and declared subpixel AA oracle, rounded UI clipping over a nontrivial background, unchanged original material/shadow/normal pixels away from stroke, and bit-identical no-selection output. Test shared geometry at distinct placements, wrong/retired Context/member/source, stale/front/target/sample completion, Device failure, oversized/overlap refusal and queue-safe pin retirement. HAL372 reveal state and HAL381 presentation must not leak an incompatible mask or front.

Nearest existing source owners are `src/tests/three_d_snapshot.rs`, `src/tests/three_d_viewport.rs`, `src/tests/three_d_raster.rs` and relevant private `hdr.rs`/raster owner tests; the canonical native owner is `tests/app_frame_realization_native.rs`. Future `hal374_` tests must be real nonzero source/GPU tests of the adopted mechanism, followed by an actual stable native App sample with existing input. These are future placements/gates, not presently materialized tests or PASS receipts. No Cargo/GPU/native verification is warranted by this documentary edit.

Backend output, native App behavior, physical user input and JC visual acceptance are separate proof obligations. A text-only S1 or passing headless test is not a completed visual effect.

## 7. Boundary with adjacent work

No new generic picking/selection system. This does not amend HAL358, implement HAL372 Reveal, infer physical part boundaries, or activate any Draft related to appearance.

**Historical provenance:** the original product-intent Draft was recorded on 2026-11-05. **Current status, 2026-11-06:** DRAFT / INACTIVE / NOT BINDING; §5 records PRIMARY's first-profile selection and Actual's source findings, with remaining mechanism decisions explicitly OPEN. Future independent PRIMARY adoption and separate S2 authorization must preserve HAL002/002A and all unchanged parent/source laws.
