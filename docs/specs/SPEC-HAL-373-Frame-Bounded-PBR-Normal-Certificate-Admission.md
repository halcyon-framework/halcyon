# SPEC-HAL-373: Frame-Bounded PBR Normal Certificate Admission

**Status:** Adopted / Active / Binding [S1 technical contract only]\
**Authority classification:** independently adopted S1 technical contract under JC's architectural delegation and retained constitutional/product veto\
**Implementation classification:** selected CPU-proof and wake APIs absent; original synchronous verifier implemented\
**Date / S1 adoption:** 2026-11-05\
**Current decision source:** PRIMARY Daedalus's `HAL-373-S1-INDEPENDENT-ARCHITECTURAL-ADOPTION-01`, adopting the reviewed S1 contract including `HAL-373-S1-PREDECESSOR-CAPTURE-COHERENCE-CORRECTION-01`\
**Supervising technical owner:** Daedalus, \
**Executor:** Halcyon Actual, \
**Selected owner contract:** one FAB CPU worker; one HAL mathematical proof; opaque CPU job/result; UI Context finish; App-owned send-only native wake\
**Inspected runtime revision:** `70a8171414c31f05b0687d1c80fbe23db3c675f2`, Halcyon `0.230.3-beta`

The historical title/path/ID remain unchanged. **UI-frame execution of the whole normal proof and the first draft's OS-worker prohibition are HISTORICAL / SUPERSEDED, not selected architecture.** The long CPU work belongs to the specialized FAB worker; UI Update/flush consumes only a ready candidate and performs short live finalization.

The selections below are exact requirements of this **adopted S1 technical contract**, not implementation permission. They are no longer undecided mechanism choices. The distinct implementation/source and empirical evidence in [section 10](#10-selected-decisions-and-remaining-proof) remains PENDING. PRIMARY's independent adoption is recorded in section 10.3; S2 engineering still requires a separate explicit dispatch. This document changes no superior HAL002/002A/HAL355/R024/R028/source/phase law.

## Pre-Flight

- **Objective:** eliminate the genuine model-selection UI freeze by separating CPU HAC preparation/full normal proof from short UI Context admission, preserving the original mathematical and source law.
- **Standing objective:** usable native Fabiana Inspector, responsive ordinary input and truthful old compatible complete PBR until a fully admitted selected successor is ready.
- **Role/continuation:** PRIMARY independently reviewed and adopted the exact API family and owner contracts as S1 only. Actual materializes and verifies that attributable decision in this one document; JC retains product/constitutional control and veto. Report the adoption record, with no autonomous S2 implementation, consumer dispatch or successor.
- **Authority:** current materialized Work Doctrine/PROJECT-ENTRY; supreme HAL002/002A, adopted HAL309, binding HAL355/HAL042/HAL354/R024/R027/R028/HAL370 and HAL021 time ownership. Unchanged complete reads are reused; newly affected AppContext/native wake and current source constraints are checked.
- **Owned artifact:** only this existing HAL373 file. No other SPEC/index/guide, code, tests, manifest, scripts, assets, Fabiana, Eidos, HAL372 or task-graph edits. Preserve all foreign R024/R028/HAL370/proposal bytes.
- **Reuse and exclusions:** existing ordered normal verifier and current Context registry/leases, canonical App event loop, legal UI phase and target/front owners. No second validator, Context3D, renderer, event loop, orchestrator/async runtime, new scheduler/clock, ENV/cfg/feature gate or UI-frame proof slicing.
- **Verification:** source concordance, complete changed-file readback, exact references/headings/status, contradiction/decision-provenance check, owned diff and identified protected beforeimages. Future implementation proofs in section 9 are not executed. No expensive admission, tests/build, timing, GPU/native/GUI or asset workload.
- **Release/history:** documentary S1 technical adoption only, SemVer/changelog N/A. One scoped local documentation commit, preserving prior draft history; no push or publication.

### Halcyon Pre-Flight

- Worker cannot own Context3D/Device/Queue/GPU handles, controlled resource leases, WidgetTree or semantic Scene. The **private inert ContextId exception** in section 3.2 is selected explicitly; it is not a Context3D or resource lease.
- No widget/input policy changes. TreeView activation, SplitPane/focus, mouse/key/hover/scroll and accepted user actions stay live under their existing owners.
- HAL021 is not the proof scheduler. Existing lawful UI Update/flush may consume a completed result, never perform the long proof; polling-only Screen update and direct FAB winit access are forbidden.
- HAL372 remains Draft/Inactive, including every source-group and coverage/depth/shadow choice. No 3D hover/outline, FAB018 semantic feature, eight-TRS correction, source/normal repair or asset reprocessing is bundled here.
- No fallback, source whitelist, eager catalog preload, progress-spinner substitute or fake proof/display result.

## 1. Incident and design provenance

The originating task supplies **3498.579 ms** in `register_prepared_asset_total`/normal certification for real native model selection: `Screen::flush_pending_actions -> load_object -> replace_pbr_sources -> prepared::admit_prepared -> register_prepared -> Context3D` certified-normal admission. This documentary unit did not rerun or independently measure it. The source below establishes the synchronous owner seam, not a new performance result.

The initial 205-line draft at `2f3cf00a69e8800e78917679ebb5d872c11ccdba`, SHA-256 `92415ed67f377b68631fe355c92a624789c6533e096cc88d763626a7b5a5ebff`, proposed UI-frame proof cursors and prohibited an OS worker. PRIMARY's `HAL-373-SAME-UNIT-ARCHITECTURAL-CORRECTION-AFTER-EIDOS-CPU-OWNER-AUDIT-01` superseded that design. The corrected 230-line draft at `5978e455a1e774c9679bfd0f78ef463568e93b76`, SHA-256 `f2a3f421e95e7cf9dd45ef279d5af2021a3323b544c78800ac4f45db8a52a20a`, recorded the worker split with eight open technical selections.

After read-only `HAL-373-CPU-PROOF-TRUST-HANDOFF-SOURCE-QUALIFICATION-01`, PRIMARY's S1 selection task chose the concrete API, identity capability, scalar digest, cancellation, wake and resource contracts. Section 10 replaced the former open-mechanism register with **SELECTED decisions** and separate **PENDING proof**. Neither that supersession nor that selection was adoption. The reviewed 271-line candidate is independently adopted only by the later record in section 10.3. This same file is the sole contract; no competing RFC or old worker ban remains operative.

CPU preparation includes HAC open/read/validation/bounds. HAL still independently checks the full supplied normal proof; a stored HAC or checksum is not authority to skip it. Resource registration, material/geometry admission, upload and target publication remain separately attributed. If any remaining UI stage is long, a worker alone does not close native responsiveness.

## 2. Current source concordance — not new implemented APIs

Runtime coordinates refer to the inspected revision; affected accepted documents are read in their current working-tree state without adopting/staging foreign edits.

| Current source | Verified fact | Selected extension / proof consequence |
| --- | --- | --- |
| [material_api.rs:843–925](../../src/three_d/material_api.rs) | Original `admit_pbr_certified_normal_chain` requires public input/proof source Arc equality; reserves/converts levels/exceptions/leaves; computes canonical digest; synchronously invokes private proof/registration. | Preserve its signature and source law through the same internal kernel. New begin/verify/finish names are absent. UI begin/finish cannot call this whole path and repeat the long work. |
| [material_api.rs:612–694](../../src/three_d/material_api.rs); [mip_sampling.rs:426–438](../../src/three_d/mip_sampling.rs) | `private_reusing(prior)` returns exact old private source referents only after role/format, texel/original Arc, derivation Weak, level and scalar provenance comparison; otherwise `private()` allocates new private levels/provenance. A chain lease exposes a separate immutable CPU source Arc. | Begin briefly leases the actual predecessor and clones only that CPU source plus key/identity metadata; drops the controlled lease before returning. Worker performs the exact reuse/conversion decision before proof. |
| [mip_sampling.rs:915–1003](../../src/three_d/mip_sampling.rs) | Validates structure, sampler lease, role/format/scale/certificate/source, policy and workspace; runs `verify_normal_domain::<true,true,true,true>`; only then inserts a chain and attaches `VerifiedNormalDomain3D`. | Split CPU verification from Context registration under HAL ownership; no pending admitted chain or worker Context operation. |
| [mip_sampling.rs:104–137,254–276,725–787](../../src/three_d/mip_sampling.rs) | Raw source/policy/summary data are CPU structures. Existing certificate contains a sampler handle; existing verified record contains a sampler lease. | Job/result use CPU captures, policy value, scalar binding and allowed inert identity only; not those lease-bearing objects as worker payloads. |
| [context.rs:438–450,4216–4235](../../src/three_d/context.rs) | `ContextId` is `Arc<ContextIdentity>` over an empty marker; equality uses Arc identity. Controlled keys additionally contain kind/slot/generation. | Private inert issuer identity may cross with job/result, solely for comparison; no registry/Device access or public identity constructor is created. |
| [mip_sampling.rs:789–911](../../src/three_d/mip_sampling.rs) | Private source equality requires exact levels/texels/provenance Arcs. Digest uses sampler slot/generation and canonical body. Metadata accounting includes original certificate/verified/source type footprints. | Keep the exact source referents, SHA stream and original accounting basis; charge new job/result storage separately. |
| [mip_sampling.rs:1622–1874](../../src/three_d/mip_sampling.rs) | Full ordered digest/moment/branch/grid/cell/leaf/corner proof produces exact summary/work or first refusal. | Remains the single mathematical authority, shared by old and worker paths. Add bounded deterministic cancellation checks without changing uncanceled results. |
| [mip_sampling.rs:334–425](../../src/three_d/mip_sampling.rs); [context.rs:4427–4592](../../src/three_d/context.rs) | Successor and live key checks, negative-BLUE scan, bytes, registry collection/slot/usage scans and insertion are current owners. | Finalization consumes checked CPU results, revalidates live eligibility and attaches UI lease. Shortness/lock/slot-scan costs require proof; no new registry. |
| [context.rs:1857–1858,4834–4859](../../src/three_d/context.rs) | Device failure query is separate from current Context/kind/slot/generation leasing/retirement. | A valid old CPU proof or successful lease alone does not establish current Device eligibility. Finish rechecks both. |
| [app.rs:7725–7795,16420–16456](../../src/core/app.rs) | AppContext is UI-owned, contains Rc/RefCell state and optional GPU resources; its constructor has no native wake. App::run creates the proxy before constructing/initializing its AppContext. | Never send AppContext to worker. Add only selected `UiWakeHandle`/`AppContext::ui_waker` through the existing native owner; these APIs are absent today. |
| [app.rs:19654–19666](../../src/core/app.rs) | Existing `UserEvent(())` marks pending_render; visible AboutToWait requests redraw, hidden returns without it. | Wake sends this notification only. READY state is independently bounded; hidden result retention and close/unmount invalidation follow section 6. |
| [mip_sampling.rs:1876–1895](../../src/three_d/mip_sampling.rs); [three_d_context.rs:479–520](../../src/tests/three_d_context.rs) | Existing test-only full-proof wrapper and bit-summary comparisons are an oracle. | Future differential proof; not public runtime ingress or tests run by this document. |

The inspected normal owner SHA remains `4395c4fe32e3561c4107e3616fd3eed77e4b794a59cc4de49b6995f36563755c`. Source inspection found no implementation of the selected proof/wake API family. No current worker, trusted CPU result or reliable public completion wake is claimed.

Fabiana source evidence was inspected read-only. Its CPU normal proof data binds the sampler only in the later stage. The staged descriptors and prepared asset remain preparation data until actual identity, policy and source are rebound for admission. Identical retained prepared-source Arcs and identities already reuse registration. New or unretained assets enter synchronous registration. Raw preparation claims do not bind a live Context. Private paths and producer identifiers are withheld.

The normal CPU blocks are structurally Send+Sync through scalar/enumeration and immutable Arc/Weak fields, but the whole prepared-object type is not automatically a resource-free payload: MaterialRecipe.scalars uses a material descriptor capable of role handles. The inspected producer initializes roles empty (prepared.rs:399, material_api.rs:999) and binds handles only at prepared.rs:1129–1142. Future job/result eligibility must prove actual CPU-only reachability, not infer it from Arc or Send alone.

### 2.1 Comparison provenance only

Read-only Eidos worker evidence demonstrates a bounded sync_channel(1), an OS worker, computation outside the shared status lock, immutable Arc publication and bounded try_send. Its pending rejection, wrapping status generation, periodic observation and Drop join are not the selected latest-wins/cancellation/native-wake lifecycle. No Eidos code, clock, agent/project semantics or orchestration service is imported. The private source locator is withheld.

## 3. Selected public API and owner contract

### 3.1 Exact selected public names and ownership

These are normative API contracts for later engineering, **not declarations of existing methods or runnable code examples**. Exact Rust lifetimes/typed error-enum layout are implementation syntax, not permission to choose another API family or ownership.

| Selected public operation/type | Required inputs, ownership and result |
| --- | --- |
| `Context3D::begin_pbr_normal_cpu_proof` | Runs on the actual UI Context. Accepts the current existing `Arc<PbrMipChainDescriptor3D>`, current `&PbrMipSampler3D`, existing `PbrNormalCertificate3D` value, normal `f32` scale and **`previous: Option<&PbrMipChain3D>`**. Establishes short live sampler/predecessor binding, captures CPU-only prior source referents when present, and returns an opaque `PbrNormalCpuProofJob3D` on success. It does not run exhaustive proof or variable source/exception matching/conversion/digest/whole-byte scans. |
| `PbrNormalCpuProofJob3D` | Opaque public type, PRIVATE fields, no caller-accessible constructor. Only HAL begin issues it. Contains the eligible immutable CPU captures/limits and selected inert identity metadata; no Context3D/Device/Queue/GPU/controlled lease or registry access. Must be proven Send+Sync before worker use. |
| `PbrNormalCpuProofJob3D::verify` | Executes the same complete HAL normal proof on the CPU worker, observing the consumer-owned AtomicBool/nonwrapping epoch cancellation contract. Successful verification returns an opaque `PbrNormalCpuProofResult3D`; source rejection and cancellation are distinct typed outcomes, not successful result variants. |
| `PbrNormalCpuProofResult3D` | Opaque public type, PRIVATE fields, no caller-accessible constructor. Created only by HAL after the complete proof. **MUST NOT implement Clone.** Retains exact immutable captures, private issuer identity, scalar binding, original checked summary/work/metadata and checked negative-BLUE fact; no resource lease/GPU/Context3D. Must be proven Send+Sync. |
| `Context3D::finish_pbr_normal_cpu_proof` | Runs on actual UI Context; **consumes the ready result by value** and receives live `&PbrMipSampler3D` plus **`previous: Option<&PbrMipChain3D>` matching the predecessor captured at begin**. Rechecks actual Context/kind/current generation/source association, limits/Device/successor law, attaches the live lease and admits a `PbrMipChain3D` through the current controlled resource owner. No second full proof. |
| Existing `Context3D::admit_pbr_certified_normal_chain` | Keeps its existing signature, source/error/work law and predecessor behavior. Implement through the SAME internal ordered mathematical kernel, never a second validator or trusted app summary. Existing callers are not silently migrated or weakened. |
| `UiWakeHandle`, `AppContext::ui_waker()`, `UiWakeHandle::wake()` | App-owned send-only capability, obtained only from the current native App::run canonical proxy. Getter truthfully has no wake for AppContext::new without that loop. wake() sends the existing UserEvent(()) notification only; no payload/state/semantic authority or consumer winit access. Section 6 specifies publication/lifetime. |

No public job/result constructor, external numerical summary/digest conversion, or self-signed proof can supply a verified result. A type that cannot be proved Send+Sync/CPU-only must be excluded from the worker job/result, never moved with an unsafe trait assertion as a workaround. A source refusal preserves its original first error and actual work position; successful result has no source error. Cancellation/Context retirement has a distinct temporal outcome, not a false source inequality.

### 3.2 Short begin and inert identity capability

Begin uses existing `lease_mip_sampler` and controlled_current checks for the actual ContextId/kind/current slot/generation, policy and source/proof association. Preserve the public `Arc::ptr_eq(input,proof.source)` check. This is a short live binding operation; variable-work conversion, digest, metadata/byte scans and exhaustive proof run on CPU worker, not in UI begin.

Begin also accepts `previous: Option<&PbrMipChain3D>`. For a present predecessor it validates its current Context/kind/source generation under the existing Context owner, briefly uses `lease_mip_chain`, and clones ONLY its immutable CPU `MipChainSource3D` referents and exact predecessor key/generation/identity metadata into the opaque HAL-issued job. The controlled predecessor lease is dropped BEFORE begin returns. Do not capture the complete MipChainLease3D, ChainData3D or VerifiedNormalDomain3D; those carry resource custody.

This early operation clones existing immutable Arcs and copies bounded identity metadata; it does not walk texels, level descriptors or scalar provenance to decide source equivalence. The actual role/format/source matching, level/provenance scan and any new private conversion execute on the CPU worker through the current `private_reusing` rule. Registry lock/current-key work still requires the existing short-operation proof; cheap Arc clones are not a measured latency guarantee.

The existing private `ContextId(Arc<ContextIdentity>)` is an **inert identity capability**, not Context3D, Device, Queue, registry or controlled resource lease. HAL may retain it PRIVATELY in job/result solely to compare issuing Context identity at finish. It must not be exposed to FAB, upgraded into Context access, replaced by a public pointer/token credential or expanded to carry live engine/resource ownership.

Worker job contains immutable CPU source/level/texel/provenance Arcs, optional captured prior CPU source, sampler policy VALUE, scalar captured sampler/predecessor key and generation/identity metadata, f32 scale and original source/proof identity/limits, plus that allowed private inert issuer identity. Actual sampler/predecessor resource handles, controlled leases and Context operations stay UI-side. Directly transferring the current handle/lease-bearing certificate/verified record is not this representation. Prior CPU data remains only data, not authority to retain or use a stale old resource.

The CPU input is fixed by the actual source/proof binding. Repaint/FOV/orbit does not create a new source proof, and a request epoch is not permission to rewrite original image/material/source revisions.

### 3.3 Owner separation

FAB owns ONE specialized CPU preparation worker for HAC open/read/validate/bounds and invoking HAL's trusted CPU proof. It owns no semantic Scene or engine resource authority. UI owns selection/currentness, the old compatible complete source/front, Context binding/finalization and later full transaction installation. HAL alone owns mathematics, private proof construction, resource insertion and canonical native wake. Existing target/renderer owners alone prepare, submit, publish and retire output.

A READY CPU token is not an admitted chain/material/scene or displayed model. The consumer must finish all required roles/material/geometry/source admission and recheck selected request/source/mount/target before existing `Viewport3D::request_pbr_scene` and publication.

## 4. Selected bounded worker and cancellation lifecycle

Exactly **one ACTIVE operation + one coalesced latest-PENDING request + at most one published READY** are allowed. No unbounded tasks/output queue, per-model thread, generic orchestrator/async runtime, extra scheduler/clock or UI-frame proof slicing. CPU/job/result bytes and old-front overlap are independently bounded under section 7.

On newer UI selection, atomically advance a **nonwrapping epoch**, revoke older installation eligibility immediately, signal the consumer-owned **AtomicBool** cancellation and replace only the single latest-pending slot without blocking UI. Identical live requests are idempotent. Epoch exhaustion must refuse truthfully rather than wrap/reuse. A canceled older active operation remains the sole active worker until it reaches its bounded cooperative terminal checkpoint; no concurrent replacement worker is started.

The worker's preparatory/verifier variable-work loops check cancellation at bounded deterministic work checkpoints: SHA input chunks, metadata/exception walks, moment scans, grid construction/sort/dedup, actual cells and nested subdivision leaves/corners, final checks/negative-BLUE scan and large-buffer teardown. An entire role, prelude or exception subtree cannot remain an uninterruptible multi-second unit. No Mutex may be held throughout verification such that UI cancellation/status waits behind it.

Original certificate maximum_work and checked accounting count the SAME mathematical work. Checkpoint observations do not reset, reduce, duplicate or reorder it. Cancellation returns a distinct operational outcome; it is never partial certification or an invented normal failure. The exact finite checkpoint work bounds and platform costs must be demonstrated before claiming responsiveness; no new numeric quantum/threshold is selected by this document.

Nonblocking UI enqueue/result intake, immutable typed completion and immediate stale-generation refusal are mandatory. No wait for worker/channel capacity/long-held compute lock; no blocking join during UI close/unmount. HAC I/O and cleanup require bounded input/ownership and cooperative cancellation; OS scheduling/I/O latency is not universally guaranteed by an instruction count. Teardown/shutdown must not leave an orphan worker or stale result that can reinstall.

## 5. One authoritative proof and exact completion

### 5.1 Same source law and original ordered kernel

Existing `verify_normal_domain` at mip_sampling.rs:1622–1874 remains the ONE mathematical authority. Both old synchronous and worker paths use the SAME internal kernel. Preserve all original bytes, recursive stored-parent first moments, MAG/MIN/address/shared-UV/LOD coverage, original scale, unit-witness/corner lower bound `delta_Q=1/510`, f64 outward arithmetic, ordered exceptions/leaves/corners, original work bounds and source-refusal order. A/B/C/genuine-absence geometry/frame laws remain separate and exact.

Worker success preserves original `NormalDomainSummary3D` integer fields `cells/leaves/work` and f64 bits `minimum_projection/maximum_interval_width`. Source refusal preserves the same first source predicate/location and actual cumulative work; cancellation or later Context retirement remains a distinct temporal failure. Existing default-corner/byte-table/quad/axis reuse remains lazy in the same source/error order.

The API split gives no permission for a later source error to overtake an earlier one. Cheap begin key checks/CPU predecessor capture, deferred worker reuse/conversion/prelude, original synchronous behavior and fresh predecessor checks at finish require explicit differential source-order proof. Failure to realize this contract must be returned to PRIMARY, not hidden by reclassifying a genuine source error or changing API semantics.

### 5.2 One scalar-binding canonical digest

Extract ONE authoritative internal scalar-binding digest evaluator and use it from both existing and worker paths. It reproduces the exact existing mip_sampling.rs:800–877 tag/field ordering, bit patterns and bytes: certificate/provenance IDs/revisions/work/error/UV; sampler slot as u64 and generation as u64; policy IDs/extent/address/filter; normal scale bits and declared limits; levels; original/derived bytes; default witness and ordered exception/leaf body. The slot/generation contribution remains in its current little-endian position. No alternative checksum, field omission or app-generated issuer credential.

The current digest does not encode ContextId or Arc identity and is not itself a mathematical certificate. Live Context/kind/generation/source checks remain independent. Private CPU source conversion/digest passes occur on worker; finish must not call the unchanged public full-proof path or rebuild/re-hash the whole body.

### 5.3 Original metadata/work versus new retained bytes

Preserve exact original `metadata_bytes` accounting from mip_sampling.rs:879–911 based on the **ACTUAL ORIGINAL `NormalDomainCertificate3D`, `VerifiedNormalDomain3D` and associated original footprint** for the relevant build/target, including original exception/leaf terms. Do not substitute size_of job/result/new CPU representation or a guessed portable byte number. The verifier's initial metadata debit and original work-limit/summary/refusal semantics remain identical even if the CPU-only representation has a different size.

Additional real job/result/input/provisional retained storage is charged separately under existing actual CPU/Context quotas. Old mathematical account preservation cannot hide new physical memory, and adding new storage cannot silently change the producer's original certificate/work law.

### 5.4 Exact captures and checked finish

Job/result retain the actual immutable public/private captures and checked source/proof identities, scale bits, sampler policy and scalar generation. Preserve private `same_normal_source` levels/texels/provenance Arc identity across verify/finish; do not reconstruct fresh private Arcs at finish from equal bytes/SHA. The source derivation Weak must still identify the actual captured producer texel allocation; an Arc allocation/clone alone is no physical/source provenance.

Finish consumes the non-Clone result once on the current UI Context. Recheck private issuer ContextId, sampler kind/current slot/generation through controlled_current/lease, exact source/proof associations, policy/scale/certificate generations, original limits, Device state and predecessor law. The actual optional predecessor must match begin's captured presence, Context/kind/slot/generation and source identity/association, and still be live/current. Missing, changed, stale or foreign predecessor refuses; live CPU Arcs do not override that refusal. Source/sampler/Device invalidation after CPU completion refuses before new resource publication; an old CPU success cannot override a current temporal failure.

The worker precomputes/checks variable-work metadata, digest and negative-BLUE fact. Finish consumes exact HAL-checked values, constructs original HAL VerifiedNormalDomain3D with its own actual live sampler lease, and uses CURRENT register_controlled_source. No resource lease enters the CPU job/result, no trusted app Boolean replaces proof, and no second exhaustive proof runs at finish.

Before verification, the worker privately applies current `PbrMipChainDescriptor3D::private_reusing` to the CPU-only prior source captured at begin. Reuse requires ALL existing predicates: role/format, public texel and provenance.original Arc identity, provenance.derived Weak identity, every level descriptor, actual scalar provenance and generator/origin interpretation. Only a successful exact match reuses old private levels/texels/provenance referents; otherwise current `private()` makes the new private capture before the full unchanged proof and canonical SHA with current sampler scalar binding. No uncontrolled equivalent-bytes comparison or finish-time pointer substitution is admitted.

The result retains that chosen verified capture unchanged through finish. Finish revalidates the SAME actual predecessor key/generation/identity rather than inferring it from still-live CPU buffers, then preserves original successor semantics. Begin's temporary lease does not travel with the job; retaining prior CPU data cannot keep a retired Context resource eligible. Differential proof must cover unchanged-content old-referent reuse, genuine new private conversion and stale/foreign/mismatched predecessor refusal without changing original synchronous admission.

## 6. Selected canonical App wake

The public capability is **`UiWakeHandle`**, obtained by **`AppContext::ui_waker()`**, with send-only **`UiWakeHandle::wake()`**. Only the current native App::run owner may attach it from that loop's canonical EventLoopProxy. AppContext::new without a native loop truthfully has NO wake capability; no fake/no-op waker or public winit proxy is supplied. This is lifetime availability, not an ENV/cfg/runtime feature switch.

wake() sends the already handled `UserEvent(())` notification only. It carries no CPU result, payload, scene, Context/resource/input authority or callback mutation. AppContext itself, with its UI Rc/RefCell/GPU state, remains on UI; the worker receives only the send-only wake capability and its own CPU request/result/cancellation data.

Publish an immutable READY/error completion into the ONE bounded owner slot with **release** publication, THEN wake. UI **acquires** and consumes it during existing lawful Screen update/flush, validates request/source/mount/target epoch and discards obsolete data. Same wake may coalesce because the authoritative bounded state is stored separately. No lost-wake race may strand an eligible published result while native UI is idle.

When hidden, retain the bounded result until visible; do not invent background GPU presentation. On close/unmount, invalidate completion installation and cancel owned work; late wake cannot resurrect a mount, source or target. The send-only App notification is not semantic installation. App/window lifetime, wake coalescing/consumption races and exact mounted cleanup wiring are required source-level proofs. Any genuine obstruction returns to PRIMARY; Actual cannot add a private scheduler, extra phase or unrelated callback system.

No polling-only Screen::update, permanent needs_update to emulate wake, direct FAB winit access, fake SignalBus cross-thread sender or general orchestration framework. Existing App input-before-Update, HAL354 bounded synchronized state intake and HAL021's sole time authority remain unchanged.

## 7. Resource admission, UI stage cost and front truth

Enforce **active1 / latest-pending1 / published-READY1** together with real CPU byte/work limits from existing FAB IngressLimits and HAL Context hard/policy limits. Account actual CPU input/proof/job/result buffers, conversion/metadata/scratch, retained prepared objects and registration/upload data, canceled/stale cleanup and old compatible source/front overlap. Counts alone do not prove byte limits. No new default capacity, numeric quota or ENV/cfg gate is selected.

Actual resource/cost admission must remain finite and source-grounded. Begin's short binding and before-work resource checks cannot hide metadata/byte scans, trust an unchecked declaration as actual retained-byte truth or move a Context lease onto worker for convenience. Unknown cost must be established/measured under its actual owner, not silently waived. CPU working memory and extra retained metadata remain truthfully charged while live; Context/source/GPU leases/reservations stay with current UI/renderer owners.

The extra immutable prior CPU references and copied predecessor metadata are real pending/old-source overlap and remain charged while retained, including after the temporary begin lease is released or an old controlled record becomes ineligible. Shared underlying allocations must not be double-counted as physical memory; releasing a controlled lease cannot erase still-retained CPU bytes. This capture grants no new GPU/resource lifetime or stale-generation authority.

Finish keeps original controlled resource insertion/successor behavior and actual policy/hard checks. Current registry locks, collection/vacancy/usage scans and original old-generation retention remain. Scope/measure those and remaining material/geometry admission, GPU preparation/upload and publication. If they still stall UI, return that exact owner-bound stage and require a separate bounded correction before declaring the native defect fixed; do not claim all work became short merely because normal proof moved.

The old compatible complete PBR source/front and input remain alive during CPU preparation. Requested row/status may change truthfully, but must not relabel the old committed model. Only a fully admitted current consumer source transaction, after generation/source/mount/actual-target qualification, may call existing Viewport3D::request_pbr_scene. A normal proof result/chain alone is not the complete scene.

HAL355 last-good/withdrawal is unchanged: failed source request alone does not blank a compatible front; incompatible extent/format/N/Context/Device, inactive/removal or terminal Device withdraws it. Current/pending/last-good/in-flight/retiring resources cannot be overwritten, freed early or called free capacity. CPU READY, FullyAdmitted, target-prepared/committed, Image, backend output and physical native observation remain distinct.

Cancellation/retirement releases only the owned request/result/provisional custody, idempotently, never a successor generation. No unbounded stale history, orphan worker, blocking UI join or worker GPU/resource destruction. Existing queue-safe/last-user retirement and real old+new accounting remain authoritative.

## 8. Invariant and prohibition pairs

| Binding S1 invariant | Matching prohibition |
| --- | --- |
| **INV-373-OWNER:** one FAB CPU worker, one HAL mathematical kernel and current Context/renderer/App owners. | **FORBID-373-DUPLICATE:** second validator/Context/renderer/event loop, orchestrator/async engine, extra clock or UI-frame proof implementation. |
| **INV-373-API:** selected opaque job/result and begin/verify/finish family; result non-Clone and consumed once. | **FORBID-373-FORGE:** caller constructor, custom summary/SHA/Boolean success or repeat full proof at UI finish. |
| **INV-373-CPU:** CPU captures/policy/slot-generation/scale/limits plus PRIVATE inert ContextId only. | **FORBID-373-RESOURCE:** worker Context3D/Device/Queue/GPU/controlled lease/registry/semantic Scene access, unsafe Send workaround or public issuer identity. |
| **INV-373-SOURCE:** original source, SHA stream, arithmetic/refusal/work and private Arc law stay exact. | **FORBID-373-REPAIR:** skipped domain, weaker threshold/filter/source, new-type metadata accounting substitution or equal-bytes identity bypass. |
| **INV-373-BOUNDS:** active1/pending1/READY1 and independently charged real byte/work/overlap limits. | **FORBID-373-QUEUE:** unbounded task/output history, thread-per-click, guessed default quota or count-only memory claim. |
| **INV-373-CANCEL:** consumer AtomicBool + nonwrapping epoch and bounded deterministic variable-work checkpoints. | **FORBID-373-STALE:** wrapped epoch, stale installation, whole-proof Mutex/cancel wait, blocking UI join or canceled prefix admitted. |
| **INV-373-FINISH:** fresh Context/key/source/Device/previous checks and UI-owned lease attachment. | **FORBID-373-REPLAY:** foreign/retired binding accepted from CPU success, fresh private-Arc reconstruction or partial registered source presented as complete. |
| **INV-373-WAKE:** App-only send handle, release-publish then wake, acquire-consume at legal UI phase. | **FORBID-373-POLL:** fake/no-op native capability, payload callback, polling-only Screen update, raw FAB winit, fake SignalBus sender or feature gate. |
| **INV-373-LIFETIME:** bounded hidden retention, immediate close/unmount install revocation and owner-correct cleanup. | **FORBID-373-REVIVE:** late wake/result revives mount/source or frees newer/in-flight ownership. |
| **INV-373-STAGE:** responsive input, old compatible complete PBR and actual stage-specific claims. | **FORBID-373-DISPLAY:** worker/token/test PASS alone called a fixed native freeze, GPU completion or JC visual acceptance. |

## 9. Required future implementation and empirical proof — not run

| Required proof | Exact evidence required after separate authorization |
| --- | --- |
| CPU-only and one-use public API | Compile-time Send+Sync assertions for job/result, private constructor/field surface and no Clone result; no reachable Context3D/Device/Queue/GPU/controlled lease, only permitted inert ContextId. Move consumption must prevent result reuse. Test wrong issuer Context/key, not just equal numeric generation. |
| Shared original kernel / digest | Bit-for-bit original scalar-binder SHA stream; same old full verifier summary integers/f64 bits, actual work and first source refusal. Include original default/reuse, digest/moment/coverage/order/witness corruptions and cancellation-free equivalence. Future verification must keep original public API tests passing; no second checker or UI exhaustive replay. |
| Original accounting / identity | Preserve actual original metadata/work footprint independent of new CPU representation; separately count real added bytes and prior CPU-reference overlap. Begin captures only immutable prior CPU referents/key metadata and drops its controlled lease; worker runs exact private_reusing before proof; identical chosen private Arcs survive finish. Verify unchanged-content reuse, new conversion, independent certificate revisions, matching optional predecessor and stale/foreign/changed-key refusal; no equal-byte recapture or source downgrade. |
| Bounded worker / cancellation | Rapid A→B→C, one active+one latest pending+one READY, idempotent request, immediate older eligibility revocation, stale READY/error, epoch exhaustion, disconnect/retirement. Cooperative checks in digest/prelude/sort/moments, mid-cell/nested leaf, final scan and cleanup; no full-proof lock or UI close join. |
| Source and Device after CPU finish | Live Context/kind/current sampler generation/policy/scale/certificate/source and predecessor checks after CPU success. Retired/replaced source/sampler, lost Device, exhausted resource generations and finite capacity failure refuse truthfully, retaining old compatible front where lawful. Cancellation/temporal errors are not false source inequalities. |
| Begin/finish and resource bounds | Demonstrate short begin with no variable conversion/hash/scan, while enforcing actual before-work quotas; precomputed checked metadata/negative-BLUE consumed once by finish. Account locks/slot scans/material/geometry/upload and old+new/live overlap; source-based measured UI-stage cost, no assumed 16.67ms limit or hidden cost. |
| Real canonical native wake | Idle completion without unrelated input or polling; release/acquire result ordering, wake coalescing/consume races, native-loop association, no wake from manual AppContext::new, hidden retention/restore, close/unmount and late wake no install. Headless Update calls alone do not prove native liveness. |
| Actual routed input and output | Select real Barrel: mouse/key/scroll/focus/selection remain usable while proof unfinished; old complete front correctly associated; full current successor only after admission. N1/N4, exact original normals/material/shadow/HDR/sampling, resize/last-good/withdrawal and target/Image lineage remain qualified. Stage-time evidence covers HAC, full proof, short finish and GPU preparation. Native JC acceptance remains separate. |

Nearest existing HAL owners are [three_d_context.rs](../../src/tests/three_d_context.rs), native App input/lifecycle fixtures and [three_d_viewport.rs](../../src/tests/three_d_viewport.rs). Specific implementation tests/commands, source fixtures and measured platform support are future authorized work, not PASS evidence here. No CPU admission, tests/build, GPU/native/GUI or performance experiment is executed for this document.

## 10. Selected decisions and remaining proof

The former eight OPEN mechanism blocks are **reconciled into the architect's SELECTED and independently adopted S1 technical contract**, not left for Actual to choose. These design decisions are binding at S1 only; **implementation and proof are not admitted** by their adoption.

| Former technical issue | Current PRIMARY-selected decision | Remaining evidence class |
| --- | --- | --- |
| CPU owner and public ABI | Exact begin/verify/finish family and opaque PRIVATE-field job/result; result non-Clone, finish by value; one FAB worker. | Implementation/type surface and compile-time ownership proof. |
| CPU binding/issuer | Short live UI sampler/source binding; scalar slot/generation, policy/captures/scale/limits; private inert ContextId permitted solely for issuer comparison. | No live resource reachability, exact live key/currentness and Arc round-trip. |
| Proof and accounting | ONE original ordered kernel; ONE scalar-binding canonical digest; original actual certificate/verified metadata/work footprint; checked CPU negative-BLUE. | Original SHA/summary/work/refusal and synchronous caller differential tests. |
| Cancellation and finite transport | AtomicBool/nonwrapping epoch; active1/latest-pending1/READY1; bounded deterministic checkpoints through all variable work; no UI join. | Finite cancel/prelude/sort/cleanup bounds, races and nonblocking behavior. |
| Trusted finish | Begin captures optional prior CPU referents/key metadata with no retained controlled lease; worker performs exact reuse/conversion before proof. Finish freshly validates the same predecessor plus Context/source/sampler/Device/limits, consumes HAL result once and uses UI lease/current registry, no full reproof. | Exact prior-Arc reuse/new conversion, stale/foreign predecessor and temporal refusal, resource/error order and shortness. |
| Completion wake | App-owned UiWakeHandle from AppContext::ui_waker; wake() emits existing UserEvent only; native absence/hidden retention/close-unmount policy selected. | Actual native injection, memory ordering/lost-wake/lifecycle and idle/restore proof. |
| Resource admission and UI transaction | Existing FAB IngressLimits + HAL actual hard/policy quotas, all CPU/GPU/old-front overlap; UI validates full selected source/mount/target before viewport request. | Actual byte/work custody, before-work short preflight, remaining upload/admission cost and rollback. |
| Conformance | Section 9 source/type/differential/cancellation/native/input/N1/N4 and stage-time proof. | NOT RUN; no backend/native acceptance inferred. |

### 10.1 Pending source/implementation obligations, not new mechanism choices

- **PROOF-373-TYPES:** actual CPU job/result and send-only wake representation satisfy selected ownership; retain only inert ContextId, exclude any non-Send+Sync/resource-bearing type instead of unsafe transfer.
- **PROOF-373-ORDER:** realize short begin/deferred worker conversion/full original kernel/finish ordering without changed SOURCE refusal precedence or old synchronous behavior. Original accounting is not replaced by new type sizes.
- **PROOF-373-CAPTURE:** prove begin's short optional predecessor lease/CPU-source clone/key capture and controlled-lease release; worker's complete private_reusing match/new conversion before unchanged proof; exact chosen private Arcs through verify/finish; same live predecessor validation at finish and stale/foreign/mismatch refusal. Charge actual prior-reference overlap without double-counting physical allocations; no lease transfer or Arc-law weakening.
- **PROOF-373-FINITE:** demonstrate actual CPU/work/reservation overlap and checkpoint/teardown bounds, including short before-work begin checks without hidden scans; no arbitrary new quota or unchecked retained-byte declaration.
- **PROOF-373-FINISH:** current Device/key/source/certificate/previous validation, one-use result/lease/registry transition, refusal/rollback and remaining UI material/geometry/upload costs.
- **PROOF-373-WAKE:** actual native proxy attachment and no-wake manual constructor; release/acquire completion slot, visible/hidden/restore/close/unmount behavior and legal UI consumption. Any precise unresolved mounted-lifecycle issue is reported, never filled by another scheduler/callback/input path.
- **PROOF-373-NATIVE:** real supported App/input/old-front/N1/N4 outcome and predeclared stage measurements; finite source tests do not imply physical display or universal scheduling latency.

Exact Rust lifetimes, internal field layout and typed error-enum syntax implement this selected contract; they are not alternative architectural authority. These PENDING obligations prevent implementation/native success claims. Any source-level contradiction requiring another technical decision must return to PRIMARY; this document gives Actual no right to change the chosen names, owner split or acceptance law. Empirical proof is future execution, not a fabricated prerequisite already passed.

### 10.2 Attributable selection record

On 2026-11-05 PRIMARY Daedalus issued `HAL-373-S1-TECHNICAL-CONTRACT-CLOSURE-01`, following source qualification of the corrected worker draft. It selects the exact APIs, result consumption, inert private ContextId, scalar canonical digest/original accounting, finish checks, AtomicBool/epoch cancellation, READY1, named native wake and existing finite quota owners now recorded here.

The initial UI-frame/no-worker design remains superseded. Earlier claims that all API/issuer/wake mechanisms were still unselected were replaced by this decision record and selected table. Existing source facts and correctness obligations were retained. That selection recorded an **S1 technical candidate only**; it made no constitutional/SPEC amendment, adoption, source change or implementation grant. HAL372 and unrelated consumer/UI/source drafts remained unchanged.

Same review, 2026-11-05: PRIMARY's `HAL-373-S1-PREDECESSOR-CAPTURE-COHERENCE-CORRECTION-01` added `previous: Option<&PbrMipChain3D>` to begin while retaining same-predecessor validation at finish. This superseded the earlier predecessor absence at begin: exact old private referents may be needed BEFORE worker verification. The selected remedy was short UI key/CPU-reference capture, worker-side exact private_reusing and fresh final live validation; every other selected S1 contract and the then Draft/Inactive status remained unchanged at that review stage.

### 10.3 PRIMARY Daedalus 2026-11-05 — independent S1 adoption

The delegated architectural reviewer issued `HAL-373-S1-INDEPENDENT-ARCHITECTURAL-ADOPTION-01` after independently reviewing the complete 271-line candidate at `de229072966dce92dbe026b52c9f358e9038fe10`, SHA-256 **`f75dedf03062df48e53375522d49507354afc74c740b9fd90ef5f9d33fc13787`**, its exact implementation-source boundaries and superior accepted authority. Under JC's existing architectural delegation, the independent architectural review qualifies the technical design and adopts it as **Adopted / Active / Binding [S1 technical contract only]**. JC retains constitutional supremacy, product control and final veto; this does not claim JC personally reviewed the technical text.

The adopted scope is exactly the selected API, owner, cancellation, wake, resource and proof-obligation contract above: one FAB CPU worker with active1/latest-pending1/READY1; one unchanged HAL mathematical verifier; short begin with optional predecessor CPU-Arc/key capture and no retained controlled lease; worker-side exact reuse/conversion/proof; opaque HAL-only non-Clone result consumed once by short live Context finish with the same predecessor/source/sampler/generation/Device guards; unchanged synchronous source law, original digest/work/metadata footprint and exact private Arc associations; App-owned send-only native notification; and truthfully finite CPU/GPU/old-source overlap. No new algorithm, alternate ingress, resource transfer to the worker or semantic authority is selected by this adoption.

This is **S1 normative technical adoption only, NOT code, behavior or proof admission**. It is no constitutional amendment, HAL355 baseline/renderer/profile exception or weakening of HAL355/R024/R028/HAL370 and other superior source/target/Device rules. S2 source engineering still requires PRIMARY's separate explicit dispatch; compiler/type/source/differential tests remain unperformed. S3 producer/backend qualification and S4 native/performance/JC acceptance remain OPEN. All seven PROOF-373 categories in section 10.1 remain PENDING. HAL372, Fabiana and foreign active documents are unchanged; no runtime capability, resolved UI freeze or observed display is claimed.

## 11. Authority and compatibility matrix

| Current authority / evidence | Preserved boundary |
| --- | --- |
| [HAL002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md) / [002A](SPEC-HAL-002A-Constitution-Amendment-Guidelines.md), supreme/permanent | Retained source/semantic/phase/ID sovereignty; no second Context3D/renderer/event loop or constitutional change. Inert ContextId is private identity only. |
| [HAL355](SPEC-HAL-355-Native-3D-Rendering-Substrate.md), binding | Actual Context/Device/generation/resource leases and limits, target-local current/last-good, queue-safe retirement and incompatible-front withdrawal. |
| [R024](SPEC-R-024-Typed-PBR-Metallic-Roughness-Materials-and-Textures.md), Adopted/Binding | Exact original source/frame/normal certificates and section 8.2.4 source/host versus supported-backend proof boundary; no source repair or invented GPU theorem. |
| [R028](SPEC-R-028-Texture-Sampling-Quality-and-Rendering-Conformance.md), Adopted/Binding section 6 | Complete common-UV/scale/filter/moment proof and exact still-live dependency reuse; pure CPU split and cancellation change no original acceptance rule. |
| [R027](SPEC-R-027-HDR-Scene-Color-and-Tone-Mapping.md) / [HAL370](SPEC-HAL-370-Opt-In-3D-Visual-Profile-Admission.md), binding | Full radiance/profile/actual role/capability and target rules remain after CPU proof; no shader/alpha/N/ceiling modification. |
| [HAL042](SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md) / [HAL354](SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md), binding affected clauses | Existing App event/frame authority and bounded synchronized state intake. New named send-only notification uses canonical ingress, no extra phase or worker UI mutation. |
| [HAL021](SPEC-HAL-021-Animations.md), binding | One engine time/Timeline owner; no CPU proof timer, new clock or extra advance. |
| [HAL309](SPEC-HAL-309-Documentation-System.md), adopted | This independent S1 technical adoption, later S2 code implementation, proof/test, S3 qualification and S4 native observation remain distinct. |
| [PM000](SPEC-PM-000-Pathology-and-Mistake-Prevention-Series.md), pathology framework; [PM021](SPEC-PM-021-Telemetry-Polling-Is-Not-Animation.md), Proposed record | Symptom/owner discipline and factual update-versus-paint warning; no proposed PM measurement/polling example is wake/adoption authority. |
| [HAL372](SPEC-HAL-372-Source-Qualified-3D-Object-Reveal.md), Draft/Inactive | Every source-group and reveal coverage/depth/shadow technique decision stays open. No VFX/hover/outline or semantic capability is adopted here. |

## 12. Truthful adoption and readiness status

This documentary unit records the independently adopted S1 API/ownership contract and still-pending source-resolved implementation/empirical obligations. The binding design is **one FAB CPU worker, one exact HAL proof, opaque one-use result, short live Context finish and App send-only native wake**. Those selections are no longer an open mechanism menu.

HAL373 is **Adopted / Active / Binding [S1 technical contract only]**, by section 10.3's independent PRIMARY decision under JC's retained veto. S2 implementation permission, public executable APIs, compile/test/build/type/differential results, worker/consumer/wake integration, UI timing, S3 producer/backend qualification and S4 native/JC acceptance are **NOT GRANTED / NOT EXECUTED** by this documentary adoption. The seven PENDING proof categories remain explicit. No claim that the native freeze is fixed; no S2 execution or autonomous follow-up before PRIMARY's separate engineering dispatch.
