# External Custom-Render Image ID Lease — S1 Candidate

**Status: PROPOSED / INACTIVE / NON-BINDING.**
**Date:** 2026-11-11.
**Task:** HAL-295A-EXTERNAL-CUSTOM-IMAGE-ID-LEASE-PROPOSAL-S1-2026-11-11.
**Owner:** Halcyon Image/custom-render resource owner.
**Decision authority:** JC; independent technical review by the designated Halcyon and external application Primaries.
**Inspected source:** Halcyon `0.232.0-beta`, base `2e93b88739abc0faf632f15f9cfc1d4829c6b7d3`, with the current local owner changes identified below.

This document proposes one additive identity-admission contract for application and third-party HAL295 producers. It changes no adopted authority, executable source, tests, consumer, material, or runtime behavior. It is not an implemented API. JC's explicit admission and a separately authorized Halcyon S2 are required before implementation; external application integration remains a separate subsequent gate.

## 1. Pre-Flight

| Field | Qualification for this unit |
|---|---|
| 1. Objective | Specify a collision-free, renderer-owned Image ID lease for one admitted concrete producer mount and SurfaceId. Documentation only. |
| 2. Standing objective | Unblock the accepted external application selected-card procedural material at its actual HAL Image identity boundary, preserving native UI and renderer ownership. |
| 3. Roles | JC retains final authority; Primary selected this architecture; the sole Halcyon executor audits and records it without adoption or implementation. |
| 4. Continuation | Return this complete candidate for independent review and explicit JC admission. No S2 follows from writing it. |
| 5. Startup | Grip's complete current common doctrine and Halcyon PROJECT-ENTRY, full HAL002/002A, governing contracts, applicable PMs and current source were read; unchanged previously read authority was reused. |
| 6. Governing status | HAL002/002A supreme; HAL295A, HAL263A/B, HAL266A, HAL354, HAL359/360/361 adopted/binding; HAL040, HAL087 and HAL263 carry implemented authority; HAL081A/084/150 retain their declared controlling scopes. HAL363/364 and their scoped paired amendments remain Proposed/inactive. |
| 7. Authority delta | None now. Section 4 and the parent paragraph in section 5 are proposed literal normative additions only. |
| 8. Baseline | Current local source, including protected Plot S2, HAL131A/HAL154, App and renderer work; source fingerprints in section 3 qualify the inspected bytes. |
| 9. Owned path | This one new proposal. No adopted SPEC, Rust, test, manifest, lockfile, asset, other proposal or external application file is owned. |
| 10. Invariants | Exact renderer/device/Queue, admitted concrete mount and SurfaceId; one identity authority; authenticated mutations; registration generation; submit-before-publication; CPU/GPU custody through terminal retirement. |
| 11. Forbidden | Caller-guessed IDs, magic numeric ranges, hidden singleton, stale mount authorization, ID/view equality as proof, early publication, unauthenticated replacement/removal, premature resource release, silent device recovery. |
| 12. Reuse | GpuResources, CustomRenderAdmission, existing participant preparation, CustomRenderPass, Image registry/admission, SDF reservation exclusions and existing Queue/resource owners. |
| 13. Dependencies | HAL040/081A/084/087/150/263/263A/263B/266A/295/295A/354/359/360/361; no change to their unrelated ownership or behavior. |
| 14. Proof owners | Existing custom-render, image-admission, renderer/SDF reservation and native App tests named in section 7; no new fixture or test runs in this unit. |
| 15. Verification | Read current contracts/source, validate document links and fingerprints, read back the exact new document and review its closed scope. No executable verification is claimed. |
| 16. Completeness | Exact identity, admission, concurrency, mutation, publication, retirement, compatibility, failure and future proof requirements; one explicit JC decision. |
| 17. Release impact | None: an inactive proposal delivers no API, format, behavior or version change. |
| 18. Effects | One local document; no native execution, external action or consumer write. |
| 19. Excluded | Runtime implementation, shader design, product visual redesign, public renderer access, new SceneNode/RenderGraph pass, device recovery, Plot changes and external application integration. |

### Halcyon Pre-Flight

| Field | Qualification |
|---|---|
| Governing/read status | The authority above and [HAL309](../specs/SPEC-HAL-309-Documentation-System.md) govern the source-grounded, noncanonical proposal. |
| Widget policy | Existing explicitly admitted HAL295 WidgetTree participant only; no ordinary Widget or Button gains GPU authority. |
| Interaction | None. Existing input, focus, capture, layout, scrolling and virtualization remain with their owners. |
| FORBIDs | HAL002 phase separation; HAL295A renderer privacy, one Queue and publication ordering; HAL263B current registration; HAL266A current target; no generic Pending authority. |
| Existing mechanism | GpuResources clones share ingress; CustomRenderPass owns offscreen fronts; renderer owns the Image table and private SDF reservations. |
| Reinvention | One extension at those owners. No second registry, renderer, identity domain, scheduler or public shader system. |
| Demo compliance | No example changes. Future native proof uses an owned ordinary App window and preserves framework Escape ownership. |

## 2. Governing boundary and first proven gap

[HAL295A §3.2](../specs/SPEC-HAL-295A-Custom-Render-Pass-Authority-Reconciliation.md#32-admitted-offscreen-producer) admits public application/third-party participants, but explicitly makes CustomRenderAdmission an opt-in marker without GPU identity or lifetime authentication. [HAL295](../specs/SPEC-HAL-295-Custom-Render-Pass.md) supplies the raw-ID pass lifecycle. Neither currently supplies a public collision-free Image ID reservation for that participant.

The inspected gap is source-proven; **no actual runtime collision has been observed or reproduced by this unit**. The marker's opaque presentation number and the Image registry's u64 are different identities. Plot's local WidgetInternalId allocation is not a reservation of the renderer's Image namespace.

The extension is compatible with the existing isolated offscreen authority: it would allocate and protect CPU identity metadata at the existing renderer/Image owner, not admit renderer-private GPU work. HAL295A INV008 still controls writer submit, swap and registration; INV009 supplies baseline lifetime only. HAL263A's premultiplied-linear contract, HAL263B's current registration/revalidation, HAL266A's target preparation and HAL354's retained dependency rules remain controlling. The proposed ledger does not make an unregistered or obsolete Image sampleable. There is no conflict requiring a constitutional exception in the inspected scope.

PM000 requires evidence-backed pathology records. This unit records an admission gap, not an observed collision postmortem. Applicable active ownership/phase/custody prevention rules remain intact. [PM022](../specs/SPEC-PM-022-Procedural-Material-Generation-Eligibility-and-Lifetime-Conflation.md) is specifically **Proposed**, not authority to admit an external lease; HAL363/364 historical-image clauses are also inactive.

## 3. Current source evidence

Links identify actual current symbols; line coordinates are qualified by the fingerprints below, not by the base revision alone.

| Current owner/source | Verified fact and proposed boundary |
|---|---|
| [CustomRenderAdmission / presentation_binding](../../src/renderer/custom_render_pass.rs#L156), lines 156–218 | Opaque presentation identity is allocated separately. presentation_binding still accepts a raw texture_id. Neither reserves the Image namespace or authenticates a concrete mount/device. |
| [CustomRenderPass constructors](../../src/renderer/custom_render_pass.rs#L431), lines 431–575 | new/new_with_filter require caller u64; the published constructor queues its initial front. The new leased constructor must be additive and must not expose an unproduced initial front. |
| [Registration/removal/swap](../../src/renderer/custom_render_pass.rs#L605), lines 605–778 | Raw queue records carry ID/view or ID/retained textures; submit precedes swap. The lease branch needs private authorization and terminal custody through these same operations. |
| [Public ingress and GpuResources](../../src/renderer/wgpu_renderer.rs#L744), lines 744–853; [gpu_resources](../../src/renderer/wgpu_renderer.rs#L5128), lines 5128–5150 | GpuResources is cloneable; public pending Vec records have no lease proof. Its cloned shared owner is the allocation entry, not a public WgpuRenderer handle. Public Device/Queue fields cannot themselves authenticate that baseline. |
| [Image table mutation](../../src/renderer/wgpu_renderer.rs#L5336), lines 5336–5442; [unregister](../../src/renderer/wgpu_renderer.rs#L5645) | insert_image_entry replaces ordinary same-ID entries and revokes prior binding; existing protected SDF collisions assert. Raw registration/removal must gain a leased-ID guard, preserving unleased behavior. |
| [Drain](../../src/renderer/wgpu_renderer.rs#L5449), lines 5449–5635; [RGBA8 ingress](../../src/renderer/wgpu_renderer.rs#L992), lines 992–1045 | Removal, view and decoded-pixel paths must all share exclusions. The interval after taking work out of a queue and before registry commit must remain accounted for. |
| [Image admission mailbox](../../src/renderer/image_binding.rs#L291), lines 291–407 | A private Plot-front admission can carry a pending view outside pending_registrations. It is another registration intent to exclude/authenticate, not an allocator exception. Read-only binding requests confer no mutation authority. |
| [SDF reserve_sdf_texture](../../src/renderer/wgpu_renderer/sdf_image_reservation.rs#L435), lines 435–493 | The existing allocator is renderer-private and checks table, SDF reservations and three pending ingress forms. It is not a public external allocator. Its existing key/proof/producer remain private; external leased IDs must become an additional exclusion. |
| [App cutoff](../../src/core/app.rs#L3293), lines 3293–3302; [WidgetTree participant dispatch](../../src/core/widget_tree.rs#L1448), lines 1448–1499 | Final-layout target preparation is the existing owner boundary. WidgetTree knows the actual concrete mount. The current special mounted-Plot route supplies no generic external mount authentication. The proposed lane needs a narrow private handoff at this existing dispatch. |
| [ImageBinding](../../src/renderer/image_binding.rs#L70), lines 70–88; [renderer retirement](../../src/renderer/wgpu_renderer.rs#L1513), lines 1513–1572 | Binding evidence owns no GPU resource/lifetime. Renderer shutdown closes current ingress. A lease must independently track terminal CPU/GPU custody and reject further work after owner death. |

### Evidence fingerprints (SHA256)

| File | Exact inspected SHA256 |
|---|---|
| src/renderer/custom_render_pass.rs | `d2dcf74bc1d75324bce7ab3456800e877fbf5c6d4c7ed67a4cfe981d7091a815` |
| src/renderer/wgpu_renderer.rs | `d9309016ae297c100e2b20118b76da97eac1b743be6034523d85ef47467c5e9d` |
| src/renderer/wgpu_renderer/sdf_image_reservation.rs | `6d4fe789b0578d335dbf7432648a9cc01f7a91032273834e815d469bf8e35468` |
| src/renderer/image_binding.rs | `9fd846f6fbd20623b065c7627082358a96df076c9de860627546457cdc4eeb3f` |
| src/renderer/custom_render_prepare.rs | `132f98df1c7514b5e885b61e99ae90e2134bb25301193ccd7cfbcb07a17196e9` |
| src/core/widget_tree.rs | `e7f84e6cd8743d4bd999e2a3e4c750d70818efbca47777d58dc0890547cb8488` |
| src/core/app.rs | `9c43153b870b0cc711ec931849f4283107ca4467219df49f20fb7706ddf9125e` |
| HAL295A | `2bb1265960c20241982766dc56627801718caa6fa0c9daa2252d98091059667c` |
| HAL263B | `55173f5c59b531c77daaa3601dfd0c5bdd75e87e8ef89b2611b28207d44acccc` |

## 4. Proposed literal HAL295A addendum

**Pending integration location:** add §3.4 after current §3.3 and before §4, without changing §3.2, INV008/009, the Button-specific material contract or other adopted text. The following §3.4 body is proposed normative text; it has no present force.

### 3.4 External custom-render Image identity lease

#### INV-295A-EXT-ID-001 — Authority and typed reservation

An already admitted WidgetTree custom-render participant MAY obtain a `CustomRenderImageIdLease` only from the existing baseline renderer/Image resource owner through `GpuResources`. The public lease SHALL be non-Clone, non-Copy, non-constructible by consumers and movable into exactly one producing CustomRenderPass. One lease authenticates one numeric Image texture ID for one concrete admitted mount, presentation identity and SurfaceId on one baseline renderer/device/Queue. Per-SurfaceId leases SHALL be distinct. A different renderer instance sharing a Device, or a manually substituted Device/Queue field in a GpuResources clone, SHALL NOT authenticate the original lease.

The additive public allocation method SHALL be `GpuResources::reserve_custom_render_image_id(&self, admission: &CustomRenderAdmission, surface_id: SurfaceId) -> Result<CustomRenderImageIdLease, CustomRenderImageIdLeaseError>`. A read-only `CustomRenderImageIdLease::texture_id(&self) -> u64` MAY expose the number needed by ordinary Image painting; that number is not authorization. The lease grants neither a second participant nor additional Device/Queue access.

CustomRenderAdmission SHALL retain its existing marker-only meaning. At the existing post-layout/pre-Paint participant dispatch, the engine SHALL privately authenticate the current tree lifetime, logical TreeWidgetId, concrete mount, presentation identity, SurfaceId and renderer baseline, and hand that qualification to the same shared resource owner. No caller-created metrics, raw NodeId, presentation number or public mount token SHALL substitute. The private handoff SHALL use the existing App/WidgetTree preparation call chain; it adds no phase, global context, thread-local owner, traversal or scheduler. An allocation before this qualification SHALL refuse. Simultaneous reuse of one admission at different concrete mounts SHALL refuse; it SHALL NOT silently rebind an outstanding lease. Mount retirement or concrete replacement retires its authorization even if raw numeric identities recur.

The participant SHALL use current HAL266A engine-supplied target metrics. A new lease request for an inactive, zero-covered or unqualified target SHALL refuse without inventing a positive extent or creating GPU resources. Current active same-surface resize MAY retain the identity lease, but every produced content generation SHALL independently qualify its current physical extent and target snapshot. Surface change requires a distinct lease; the old lease retires under its original owner.

#### INV-295A-EXT-ID-002 — One collision-free namespace authority

The renderer SHALL maintain one coherent shared reservation ledger across its GpuResources clones and WgpuRenderer. The ledger is CPU identity/authorization metadata; ImageTextureEntry remains the sole GPU registration table. No hidden singleton, magic numeric range/high bit, UUID/hash guess, imported Plot counter or derived WidgetInternalId SHALL allocate external Image authority.

Reservation SHALL have one atomic owner linearization point: validate baseline and mount qualification; exclude every live Image registration, protected or reserved SDF identity, pending view registration, pending removal, pending RGBA8 admission, private pending registration intent and previously issued external ID; then mark the chosen ID leased before another allocator/mutator can claim it. Work taken out of a queue but not yet committed/cancelled remains an in-drain registration/removal intent in this same authority; draining SHALL NOT create a reservation gap. The private Plot-front mailbox path is included. Concurrent cloned-GpuResources reservations SHALL never return the same ID, even for different mounts or surfaces. A repeated request for the same live producer/surface SHALL refuse rather than create a second producing lease.

The existing SDF allocator SHALL exclude current and retired external leased IDs under the same identity authority. External allocation SHALL exclude SDF protected/reserved/live/pending IDs without changing SDF material admission, its private proof or its producer. An ordinary registration accepted before reservation takes precedence; the allocator skips its ID. An ordinary mutation arriving after reservation cannot take that ID.

Issued external IDs SHALL NOT be reused within the renderer lifetime. The owner SHALL use checked allocation progress and retained exclusion metadata, with typed exhaustion instead of wraparound. Retiring a lease releases its live authorization/resources only after INV-295A-EXT-ID-005; it does not make the numeric ID available again. Metadata, in-flight records and pending custody SHALL be accounted for under finite owner resource admission, with fallible capacity reservation before issuance or GPU allocation. Allocation/capacity failure SHALL issue no lease and preserve existing images; there SHALL be no unbounded pending history, eviction of protected exclusions or counter-reset fallback. S2 proof SHALL report actual record/retirement memory and its enforced capacity, not claim storage is free.

All identity mutation paths SHALL synchronize to this ledger. Where queue locks are required, their order SHALL be pending removals, pending views, pending RGBA8, pending admission-mailbox work, then the identity ledger, skipping unneeded locks. No path SHALL acquire an earlier lock while holding a later one; other custody locks SHALL not introduce a reverse edge. Registration intents entered through a private mailbox SHALL join the same ledger while queued and while draining. Ledger critical sections SHALL contain only bounded metadata work, not GPU allocation/submission/completion wait, callbacks or device polling. A reservation unable to obtain its immediate metadata/queue admission SHALL return typed Busy; it SHALL not block a UI phase on producer work or install a retry loop. Existing wake/normal application progress governs a later explicit attempt.

#### INV-295A-EXT-ID-003 — Authenticated mutation, including legacy paths

Every leased registration, replacement, resize and removal SHALL carry private unforgeable authorization tied to the exact lease instance, renderer baseline, owning presentation/mount, SurfaceId, operation and current content/registration generation. A bare presentation_id, equal u64, equal TextureView, unchanged concrete address or surviving logical widget ID SHALL NOT authenticate it. Private queued envelopes carry the proof; the existing public PendingImageRegistration/PendingImageUnregistration record shapes and raw queues remain source-compatible and SHALL NOT acquire a forgeable public proof field.

Raw view/texture registration, raw unregistration, decoded-RGBA8 ingress, direct table insertion, all pending drains and mailbox-carried front registration SHALL reject an unauthenticated mutation of an issued leased ID **before** taking protected pending ownership, replacing a table entry, revoking ImageBinding or releasing source textures. Preflight validation of a drain batch SHALL occur before destructive take/commit. A consumer can append a raw record to an existing public Vec without an enqueue-time check; that is not authentication, and the drain SHALL still refuse it before disturbing current images or legitimate queued custody. Rejected records SHALL not poison the shared lock/ledger or cause unrelated accepted images to disappear.

New controlled paths SHALL return a typed lease refusal. Existing fallible RGBA8 ingress SHALL return an additive typed protected-identity failure before accepting pixels/admission work. A legacy void-return mutator MAY instead raise a deterministic owner-invariant refusal for this protected collision, in both build profiles, with guards released before the refusal. For identities never issued as an external lease, legacy replacement, unregistration, filtering, drain order and result semantics SHALL remain unchanged. There is no blanket prohibition on ordinary same-ID replacement.

#### INV-295A-EXT-ID-004 — Leased pass and current publication

The additive public constructor SHALL be `CustomRenderPass::new_with_image_id_lease(lease: CustomRenderImageIdLease, gpu: GpuResources, rect: PhysicalRect) -> Result<CustomRenderPass, CustomRenderImageIdLeaseError>`. It consumes the lease, uses the existing default Nearest filtering and existing format, front/back allocation and offscreen encoding model, and validates exact baseline, owner/target and current physical rect before allocation. It SHALL allocate no textures on failed identity/target admission. A constructor failure SHALL leave retirement of the consumed reservation under the same owner, without exposing a usable raw ID or leaking its live custody.

Existing raw-u64 constructors, filtering variants and lifecycle entrypoints SHALL remain available with their unleased semantics. A leased receiver SHALL route its existing queue/register/swap/resize/destroy operations through the authenticated branch; returning a raw front-registration record SHALL not make that record proof. Existing fallible lifecycle methods unable to complete a leased operation SHALL report its typed lease refusal through an additive CustomRenderPassError lease-error variant, without changing existing raw-path success behavior. Existing void-return destruction signatures SHALL remain unchanged: a wrong-owner call refuses as an owner invariant before registry mutation, and the leased Drop/retirement handoff SHALL still retain the exact storage through unwinding rather than release a registered view. A valid destruction call transfers outstanding custody to deferred retirement; it does not certify immediate GPU completion. No migration of Plot or private SDF producers is required by this addendum.

The leased constructor SHALL NOT register or claim readiness for the unproduced initial front. All writes for a candidate front SHALL submit on the same baseline Queue and return before swap/publication, with the INV008 CPU happens-before handoff to registration. The renderer SHALL admit the exact submitted view and current registration generation before a participant can claim it as its published Image. Reservation, constructor success, pending entry, submitted job or presentation_binding alone is not Ready. Existing ImageBinding generation/availability remains the sampling evidence, distinct from the identity lease. No new image shader, alpha conversion, SceneNode, RenderGraph pass, Paint-side mutation or output policy is admitted.

The owner SHALL keep the lease through front/back swaps and current same-surface resize. It SHALL not write a sampled front, overwrite different content into a generation with live custody, or re-register the same ID over live assembled/compiled/sampling use. Reuse of an old back texture and same-ID replacement SHALL wait for that exact generation's terminal custody, without blocking UI or pretending completion. If unavailable, the current target follows existing eligibility/refusal rules; this addendum does not extend the Button-only or Plot-only Pending exceptions. Geometry, clipping, Z, text and retained output remain owned by ordinary Image/scene composition.

#### INV-295A-EXT-ID-005 — Retirement and terminal custody

The identity lease SHALL remain protected through pending registration/removal, front/back storage, retained/assembled/compiled CPU use, writer submissions and actual sampled GPU submissions. The resource owner SHALL acquire CPU custody for the exact leased registration generation before an assembled scene can depend on it, and retain it until that scene is terminally cancelled/retired or actually submitted. Actual composition submission SHALL transfer protection without a gap to GPU sampling custody on that same Queue. ImageBinding itself remains CPU-only evidence, not the storage lease; the custody association is private owner metadata, not a new public offscreen capability or GPU SceneNode field.

Writer custody is independent of sampling custody, including a submitted front that was never sampled. Exact queued mutations SHALL settle or be terminally cancelled before their authorization retires; a late/superseded envelope SHALL fail against its own lease and generation, never against an equal current number. No unregister, replacement or final resource drop is allowed while an earlier admitted CPU use could still submit or an already-submitted sampling/writer use lacks terminal resource custody. Registration can publish before GPU completion under INV008; retirement cannot claim completion from enqueue, present-called, elapsed time or UI unmount.

Retirement SHALL first prevent new production/publication and new dependent use, settle/cancel pending requests and existing CPU obligations, and obtain terminal evidence for every relevant writer/sampling submission. The exact registered view SHALL then be unregistered before the last resource keeping that view valid is dropped; deferred cleanup SHALL retain that resource throughout the handoff. Capacity for that handoff SHALL be reserved before admitting the resources/submissions it must protect, so Drop or terminal cleanup cannot require a new fallible allocation to keep sampled storage alive. Completion SHALL use the actual existing Queue/resource owner and completion observation, without synchronous UI wait, sleep, timeout-as-success, a second queue or a new scheduler. Completion retention SHALL not create a strong Queue/Device/ledger callback cycle. Producer Drop, mount removal and lease object Drop initiate/hand off retirement; none alone proves it finished. An unused reservation with no pending work or resources can settle immediately, while its issued number remains excluded.

Renderer/device retirement SHALL close lease issuance and reject further writes/publications with a typed RendererDestroyed/DeviceLost refusal. It SHALL invalidate current binding through the existing owner path and retain any uncertified submitted resources under terminal custody; it SHALL NOT invent successful completion to recycle the ID or replay the registration. This addendum admits no device-loss recovery, renderer migration, epoch replay or cross-runtime reuse.

The typed `CustomRenderImageIdLeaseError` SHALL distinguish UnqualifiedMount, DuplicateProducer, WrongBaseline, WrongSurface, InactiveTarget, InvalidPhysicalExtent, Busy, Capacity, Exhausted, InvalidAuthorization, ObsoleteGeneration, CustodyOutstanding, ResourceUnavailable, RendererDestroyed and DeviceLost. New APIs SHALL preserve these distinctions and perform no partial identity/registry mutation on refusal. Existing owned GPU allocation failure is ResourceUnavailable, not a successful lease-backed Image.

#### INV-295A-EXT-ID-006 — Closed scope and absence

This lane requires the existing explicit HAL295 participant admission and HAL266A target preparation. It is an additive typed construction path, not a runtime feature flag or alternative renderer. When no participant requests a lease, no external lease records, offscreen textures, extra GPU submissions or worker are created. Ordinary Image, Plot, private SDF, complete text, strict Z, input and layout behavior remain unchanged except that none may unauthenticatedly mutate a protected external leased ID. There SHALL be no hidden registry, new global GPU owner, public shader registration, material admission or product semantics in the identity ledger.

## 5. Proposed literal HAL263B parent reference

**Pending integration location:** immediately after the existing “Current binding evidence extension” paragraph in HAL263B §4. Retain that paragraph and all existing invariants verbatim. Add only this proposed paragraph if JC adopts section 4:

> **External custom-render identity lease:** For the additive leased producer path defined by SPEC-HAL-295A §3.4, an Image texture ID is reserved and its mutations authenticated by that renderer-owned lease before registration. Reservation is not registration or ImageBinding readiness. The lease does not permit sampling after unregistration, revive a revoked generation, alter immediate unregistration semantics, or grant historical-image authority. Its resource owner must satisfy §3.4 terminal CPU/writer/sampling custody before it can lawfully unregister and release the source storage. Ordinary unleased Image registration/replacement and same-device pipeline revalidation remain unchanged.

No HAL263/263A shader/alpha text, HAL295 raw API text, HAL040 lifetime tier, HAL084 graph topology, HAL266A Pending clause, HAL354 retained semantics or HAL359/360/361 output contract is otherwise amended. No dormant HAL363/364 clause is activated.

## 6. Future source integration boundary and compatibility

This is a mapping for a separately authorized S2, not permission to edit these files now.

| Existing owner | Exact future responsibility |
|---|---|
| GpuResources / WgpuRenderer shared Image ingress | One private ledger/baseline link, additive allocation API, all occupancy/intents and typed capacity/death refusal; registry remains renderer-owned. |
| WidgetTree/App existing participant preparation | Private current concrete-mount/SurfaceId qualification handed to that ledger at existing dispatch; retire on removal/replacement. Do not borrow Plot's private pending evidence as generic authority. |
| CustomRenderPass | Move-only lease constructor; private authorized envelopes; submitted-view publication and correct swap/resize/retirement custody. Existing raw methods remain. |
| Image ingress, admission and table commit | Guard every protected mutation before revocation; carry in-drain intent; exact generation admission and cancellation; no public proof fields. |
| Private SDF reservation | Add common-ledger exclusion only; preserve existing SDF key, admission, shaders and lifecycle. |
| Existing retained/Compile/Queue owners | Exact leased-generation CPU-to-GPU custody handoff, cancellation, writer/sampling completion and unregister-before-drop. No new draw primitive or output gate. |

The new error variants and public type/constructor are prospective API additions requiring their own release qualification in S2; this document changes no release. Existing public pending structs, raw constructors, CustomRenderAdmission marker/presentation_binding, ImageNode, ImageBinding meaning and unleased replacement behavior remain as described above. A raw API cannot be used to bypass a leased pass; a matching u64 is only an ordinary paint reference, not registration/removal authority.

The external product proof follows only after all HAL S2 P1–P12 proofs pass. It uses one genuine application shader participant per concrete mount and current SurfaceId through the existing GPU admission and ordinary composed Image. It neither substitutes for the framework proof nor changes the application’s separate integration authority.

## 7. Finite proof after explicit admission — not executed here

All rows are required before claiming the new lane qualified. Unit/source proof, actual Metal resource execution, native compositor output and JC physical/visual acceptance are separate evidence states.

| Proof | Required finite case and observable rejection/success | Existing owner |
|---|---|---|
| P1 Concurrent identity | Barrier-release reservations from two GpuResources clones: same mount/surface permits one producing lease; distinct mounts/surfaces yield distinct IDs. No partial issuance or deadlock. | Renderer owner plus custom_render_preparation tests. |
| P2 Ordinary exclusions | Independently occupy a candidate with live Image, pending view, pending removal, pending RGBA8 and mailbox-carried front; reserve skips each. Hold a drain between take/commit: no gap permits its ID. | wgpu_renderer / image_admission. |
| P3 SDF reciprocity | SDF first then external, external first then SDF; live, reserved and retired external IDs never collide. Existing SDF output/binding remains unchanged. | sdf_image_reservation inline tests. |
| P4 Unauthorized mutation | Attempt direct raw texture/view/nearest registration, unregister, public-Vec registration/removal, RGBA8 and mailbox drain against a lease. Every path refuses before current binding revocation/storage loss; a subsequent valid owner operation still works. Same operations on unleased IDs retain legacy replacement behavior. | custom_render_pass / image_admission / renderer. |
| P5 Initial publication | Move lease into pass; no initial unproduced registration. Submit actual offscreen content on baseline Queue, admit exact view/generation, then compose actual Image pixels. Wrong baseline/rect/SurfaceId/mount produces no textures/publication. | custom_render_pass / custom_render_preparation. |
| P6 Swaps and resize | Two actual submitted generations, front/back reuse and active same-surface resize; exact target/readiness, no write of sampled front, no replacement over held CPU/GPU custody. Bindings identify the intended view and generation. | custom_render_pass / image_admission. |
| P7 Mount and stale work | Unmount/remount and concrete replacement, equal raw IDs, changed SurfaceId, stale queued registration/removal and delayed worker result; old lease cannot authorize current publication. New surface/mount requires distinct lease. | custom_render_preparation / retained owner. |
| P8 Terminal custody | Hold assembled scene, compiled work, submitted sampling and an independently submitted never-sampled writer, one at a time. Drop/destroy/deferred removal cannot free storage early. Cancellation, submit handoff and real Queue completion retire exactly once without cycles/leaks. | custom_render_pass / retained/renderer owner. |
| P9 Exhaustion/capacity | Deterministic near-end allocator state; final admissible ID then typed Exhausted, no wrap/reuse. Inject metadata/resource admission failure before issue and before texture allocation; existing fronts remain intact. Report charged bytes and enforced finite bound. | Renderer owner unit tests. |
| P10 Inactive/death | Zero/inactive target, dropped renderer and actual device-retirement refusal; no fake positive target, replay or new work. Uncertified submission cannot become a success by timeout. | custom_render_preparation / image_admission / renderer. |
| P11 Compatibility/absence | Current Plot resize/series/front tests, ordinary Image and private SDF checks remain green; a normal app with no leased participant creates no new GPU work. | Existing respective test owners. |
| P12 Native HAL framework boundary | One ordinary owned macOS AppKit/Metal window with one existing HAL-owned admitted CustomRenderParticipant probe: reuse the native ProbeWidget owner with the real public lease once S2 implements it, exact concrete tree mount, current base SurfaceId, real WGSL/offscreen front and registered ImageNode. Verify reserved ID, leased registration generation, Queue/custody, resize/remount/retirement, ordinary Image/SDF coexistence and strict compositor output pixels. Refused/unavailable actual Metal adapter, missing leased registration/custody or missing real output blocks HAL S2; no raw-ID, headless or source-only substitute. No external application source, product semantics or selected-shader implementation is required. | Existing native HAL App fixture only. |

Current runnable owners include [src/tests/custom_render_pass.rs](../../src/tests/custom_render_pass.rs), [src/tests/custom_render_preparation.rs](../../src/tests/custom_render_preparation.rs), [src/tests/image_admission.rs](../../src/tests/image_admission.rs), private [sdf_image_reservation.rs](../../src/renderer/wgpu_renderer/sdf_image_reservation.rs), and [tests/app_frame_realization_native.rs](../../tests/app_frame_realization_native.rs), whose existing [ProbeWidget](../../tests/app_frame_realization_native.rs#L58) is the HAL-owned admitted native probe for future P12 qualification. Their existing tests do not prove an unimplemented external lease. Future focused tests belong at these existing owners, with a distinct `custom_render_image_id_lease_` prefix for the new boundary. external application Results/OfferList integration and its native product acceptance are a separate strictly subsequent gate after all HAL P1–P12 pass; HAL probe success neither depends on that integration nor establishes its product visual acceptance.

After implementation authorization, the following Grip actions are the finite source/compatibility verification entrypoints, run one at a time in the Halcyon workspace; they are **not results of this proposal**:

```text
in halcyon
verify package halcyon test custom_render_image_id_lease_ refresh check timeout 600
```

```text
in halcyon
verify package halcyon test custom_render_pass timeout 600
```

```text
in halcyon
verify package halcyon test image_admission timeout 600
```

```text
in halcyon
verify package halcyon test custom_render_preparation timeout 600
```

```text
in halcyon
verify package halcyon test sdf_image_reservation timeout 600
```

```text
in halcyon
verify package halcyon check timeout 600
```

The existing native fixture supplies the ordinary App/winit/Metal path; a future native test must require a real supported adapter and record actual source, registration/retirement and compositor evidence. Headless readback or HAL361 present-called alone is not native displayed-image proof, and WindowServer compositor capture is not physical scanout. No native run, test count, runtime collision, performance gain or visual acceptance is claimed here.

## 8. Admission question and closure

**JC decision requested for independent review:** Admit exactly the external typed Image ID lease contract in section 4 and its HAL263B parent paragraph in section 5, limited to the existing HAL295/266A baseline and existing Image/Queue owners, with the compatibility, refusal, terminal custody and P1–P12 proof obligations above? Approval must be explicit and attributable; this document cannot activate itself.

If admitted, materialize those exact additions in their controlling documents before a separately authorized Halcyon S2. S2 must pass all HAL P1–P12, including the HAL-owned native probe's real lease identity/custody and compositor proof, before the existing external application shader unit can resume under separate product integration authority. The subsequent external application Results/OfferList native acceptance is not a HAL S2 prerequisite and cannot be satisfied by the HAL probe. Source inspection establishes feasibility at the named owners, not an existing allocation API or a proved implementation. The current unresolved gate is JC admission of unchanged sections 4–5; no runtime workaround or alternative identity scheme is authorized.
