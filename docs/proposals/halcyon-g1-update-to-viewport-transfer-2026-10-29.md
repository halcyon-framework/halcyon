# HAL-G1 Public Update-to-Viewport Transfer — PROPOSED / INACTIVE

## Pre-Flight

- Objective: correct only this inactive proposal's exclusive linked writer, bounded APP-owned result lifetime across removal, and closed typed outcomes under HAL-G1-PROPOSAL-REVIEW-CORRECTION-01; preserve the eight historical authored decisions; no implementation or adoption.
- Governing material reviewed: HAL-002/002A, the relevant HAL-021/042/266A/295A/354/355/356/357 clauses, HAL-018/190 status and HAL-309 documentary classification.
- Governing authority and status: HAL-002 Foundational; HAL-002A Permanent; HAL-021 Binding; HAL-042 Implemented baseline with its separately declared binding extension and pending implementation testimony; HAL-266A/295A Adopted / Binding; HAL-354 Binding; HAL-355/356/357 Adopted / Binding. HAL-018 and HAL-190 remain Draft; proposed 363/364 text remains inactive.
- Authority change, if any: none. Sections 5–7 contain proposed future additive normative text only. No accepted document is modified, superseded, activated or reinterpreted by this file.
- Target layer and existing state verified: halcyon 0.227.9-beta, master at 52a638bd; the sole untracked path at correction entry is this existing proposal, 418 lines / 39796 UTF-8 bytes, SHA-256 bb6c84f716c3b1d208d60dec633a0959f8c6d68346cb40154c859e1aad54be5d. Current owner sources and all 21 protected hashes were rebound before correction.
- Owned mechanisms and files: modify only docs/proposals/halcyon-g1-update-to-viewport-transfer-2026-10-29.md. Every existing SPEC, PROJECT-ENTRY, source, test, manifest, configuration and other document is protected byte-exact.
- Named invariants: HAL-002 phase separation, sole WidgetTree ownership, stable IDs, no peer references or async UI writes; INV-266A-001/003/005/014; INV-354-FRAME-1/5; HAL-355 complete immutable tuple and requested/committed separation; INV-356-OWNER/CAMERA-ONLY/IMMUTABLE-VIEW/TIME; proposed paired INV/FORBID rules in sections 5–7.
- Forbidden behavior: peer/tree borrow by a producer; inferred targets; post-preparation semantic writes; another phase/update/router/clock; partial requests; recycled-ID rebinding; concurrent linked writers or silent overwrite; lost or uncorrelated admitted results; unbounded queues/history/retired tombstones; Unknown substituted for a definitive synchronous result; renderer/domain semantic authority; 3D work in generic 2D rendering; implementation or adoption claims.
- Existing mechanisms inspected and reuse decision: reuse the single Widget::update and Update authority, App/WidgetTree ownership, existing complete checked flat set_request, HAL-266A preparation and scoped read-only status APIs. Current Screen hooks precede timed Update and do not close the source-to-separate-viewport join.
- Relevant external or dependent boundaries: the application owns the declared relation, semantic association and complete authorized input; Viora owns Scene/revisions/collision/Walk and separate G2 settlement. Halcyon owns mechanical transfer, mount safety, cadence and rendering. No Viora policy or file changes.
- Test ownership and placement: no tests now. Section 10 defines future proof at existing App/widget-tree retained-frame, external 3D and canonical public App test surfaces; private/manual order is not public end-to-end proof.
- Exact runnable verification commands and expected proof: the Mac Grip proxy commands in section 11 must show only this existing proposal changed, its complete source/hash/line/byte count, no tracked diff and all 21 protected bindings unchanged. No Cargo, tests, build or launch is authorized.
- Output or artifact completeness boundary: this single corrected self-contained inactive proposal retains section 4's eight decisions verbatim, adds exact constrained interpretation A–C, and propagates it through proposed integration text, ownership/conflict/stage matrices, future proof and separate adoption conditions.
- SemVer and changelog impact: N/A; an inactive proposal changes no product/API behavior, package version, lockfile or changelog.
- Git, history-rewrite, destructive, and external effects: no stage, commit, push, history/metadata mutation or deletion; only this existing untracked proposal is owned for correction. Completion reporting goes to the two explicitly named supervisory chats.
- Out of scope: production or accepted-SPEC edits; activation; new API implementation; Viora/G2/physics; general semantic bus; hierarchy/widget-policy/GPU redesign; new renderer/camera; tests or native proof; successor work after documentary delivery.

## Halcyon Pre-Flight

- Governing SPEC and read status: the full Constitution/002A and the exact current owner/status clauses listed above were reread before drafting; source bindings appear in section 2.
- Widget policy or N/A: the retained producer is interactive only under separately accepted consumer policy; ordinary flat Viewport3D remains mechanical and non-hit-testable.
- Interaction added and policy authority: none; no input, capture, navigation or widget-policy authority is added by this proposal.
- Applicable FORBID rules: HAL-002 no peer references/read-phase mutation/async writes; FORBID-354-CROSS-PHASE-MUTATION; HAL-266A preparation limits; HAL-355 no semantic GPU authority/private scheduler/2D contamination; FORBID-356-RENDERER-CONTROLLER/SECOND-CLOCK.
- Existing framework mechanism inspected: app.rs 1437–1489, 2903–2911, 3175–3184, 9524–9555 and 17608; widget/mod.rs 2421–2585; widget_tree.rs 882–897, 1109–1119, 1160–1202, 2904–2934 and scoped ID/node access; viewport.rs 207–266, 808–924 and 1448–1453. Concrete replacement can preserve tree ID; current status cloning is not an APP-level surviving result mailbox.
- Reinvention risk: no general model bus, second scheduler, caller-owned Widget, second renderer or 3D branch in the generic 2D hot path is authorized.
- Demo/example compliance: no demo; example ownership and manually ordered test evidence do not establish public mounted composition.

## 1. Status, ownership and documentary mandate

- Date: 2026-10-29.
- Author and final owner: JC; JC retains final approval and veto.
- Technical decisions: supplied by Daedalus in HAL-G1-PUBLIC-TRANSFER-PROPOSAL-01; exact corrections A–C supplied in HAL-G1-PROPOSAL-REVIEW-CORRECTION-01.
- Status: PROPOSED / INACTIVE; authority classification draft-intent; Viora G1 readiness remains OPEN.
- Implementation classification: the proposed complete public transfer is absent on the inspected canonical owner surfaces; this file implements nothing and proves neither compilation nor an existing public API.
- Originating project: Viora/G1.
- Existing law remains unchanged until separately accepted coordinated amendments are applied.

This is an inactive amendment packet, not an executable implementation task,
supported API description, adoption record or permission to use the missing link.
It records the authored decisions without selecting architecture or semantic policy
on behalf of JC or Daedalus. No Constitution change is proposed. No Draft is
promoted, including HAL-018, HAL-190, HAL-363 or HAL-364.

## 2. Current source bindings and factual gap

Baseline: master 52a638bd, halcyon 0.227.9-beta. The following full-file SHA-256
bindings were read from the live repository for this documentary unit.

```text
AGENTS.md
  sha256: 66d3a0842f60bf12b34382b20b877a19dfa778e0a2dac972d3c126e3ad6f13a5
PRE-FLIGHT.md
  sha256: 12f1bfecccbac7170a88aaa2d55a5c176686d251b40d25bdeb97258b86087636
docs/ENGINEERING.md
  sha256: 24e9edcccf85d2b0db2f4dac905c943fc234fd217df691e981814c391906b624
PROJECT-ENTRY.md
  sha256: faa3f18bb361b2e6bc59d5b82917bcc19a73682bb545c8932a3380d5245be97c
docs/specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md
  sha256: 8b1c3f3217ecfffb7b06502dce17e70984887f403afba59d023bacfed56f46db
docs/specs/SPEC-HAL-002A-Constitution-Amendment-Guidelines.md
  sha256: f6ab1927a311c5945bc224860d642834d4edde5c3371ead6a0576d8ffb05cc56
docs/specs/SPEC-HAL-021-Animations.md
  sha256: 9525070acf533edff216e610876b88d20fc7c88d73d5aa98f7518cce01a26e6b
docs/specs/SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md
  sha256: 6950bc5d9d4c17559a592b6ea756b7610e3059f55c4f4f4844f674a013d848c0
docs/specs/SPEC-HAL-266A-Per-Target-Custom-Render-Preparation.md
  sha256: bd585b3ef3084fad67ceff03b06806009798f000b2104ca36be8dea726d9d30b
docs/specs/SPEC-HAL-295A-Custom-Render-Pass-Authority-Reconciliation.md
  sha256: fe115aa0e61225ac8e5e2f3162604f4c36b3072fc7640103c049f4646a357ec4
docs/specs/SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md
  sha256: ea8096f9c6ac6c16accd8f8a114a6c17b061e2516b5cc77cc776c8426764486b
docs/specs/SPEC-HAL-355-Native-3D-Rendering-Substrate.md
  sha256: a86cd4f81d04f0fa2a9ee3ca7f7b6f9c20108222c200f97efd8e476158810b2a
docs/specs/SPEC-HAL-356-3D-Camera-Navigation.md
  sha256: b0590eba45de02ba5933f7c97766bd4ebe0702e476fd917469f52fd78dfa4fff
docs/specs/SPEC-HAL-357-Shared-3D-Spatial-Domain-Composition.md
  sha256: 2288f2c325c6f4a145a694420ea6d583afdce91ad8184a45787ee9a3bccd451c
docs/specs/SPEC-HAL-018-App-Framework.md
  sha256: dee790ac3bdc64f0b3d4d10bd98542df4d26eff5bd9b94df3144343b9f43c69f
docs/specs/SPEC-HAL-190-Authority-Projection-and-Composite-Widget-Coordination.md
  sha256: 16d7d8da4db3fcfe922b0fc29b99690f78e9222310e99a90da94fe540ff6d75b
docs/specs/SPEC-HAL-309-Documentation-System.md
  sha256: 883eabdce15a3b6d145a2de788bcb223a0a86e6c784f7ff8497c93d4ac599fc6
src/core/app.rs
  sha256: 3a050747229508a39f04517de39d75a8f52771e99ce2da9ddf8e703dc1ac1c12
src/core/widget/mod.rs
  sha256: 0864c76fc9fffbc4ff7587f5df43ad05d88748d3c98616555d049a5320973b0b
src/core/widget_tree.rs
  sha256: edc95a498720acd18f2fa911c3c20801d1fc11224b223ebcadc40522eb8d63b7
src/three_d/viewport.rs
  sha256: 1ee0f88c52efa2fef311f518ab12952984f8a5fd202dacf5d4dd176c10b921ae
```

The exact inspected join is:

| Existing surface | Current source evidence | Established limit |
|---|---|---|
| Screen settlement/tree access | src/core/app.rs 9524–9555, 17298 | Runs before the timed widget traversal. |
| Screen retained-value update | src/core/app.rs 8973, 17608 | Has tree access before timed update; rebuild can replace mounts. |
| Timed producer update | src/core/app.rs 1437–1489, 2903–2911; src/core/widget/mod.rs 2697 | Returns unit; the executor extracts invalidation, not a generic owned view publication. |
| UpdateContext | src/core/widget/mod.rs 2421–2585 | Animation/theme/appearance/invalidation only; no peer/tree transfer facility. |
| Complete flat request admission | src/three_d/viewport.rs 808–898 | Public synchronous Result, full checked owned input and equal-value Ok no-op; no current linked-writer admission gate or transfer output channel. |
| Participant preparation | src/core/app.rs 3175–3184; src/core/widget_tree.rs 1160–1202 | Internal later callback, GPU lifecycle/cache only. |
| Status observation | src/three_d/viewport.rs 98–266, 900–924 | Borrowed target wrapper; status can be cloned as owned historical evidence, but these scoped APIs do not provide removal-surviving APP-owned transfer receipts. |
| Mount retirement | src/core/widget_tree.rs 882–897, 1109–1118, 2904–2933; src/three_d/viewport.rs 1448–1453 | Raw slots recycle; concrete replacement can preserve tree ID; unmount retires targets. |

The missing current junction is a public, canonically invoked owner transfer after
the single timed traversal releases widget borrows and before layout/preparation.
This bounded absence does not deny arbitrary Rust value sharing. Neither a
consumer requirement, a direct setter call nor manual test order admits that link.

## 3. Responsible owner matrix

| Concern | Sole responsible owner | Boundary |
|---|---|---|
| Final authority/adoption | JC, with Daedalus supervisory review | Executor cannot adopt or resolve policy gaps. |
| Source/target relation and semantic association | Application/Screen | Explicit declaration of one qualified source and one qualified target; no inference by Halcyon. |
| Semantic camera/view derivation | Retained application/widget producer under its accepted policy | Exactly one engine-timed update; no renderer/controller migration. |
| Aggregate result-capacity admission | Application declares the bound; canonical APP-level mechanical link/result owner enforces it | Explicit strictly finite positive aggregate reservation maximum at application admission; no guessed or unlimited default. |
| Link admission, exclusive request writer and mechanical cutoff | Existing canonical App/WidgetTree Update owner | Explicit qualified link, reject incompatible active ownership, one cutoff; only this owner connects separate mounted identities. |
| Reserved transfer result and application readback | Canonical APP-level mechanical link/result owner | One reserved result slot per admitted link, bounded by the application maximum; survives both mounts and Screen; exact link identity and consumption required. |
| Widget instances and mount lineage | WidgetTree | No producer/target owns or retains another Widget or tree borrow. |
| Complete flat request validation | Existing checked Viewport3D request boundary | Engine-qualified linked transfer uses the same checks; direct public setter remains legal only for unlinked mounts and after lawful link retirement. |
| Per-target preparation and front publication | HAL-266A/HAL-355 participant and renderer owners | Consume authorized immutable input; no new semantic derivation. |
| Prepared target status use/current semantic association | Application/Screen | Next lawful tree boundary and owned historical copy; distinct from APP-owned transfer-result readback surviving Screen or mount removal. |
| Scene/collision/Walk and G2 settlement | Viora application | No new Viora semantic state or repair in Halcyon. |

## 4. Daedalus-authored decisions retained intact

The following eight decisions are the supplied contract. They remain proposed and
inactive here; their inclusion establishes no runtime capability.

1. OWNER: Halcyon App/WidgetTree existing canonical Update owner owns the opt-in source-to-target transfer. It is the only agent authorized to connect two separately mounted widget identities. An application/Screen explicitly declares which ONE mounted producer and ONE ordinary flat Viewport3D recipient participate, with typed stable tree identity and mount-lifetime qualification. There may be no inferred relation by sibling order, last active viewport, layout position or packet content. No widget owns or retains another Widget.
2. PUBLICATION: During precisely ONE engine-timed Widget::update(dt), the identified source can supply a COMPLETE immutable already-authorized flat mechanical request: exact source and target qualified identities, monotonically checked view revision, immutable ViewDescriptor3, complete RenderSnapshot, complete ModelState, exact sample count and correlation. No partial fields, shared mutable domain model or render-time callback. Source may only publish OWNED values into its own scoped Update authority, not acquire the tree or the target. A request is a candidate, not GPU success.
3. TRANSFER CUT: After the entire existing timed Widget update traversal finishes AND its mutable producer/widget borrows end, but BEFORE this frame's Layout and HAL-266A custom-render preparation, the existing tree owner completes at most ONE frame-local, explicitly bounded, nonreentrant transfer cutoff under lawful Update authority. It resolves current source/target mount and configured link; verifies recipient is the independently tree-owned ordinary flat Viewport3D; invokes its existing full checked set_request once with complete immutable input. No second update, structural edit, new frame phase, async UI mutation, Timeline access, preparation-side semantic fetch or private clock. Transfer processing is engine-owned, never a consumer widget callback.
4. BUDGET/CONFLICT: At most one live producer binding per target and at most one complete pending publication per live link per frame; no unbounded per-frame queue or persistent history. Binding admission reserves bounded storage for its complete immutable request and typed result. An unbound, competing, retired, wrong-type, saturated or stale source/target cannot be accepted silently or resolved last-writer-wins. Same-value/revision publication is a no-op with no renewed GPU work; a genuinely newer qualified source produces one checked setter request. Actual finite HAL-355 resource budgets remain independently mandatory; engine link allocation cannot multiply those limits covertly.
5. LIFETIME/RESULT: Producer/target identity includes mount/lineage, not only recyclable NodeId or visible ID. Replacement or unmount BEFORE cutoff refuses the old transfer; no retarget to a replacement. Link retirement prevents later publication, while previously committed front and failed last-good state remain truthful to their ORIGINAL source and must not be presented as current new application semantics. Setter acceptance, renderer target preparation, committed front and actual display are distinct stages. Every actually admitted publication must reach an observable typed transferred/rejected/stale/retired/unknown settlement under its original source/link identity, not disappear in best-effort UI intents. A failure cannot silently fabricate a viewport commit or undo already admitted independent Scene state.
6. RETURN: Application/Screen reads mechanically prepared target status only at its NEXT ordinary lawful tree-access boundary, using scoped ID lookup/downcast and OWNED cloned status + copied SurfaceId/target-metrics/tuple evidence. The absence of a same-frame post-preparation Screen callback is NOT a new blocker. Any copied result is historical until source/mount/target/current semantic association is checked by the application at use. FailedWithLastGood remains OLD committed truth. No direct post-preparation callback and no status borrow retained across phases.
7. ZERO-USE/COMPATIBILITY: Without an explicitly active link, ordinary core 2D work and flat 3D consumers preserve existing behavior/structure, including no new 3D branch in 2D rendering. Existing direct Screen-set Viewport3D requests remain legal. This new opt-in link must not re-interpret HAL-355 structural/model/view revisions, use HAL-357 domains for flat consumers, or require any new renderer resource/queue/timing mechanism. The engine can expose a generic phase-limited immutable value-transfer facility where required, but its initial admitted consumer is ONLY the mechanically checked ordinary flat Viewport3D request. It is NOT a general semantic event bus or cross-widget mutation license.
8. FUTURE PROOF: Mount separate real producer and viewport under ordinary canonical App::run, route capture/input through actual Halcyon, trigger timed update with frame dt and a changed complete view; show that same frame's actual preparation commits EXACT matching qualified new request (not previous frame). Prove same-value no work; wrong/superseded source, repeated NodeId/replacement/unmount, competing publisher, failed setter, invalid target, source after same-frame cutoff, zero-area/retired target, and previously compatible last-good truth without stale rebind. Prove mount lifetime and returned owned status under ordinary Screen boundary. Public external consumer proof must not use private APIs or manual call-order shortcuts; separate engine internal tests own phase/lifetime cutoffs. Native Mac actual presentation later remains separate and NOT RUN now.

### 4.1. Author-supplied correction and constrained interpretation — INACTIVE

Correction unit: HAL-G1-PROPOSAL-REVIEW-CORRECTION-01, 2026-10-29. The eight
numbered decisions above are retained as exact historical authored text. The
following author-supplied corrections constrain their proposed future meaning;
they do not activate the packet or alter accepted authority.

**A. ONE WRITER**

While a mounted Viewport3D target is explicitly linked to the Update transfer, the engine MUST mechanically enforce ONE request-writer authority for that target and mount lifetime. The only allowed changed complete request during this link is the canonical, owner-qualified HAL-G1 cutoff transfer. Existing direct Screen-driven public set_request remains completely legal for UNLINKED mounts, and may resume only after this link is legally retired; it MUST NOT silently replace, race, or become an alternative writer for a LINKED recipient. An attempted direct public set_request while linked MUST synchronously return an explicit typed exclusive-writer refusal without modifying requested/committed/target state, even if same value. The linked transfer uses the SAME existing checked semantic/structural/view/target validation with engine-qualified source authority; no validation bypass. The engine MUST check conflicts at link activation and reject incompatible existing active ownership, rather than letting timed Update overwrite another already-active writer. Old already committed compatible fronts may remain truthful under their original tuple only; link activation never reattributes them. This is an opt-in recipient-admission condition; no unlinked API or renderer behavior change. Do not choose how to implement/authenticate the engine-only caller, public error representation or data structure in this documentary task. If an actual public API conflict prevents the above contract, identify it for Daedalus, never silently relax exclusivity.

**B. RESULT OWNER AND CAPACITY**

The canonical APP-level mechanical link/result owner (not an originating Widget, Screen, renderer, shared global or UI intent queue) MUST retain each admitted transfer's original source/link/mount/correlation and one terminal typed result independently of BOTH Widget lifetimes and Screen lifetime. Result readback is available to a lawful application owner even when the originating Screen or either mount has disappeared, using that exact link identity. The application explicitly supplies a strictly finite positive aggregate maximum of simultaneously live/unconsumed result reservations at application admission; there is NO implied unlimited or guessed numeric default. Every admitted link reserves one result slot against that app-scoped bound BEFORE it can admit a publication. Each link has at most one pending candidate and ONE unconsumed result; a later candidate MUST be explicitly refused (with an observable reason if the reader exists) until the previous result is actually consumed; it cannot overwrite the previous result. Retired links retain their existing reserved result slot until lawful application-owner consumption or final application shutdown, not a separate unbounded tombstone list; saturation refuses new link admission, never silently drops an earlier result. On source or recipient replacement/unmount the engine stops future admission and settles its admitted candidate as Stale/Retired under the original identity without targeting the successor; previously issued transfer result remains readable to the application after the original Screen goes away. Application shutdown ends the in-process mechanical guarantee with explicitly classified shutdown settlement as far as that running application can observe; NO persistence, post-process delivery or external observation is implied. No indefinitely accumulating app memory or silent close is permitted. This mechanical result obligation is separate from Viora's G2 semantic accepted-command settlement, which is not delegated to Halcyon.

**C. CLOSED OUTCOME LANGUAGE**

The set of observable transfer outcomes MUST explicitly distinguish AcceptedForCutoff (a not-yet-settled candidate, NOT success), Transferred (set_request returned success), Unchanged (complete equal no-op), Rejected (known setter error or known invalid request), Stale (source/link/target qualification changed), Retired (owner lifetime ended), and Indeterminate (only actual source-qualified inability to establish a mechanical outcome, never a substitution for a known synchronous result). The words are categories for the PROPOSAL, not public Rust API spellings. No 'Unknown' may classify successful/failed synchronous set_request ambiguously: its Result is definitive. Any genuinely indeterminate result MUST retain original identity/cause, forbid blind replay and prohibit success/display claims. No-op gets an explicitly typed consumable outcome; a refused new candidate cannot erase the previous retained outcome. Keep renderer request/prepare/commit/presentation stages separate.

Accordingly, historical decision 5's "unknown" is not an operative outcome category:
only the qualified Indeterminate category in C applies, and never to a known
synchronous setter Result. Decision 7's direct-setter legality applies to UNLINKED
mounts, resuming only after lawful retirement under A. Decision 6's next-Screen
return is prepared-target observation, not the surviving transfer-result owner:
B requires independent APP-owned result readback even after that Screen disappears.
One reserved slot is retained under the same aggregate bound across retirement;
the contract cannot be satisfied by a lost UI intent or an unbounded tombstone list.
Existing mounted concrete type and mount lineage MUST be requalified at the cutoff
even if replace_widget_only preserves the TreeWidgetId.

No caller-authentication mechanism, public Rust error spelling, data structure,
new implementation topology or numeric capacity is selected here. Current source
has the public synchronous checked setter, but has no admitted linked-writer gate
or APP-owned transfer-result facility. This proposed conditional admission change
is not an implemented capability or proof that the chosen mechanism compiles.
Viora G1 readiness remains OPEN; adoption remains blocked pending independent
review of this corrected inactive packet.

## 5. Exact proposed additive text for HAL-354

Proposed placement: append the following subsection, titled "Mounted immutable
Update publication transfer", to HAL-354 section 4.1, "Update phase",
immediately after the existing paragraph ending "state mutation." at lines
347–354 of the bound source. Retain all existing text, including FRAME-1/5 and
FORBID-354-CROSS-PHASE-MUTATION. The following is proposed normative text only.

### Mounted immutable Update publication transfer

**INV-354-G1-OWNER / FORBID-354-G1-INFERRED-PEER.** The canonical App/WidgetTree
Update owner MUST execute an opt-in transfer only for an application/Screen-declared
relation naming one mounted producer and one separate ordinary flat Viewport3D.
The relation MUST use typed stable tree identity qualified by current mount and
lineage. Sibling order, active viewport, geometry and payload content MUST NOT
select or reinterpret either endpoint. No Widget may own, retain or borrow a peer
Widget or WidgetTree through this capability.

**INV-354-G1-EXCLUSIVE-WRITER / FORBID-354-G1-CONCURRENT-WRITER.** An explicitly
linked Viewport3D mount MUST have exactly one engine-enforced request-writer
authority. Link activation MUST reject incompatible existing active ownership.
Only the canonical qualified cutoff transfer may supply a changed complete request
while linked; every direct public set_request attempt, including an equal value,
MUST synchronously return an explicit typed exclusive-writer refusal without
modifying requested, committed or target state. The engine-qualified transfer
MUST use the same existing semantic/structural/view/target validation with no
bypass. Direct Screen-driven requests remain legal for UNLINKED mounts and may
resume only after lawful link retirement. Activation MUST NOT reattribute a
compatible old committed front. Caller authentication, public error representation
and storage are not selected by this proposed contract.

**INV-354-G1-COMPLETE / FORBID-354-G1-PARTIAL-OR-MUTABLE.** During its single
engine-timed Widget::update(dt), the bound producer MAY supply one complete OWNED
immutable candidate containing exact qualified source/target/link identity,
correlation, checked view revision, ViewDescriptor3, RenderSnapshot, complete
ModelState and sample count. The source alone owns already-authorized semantic
derivation. Partial patches, mutable domain-state sharing, deferred semantic
callbacks, peer access and renderer-time derivation MUST NOT enter this boundary.

**INV-354-G1-CUTOFF / FORBID-354-G1-SECOND-PASS.** After the whole existing timed
widget traversal and all its mutable widget borrows end, the existing tree owner
MUST finish at most one bounded nonreentrant frame-local cutoff before Layout,
while still inside the existing Update authority. Traversal completion is not
completion of that enclosing Update authority: the cutoff completes publication
within it, after which inputs are immutable through Layout, preparation and paint.
The owner MUST resolve the declared current mounts and link, verify a separate
ordinary flat Viewport3D recipient, and invoke its existing complete checked
set_request once for a changed eligible candidate. It MUST NOT rerun update,
derive another semantic value, access Timeline, mutate structure, call consumer
code to process transfer, introduce another phase/clock/router, or write
application state after preparation.

**INV-354-G1-BOUNDED / FORBID-354-G1-LAST-WRITER-WINS.** At most one live producer
binding may address a target, and at most one complete pending publication may
occupy a live link in one frame. At application admission, the application MUST
explicitly supply a strictly finite positive aggregate maximum of simultaneously
live/unconsumed result reservations; no unlimited or guessed numeric default is
permitted. The canonical APP-level mechanical link/result owner MUST enforce that
bound. Each admitted link MUST reserve one result slot against it, and bounded
complete-request storage, BEFORE publication admission. A link MUST have at most
one pending candidate and one unconsumed result. A later candidate MUST receive
explicit refusal, with an observable reason if its reader exists, until the
previous result is actually consumed. Neither pending input nor retained result
may be overwritten. Unbound, competing, retired, wrong-type, saturated or stale
attempts MUST be explicitly refused according to their known cause. Saturation
MUST refuse new link admission rather than drop an earlier result. No unbounded
queue, persistent revision history or separate unbounded retired-link tombstone
list is permitted. Existing finite HAL-355 limits remain independently binding;
link storage cannot covertly multiply them.

**INV-354-G1-LIFETIME / FORBID-354-G1-RESURRECTION.** Endpoint qualification MUST
distinguish current mount/lineage and concrete mounted type from recycled NodeId
slots, visible IDs and concrete replacement at a surviving TreeWidgetId.
Replacement, unmount or retirement before cutoff MUST stop future admission and
settle the admitted candidate as Stale or Retired according to its actual cause,
under its original source/link/mount/correlation, without targeting a successor.
Retirement MUST prevent later publication and MUST NOT change the provenance of
an already committed or failed last-good front. The APP-level result obligation
MUST survive both Widget lifetimes and the originating Screen lifetime.
Retired links MUST retain their existing reserved result slot under the aggregate
application bound until lawful application-owner consumption or final application
shutdown. A previously issued terminal result MUST remain readable after removal;
retirement MUST NOT overwrite it. No successor may inherit the original result
or an old front as current new semantics.

**INV-354-G1-SETTLEMENT / FORBID-354-G1-LOST-PUBLICATION.** The canonical APP-level
mechanical link/result owner, independently of Widgets and Screen, MUST retain
each admitted candidate's original source/link/mount/correlation and exactly one
terminal typed result for lawful application-owner readback by that exact link
identity. The following closed categories are proposed meanings, not Rust API
spellings:

| Category | Exact mechanical meaning |
|---|---|
| AcceptedForCutoff | Admitted pending candidate; not settled and not success. |
| Transferred | Changed eligible request's checked set_request returned success; not renderer preparation or commit. |
| Unchanged | Complete equal-value/equal-revision no-op; explicitly typed consumable result with no renewed GPU work attributable to repetition. |
| Rejected | Known setter error or known invalid request, retaining the actual reason. |
| Stale | Source/link/target qualification changed. |
| Retired | Owner lifetime ended, retaining the actual retirement cause. |
| Indeterminate | Actual source-qualified inability to establish a mechanical outcome, retaining original identity and cause. |

Every AcceptedForCutoff candidate MUST reach one of the six terminal categories.
A synchronous set_request Result is definitive: success or known rejection MUST
NOT be labelled Unknown or Indeterminate. A genuinely Indeterminate result MUST
forbid blind replay and all success/display claims. An immediate refusal of a
new candidate MUST NOT erase a pending candidate or previously retained result.
Transfer admission, setter success, per-target preparation, committed publication
and actual display MUST remain separate. Failure MUST NOT fabricate a viewport
commit, silently lose an admitted publication or undo independently admitted
application Scene state.

**INV-354-G1-RESULT-OWNER / FORBID-354-G1-SCREEN-BOUND-RECEIPT.** Transfer-result
readback MUST be available to the lawful application owner after either mount or
the originating Screen disappears. No originating Widget, Screen, renderer,
shared global or best-effort UI intent queue may own this guarantee in place of
the canonical APP-level mechanical owner. A result MUST remain unconsumed until
actual lawful application-owner consumption; its slot MUST NOT be treated as
free merely because a mount or Screen was removed. Final application shutdown
ends the in-process guarantee: unsettled admitted candidates MUST be classified
Retired with shutdown cause as far as that running application can observe;
already terminal results retain their original meaning. No persistence,
post-process delivery or external observation is implied, and no silent close
or indefinitely accumulating application memory is permitted. This mechanical
obligation does not settle Viora G2 semantic accepted commands.

**INV-354-G1-RETURN / FORBID-354-G1-CROSS-PHASE-STATUS-BORROW.** Application/Screen
MUST observe prepared target status at its next ordinary lawful tree-access
boundary through scoped lookup/downcast, clone the owned status and copy the
surface/target-metrics/tuple evidence, then end the tree/viewport borrow.
Observation MUST retain original source/link correlation and distinguish requested
from committed state. It remains historical until the application verifies the
source, mount, target and current semantic association at use. No direct
post-preparation callback or same-frame post-preparation Screen hook is added.
This prepared-status observation MUST NOT substitute for APP-owned transfer-result
readback, whose original identity and bounded lifetime survive Screen/mount removal.

**INV-354-G1-ZERO-USE / FORBID-354-G1-GENERAL-BUS.** Without an active explicit
link, ordinary core 2D and flat 3D behavior/structure MUST remain unchanged. Generic
2D rendering MUST acquire no 3D branch or resource work. Existing direct Screen-set
requests remain legal for UNLINKED mounts and resume only after lawful retirement;
linked attempts obey INV-354-G1-EXCLUSIVE-WRITER even when equal. Any generic
phase-limited immutable transfer machinery
used for this contract admits ONLY the mechanically checked ordinary flat
Viewport3D request as its initial consumer; it confers no general semantic-event
bus, arbitrary cross-widget mutation or application-domain authority.

## 6. Exact proposed additive text for HAL-266A

Proposed placement: append the following paragraphs to INV-266A-014, after its
existing text at lines 705–710. Retain that existing text and INV-001/003/005.

**INV-266A-G1-RECIPIENT-CUTOFF / FORBID-266A-G1-PREPARATION-FETCH.** For a changed
eligible complete flat request supplied by a separately mounted producer during
the same frame's single timed Widget update, the canonical App/WidgetTree owner
MUST complete the HAL-354 mounted immutable publication cutoff before Layout and
before this target's preparation. Its checked setter transfer MUST occur within
the existing Update authority after producer borrows end, with exclusive qualified
writer admission and requalified current concrete type/mount, even at a surviving
tree ID. Only the canonical linked cutoff may change the linked request; a direct
public setter attempt while linked MUST receive synchronous typed exclusive-writer
refusal with no requested/committed/target mutation. The linked transfer MUST use
the same full validation without bypass. Preparation MUST consume that exact
accepted immutable request and revision in the same admitted frame, rather than
the previous frame's value. Preparation MUST NOT fetch a producer, poll a shared
semantic model, invoke a semantic callback, sample Timeline, derive a replacement
view or write another widget/application state.

**INV-266A-G1-STAGE-TRUTH / FORBID-266A-G1-FALSE-SAME-FRAME.** Same-frame transfer
does not guarantee that preparation or display occurred. Deferred layout, inactive
or zero-area targets, admission failure, retirement and compatible last-good
failure MUST retain their actual stage and original qualified provenance.
Requested admission, per-target preparation, committed publication and display
MUST remain distinct. When ordinary preparation proceeds, its final immutable
metrics and existing target-local failure/retirement rules remain unchanged.
A missing same-frame post-preparation Screen callback MUST NOT cause a second
update or phase; owned prepared-target observation returns at the next ordinary
Screen tree boundary. Transfer results instead remain with the bounded canonical
APP-level link/result owner and remain readable by exact link identity after
Screen or mount removal. Its application-supplied finite positive aggregate cap,
reserved slot, consumption, retirement and shutdown rules in HAL-354 remain
mandatory. AcceptedForCutoff is pending; Transferred, Unchanged, Rejected, Stale,
Retired and narrowly qualified Indeterminate are terminal transfer categories,
not renderer stages. The synchronous setter Result MUST remain definitive;
preparation failure cannot turn it into Unknown or Indeterminate or rewrite it.

## 7. Exact proposed HAL-355 scope clarification

Proposed placement: append the following clarification immediately after HAL-355
section 11.2 "Request Admission", retaining its existing text at lines 1245–1259,
all requested/committed rules, and the zero-3D/2D structural-absence contract.

**INV-355-G1-CHECKED-COMPATIBILITY / FORBID-355-G1-REVISION-OR-DOMAIN-REWRITE.**
An explicitly adopted HAL-354/HAL-266A mounted Update transfer may feed the
existing complete ordinary flat Viewport3D::set_request only. It MUST preserve
HAL-355's structural/model/view identities, equal-revision equality requirements,
monotonicity, atomic request admission, resource limits, target-local preparation,
requested/committed distinction and last-good/retirement truth. It MUST NOT
synthesize HAL-357 domains, fabricate request serials or GPU success, add a
camera/controller to rendering, or require another renderer resource, queue,
timing or scheduling mechanism. A transfer receipt is not a committed tuple.
The seven proposed transfer categories and bounded APP-owned receipt lifetime in
HAL-354 MUST remain separate from renderer request/prepare/commit/presentation;
known synchronous setter results MUST NOT be classified Indeterminate. Status
cloning is historical mechanical evidence, not the surviving receipt owner.

**INV-355-G1-EXCLUSIVE-ADMISSION / FORBID-355-G1-LINKED-DIRECT-WRITER.** For an
explicitly linked target/mount, only the canonical engine-qualified HAL-G1 cutoff
may change the complete request. Link activation MUST reject incompatible active
ownership. Every direct public set_request attempt while linked, even equal,
MUST synchronously return an explicit typed exclusive-writer refusal without
changing requested/committed/target state. The qualified transfer MUST pass the
same existing checked semantic/structural/view/target validation without bypass.
Old compatible fronts retain their original tuple and provenance; activation
MUST NOT reattribute them. Direct Screen-driven requests remain fully legal for
UNLINKED mounts and may resume only after lawful link retirement. This proposed
opt-in recipient condition changes no unlinked API or renderer behavior and
selects no engine-caller authentication, Rust error spelling or data structure.

**INV-355-G1-NO-USE-COST / FORBID-355-G1-2D-CONTAMINATION.** No active link means
the existing direct Screen-set and ordinary flat viewport paths retain their
behavior and structure. Zero-view/ordinary 2D operation MUST acquire no 3D branch,
link-driven renderer work, 3D allocation or hidden subsystem dependency. Unrelated
target/lifecycle work remains governed by its existing owner; an equal publication
must not renew work merely because it was repeated.

## 8. Stage, lifetime and failure matrix

The settlement names below are the seven closed proposed categories in section 5,
not existing API names or implementation claims. Result consumption and APP-level
ownership are normative proposed requirements; their API/storage implementation
is not selected here. Prepared-target status and transfer receipts are distinct.

| Stage or condition | Required mechanical disposition | Observation and semantic limit |
|---|---|---|
| No active link / zero views | Preserve existing path and structural absence; no link-driven 3D work | No transfer or rendering claim exists. |
| Application admission | Application explicitly supplies a strictly finite positive aggregate reservation maximum; APP-level owner enforces it | No unlimited or guessed default; no implied existing admission API. |
| Explicit binding admission | Requalify concrete types/mounts and reject incompatible active writer; reserve one result slot plus bounded request storage before publication | Binding is neither publication nor GPU success; old front keeps original tuple/source. |
| Direct public setter while target linked, including equal input | Synchronous explicit typed exclusive-writer refusal; change no requested/committed/target state | Only qualified cutoff is the linked writer; unlinked direct setter resumes after lawful retirement. |
| One complete source publication during its timed update | AcceptedForCutoff only within reserved capacity under the exact source/link/frame/mount/correlation | Pending candidate is not a terminal result, transfer, preparation or success. |
| Unbound, competing, wrong-type, saturated or known invalid attempt | Explicit typed refusal with actual cause; Rejected for known invalid request, Stale for changed qualification or Retired for ended owner | Never overwrite an admitted candidate or retained outcome; no last-writer-wins winner. |
| A pending candidate or an unconsumed result already occupies the link | Explicitly refuse later candidate, with observable reason if reader exists; preserve original candidate/result | Previous terminal result must actually be consumed before another candidate is admitted. |
| Equal complete value and revisions at qualified cutoff | Unchanged, explicitly typed consumable no-op; no renewed GPU work caused by repetition | No-op certifies neither new preparation nor display; direct linked setter still refuses. |
| Changed eligible candidate at cutoff | Revalidate current concrete type, mount and link; invoke same full checked setter once with engine-qualified authority | Transferred only when setter returns success; no validation bypass. |
| Setter returns known error or request is known invalid | Rejected with original identity and definitive actual reason | Never Unknown/Indeterminate; preserve checked requested/committed law and independent Scene state. |
| Source or target replaced/unmounted before cutoff | Stop admission; settle admitted candidate Stale/Retired according to qualification change/owner end | No successor targeting even when NodeId or TreeWidgetId survives; retain original APP-owned receipt. |
| Link retires or either mount disappears | Stop future link admission; retain existing reserved slot and original terminal result at APP level | Exact-link readback survives both Widgets; retirement cannot overwrite issued result. |
| Originating Screen disappears | Preserve APP-owned original result and exact-link application readback independently of Screen lifetime | Screen removal is not result consumption and cannot silently drop or relabel a receipt. |
| Aggregate result reservation capacity is full | Explicitly refuse new link admission, preserving all existing slots/results | Retired links consume their same reservation until application-owner consumption or final shutdown; no tombstone list. |
| Lawful application owner consumes result | Record actual consumption under exact original link identity; obey live/retired link admission rules | Reading a viewport status or removing a Screen is not result consumption. |
| Final application shutdown | Classify unsettled admission Retired with shutdown cause as far as running app can observe; end in-process retention | Issued terminal meaning stays truthful; no persistence, post-process or external-delivery guarantee. |
| Publication attempts after that frame's cutoff | Explicit refusal of known invalid current-frame admission, retaining original identity; no late transfer | No current-frame AcceptedForCutoff or blind replay; refusal cannot erase an older retained outcome. |
| Deferred layout / no preparation | Preserve truthful transfer settlement and preparation absence | Do not label prior preparation as this frame's exact result. |
| Zero-area/inactive target | Apply existing target inactivity/withdrawal behavior | Transfer acceptance cannot fabricate a committed/displayed front. |
| Compatible render failure | Preserve original compatible committed tuple as FailedWithLastGood | OLD committed truth is not current new application semantics. |
| Preparation commits | Observe exact accepted tuple and current target evidence through existing preparation | Submission/publication is not GPU completion or actual display. |
| Retired target / terminal device | Apply existing withdrawal/retirement; report actual stage | No stale-source resurrection or fabricated success. |
| Mechanical outcome actually cannot be established | Indeterminate only with source-qualified actual inability, original identity/correlation and cause | No substitution for synchronous Result; no blind replay, success or display claim. |
| APP-level result readback after Screen/mount disappearance | Lawful application owner reads the retained terminal result by exact original link identity | Surviving bounded receipt is independent of next-Screen prepared-status access. |
| Next ordinary Screen prepared-status observation | Reacquire current concrete type/mount, clone status and copy surface/metrics/tuple evidence | No retained borrow; application checks current association; this is not receipt consumption. |
| Copied observation after removal/replacement | Retain it only as owned historical evidence | Copy does not self-invalidate or certify a current mount/visibility. |

The APP-level mechanical result owner is mandatory; a next-Screen status clone
alone cannot satisfy removal-surviving settlement. Each admitted link's existing
reserved slot remains charged to the explicit application aggregate bound across
retirement, until lawful application-owner consumption or final application
shutdown. A live link can admit another candidate only after actual consumption
of its prior result and with no pending candidate. No refused candidate may
erase that result, no new link may displace it on saturation, and no separate
unbounded tombstone/history store may accumulate retired identities. These
are supplied contract requirements, not choices of API, data structure,
authentication, persistence or a guessed numeric capacity.

Existing status qualifications remain important: current_prepared_target is the
last prepared surface; target_statuses has no ordinal identity guarantee; copying
Viewport3DTargetStatus retains its borrowed status, while cloning Viewport3DStatus
does not. Stable inactive preparation can retain older metrics. The application
must not convert that evidence into an unproved current-frame/display claim.

## 9. Conflict table and constitutional consistency

| Existing authority | Preserved requirement | Proposed integration and disposition |
|---|---|---|
| HAL-002 / 002A | Sole WidgetTree ownership, explicit IDs/actions, no peer references, no read-phase/async UI writes, existing phase order | Owned values cross only through existing tree owner inside Update; concrete type/mount is requalified even when tree ID survives. APP receipt ownership introduces no peer reference or new phase; no Constitution change. |
| HAL-021 section 6 / 8.2 | One engine time/Timeline advance; source derives immutable owner state | Transfer adds no clock/sample or semantic derivation; enclosing Update completes only after mechanical cutoff. |
| HAL-042 section 6.6 | Existing canonical cadence and immutable inputs after Update | Traversal and cutoff remain inside existing Update authority; no new phase, second tick or render attempt. |
| HAL-266A INV-001/003/005/014 | Final immutable target metrics, post-layout/pre-paint GPU-only preparation, exact same-frame owner revision | Section 6 consumes only exclusive qualified cutoff input; no producer fetch or semantic write; APP receipt categories are distinct from later target status. |
| HAL-295A INV-007 | Application/session owns domain data, interaction and cross-widget meaning | Application declares relation, authorized values and finite positive aggregate capacity; APP owner retains only mechanical receipts across Screen/mount removal; Viora G2 stays external. |
| HAL-354 FRAME-1/5 and cross-phase prohibition | At most one sequence, complete publication before layout, immutable later phases | Section 5 supplies exclusive writer, finite aggregate reserved slots, consume-before-next admission, removal-surviving APP results and seven closed categories inside existing Update. |
| HAL-355 sections 3.7 / 11.2–11.6 and 2D absence | Atomic checked tuples, revision identities, target-local last-good/retirement, zero-view structural absence | Section 7 proposes linked-only exclusive admission with activation conflict checks and typed direct refusal even when equal; unlinked setter unchanged, no validation bypass or front reattribution; setter Result definitive, renderer stages separate. |
| HAL-356 ownership/timing law | Retained application/widget owns camera state; one engine dt; renderer is mechanical | Source owns camera/view derivation; transfer carries an already-authorized immutable view only. |
| HAL-357 section 6 | Genuine flat path, no fabricated domain identity or domain work | Initial consumer is ordinary flat set_request; no domain adoption or migration. |
| HAL-018 / 190 / proposed 363/364 | Exact Draft/Proposed status | No promotion, dependency admission or substitute public route is inferred. |
| HAL-309 | Proposal intent, source reality and executed proof are separate | This file is inactive outside the guide corpus; no guide/index or existing authority edit. |

No concrete clash was found within this authored documentary scope. In particular,
completion of producer callbacks/traversal MUST NOT be described as a new phase
after Update has completed. The cutoff finishes publication within the existing
Update authority; it cannot reinterpret the later immutable-input boundary.
If review finds a concrete conflict, the packet remains inactive and the exact
clash returns to Daedalus/JC; the executor cannot select a workaround.
The current public setter's Result and checked path do not themselves implement
the proposed exclusivity gate or application result owner. No current linked-call
API, concrete error representation, implementation topology or compilation proof
is inferred from this consistency review. Viora G1 readiness remains OPEN.

## 10. Future proof and nearest-owner placement — NOT RUN

These are future public-contract proof obligations, not executable implementation
instructions or claims about tests that already implement this proposal.

| Proof boundary | Existing owner surface | Required future claim |
|---|---|---|
| Internal canonical Update/cutoff sequencing | src/core/app.rs existing test modules; src/tests/retained_value_updates.rs | One timed traversal, ended borrows, exclusive qualified cutoff inside Update before Layout/preparation; no second writer or callback; retained first-successor behavior. |
| Internal tree identity/lifetime | src/core/widget_tree.rs existing tests and retained-frame owner | Requalify mounted type/lineage even when replace_widget_only preserves TreeWidgetId; slot reuse/removal stops admission, no successor retarget; original receipt survives. |
| APP mechanical result owner/capacity | Existing App and retained-frame owner test surfaces | Explicit finite positive app admission cap, reserved slot before publication, one pending/one unconsumed result, refusal until consumption, aggregate saturation, retired same-slot retention and classified shutdown. |
| Public 3D consumer behavior | tests/three_d_navigation.rs existing external 3D surface | Separate mounted public producer/viewport; linked direct setter including equal gets typed refusal with no state change; unlinked direct requests stay legal; no private/manual shortcut. |
| Canonical public App observation | tests/app_frame_realization_native.rs existing public App/frame surface | Real App::run same-frame preparation and ordinary Screen owned status; exact-link APP receipt survives Screen and both mount removals; any launch needs separate authorization. |
| Existing mechanical viewport boundary | src/tests/three_d_viewport.rs | Same checked validation and definitive Result; activation rejects incompatible active ownership; exact tuples/last-good/inactivity/retirement stay target-local; internal tests are not public composition proof. |

The public proof MUST mount a real producer and a separate ordinary flat viewport
under canonical App::run, route input/capture through actual Halcyon, execute one
engine-timed update with frame dt, and publish a changed complete view. The same
frame's actual preparation MUST commit the exact matching qualified new request,
not the previous frame's value. Correlation must connect the original source/link,
accepted view/snapshot/model identities, recipient and actual target/attempt
evidence without changing HAL-355 serial semantics.

Distinct reachable proof cases MUST cover equal/no-op work, wrong or superseded
source, repeated NodeId, concrete replacement, unmount, competing publication,
saturation, checked-setter failure, invalid recipient, late-after-cutoff input,
zero-area/retired target and compatible last-good failure. They MUST show typed
settlement rather than best-effort disappearance and preserve independent Scene
state. No variant expansion into unsupported-space testing is authorized.

Exclusive-writer proof MUST cover link-activation conflict refusal, attempted
direct linked set_request for both changed and equal input with synchronous typed
exclusive-writer refusal and unchanged requested/committed/target state, full
checked validation for the engine-qualified transfer, and lawful direct Screen
requests before linking and after retirement. Old committed fronts MUST retain
their original tuple/source through activation; they cannot become new-source truth.

Result proof MUST supply an explicit strictly finite positive aggregate app
reservation bound, reserve one slot before each admitted link can publish, and
show one pending candidate/one unconsumed result with explicit refusal of later
candidates until actual consumption. Saturation MUST refuse new link admission
without dropping old results. Retired links MUST retain that same reserved slot,
without a tombstone list, until lawful application-owner consumption or final
shutdown. Exact original source/link/mount/correlation and result MUST remain
readable to the lawful application owner after both mounts and the original
Screen disappear. Shutdown proof MUST distinguish classified Retired shutdown
settlement for pending admissions from preserved terminal meanings and the end
of the in-process guarantee; it MUST claim no post-process or external delivery.

Outcome proof MUST distinguish all seven categories: pending AcceptedForCutoff
and terminal Transferred, Unchanged, Rejected, Stale, Retired, Indeterminate.
Unchanged MUST be typed and consumable. A known synchronous setter success/error
MUST remain definitive and never become Unknown/Indeterminate. Only an actual
source-qualified inability may yield Indeterminate, with original cause and
identity, no blind replay and no success/display claim. Refusal cannot erase the
previous retained outcome. These cases remain future documentary obligations;
no unsupported-space probe or operational execution is authorized here.

A later ordinary Screen boundary MUST reacquire the live qualified recipient and
produce an owned status copy plus copied SurfaceId/metrics/tuple evidence. The
proof MUST distinguish the borrowed target wrapper from the cloned status, detect
retirement/replacement and preserve historical versus current semantic association.
A missing same-frame post-preparation Screen callback is not a defect to repair.
This status-copy proof is separate from APP receipt readback after Screen removal;
neither historical status copying nor mount retirement consumes a retained result.

A source-only test, local Timeline advance followed by direct set_request and
prepare_custom_render calls, or an example owning self.viewport does not prove
this path. Internal sequencing tests and public external composition tests have
different claims and neither may substitute for the other. Native Mac actual
presentation/subjective acceptance remains a separate later receipt. No tests,
builds, native windows, input or presentation are run in this documentary task.

## 11. Documentary verification and adoption conditions

The following are concrete public Mac Grip proxy commands for this document only:

```text
ws halcyon
find docs/proposals/halcyon-g1-update-to-viewport-transfer-2026-10-29.md
read docs/proposals/halcyon-g1-update-to-viewport-transfer-2026-10-29.md max-lines 700
read docs/proposals/halcyon-g1-update-to-viewport-transfer-2026-10-29.md hash
git diff
git status
```

Complete any actual read continuation. Rebind every section 2 file with the
concrete command "read" followed by its recorded path and "hash"; compare the
full result with the recorded SHA-256. Expected documentary proof is only this
existing proposal corrected, complete source/hash/line/UTF-8 byte count, its eight
historical decisions byte-exact, no tracked diff and all 21 protected bindings
unchanged. The sole untracked path remains this proposal. No command here
compiles, tests, launches, stages or commits.

Adoption and implementation remain separately gated:

1. Daedalus independently reviews the complete corrected source-bound packet,
   exclusive writer, bounded APP-owned surviving results and closed outcomes
   against the named accepted authority; JC retains final approval and veto.
2. Only a separate explicit acceptance may authorize applying the coordinated
   additive HAL-354, HAL-266A and HAL-355 texts. This file does not apply them.
   Existing normative text remains intact unless separately owner-authorized.
3. No implementation starts from this inactive packet. A separately authorized
   implementation task must carry accepted authority, complete public admission
   and exclusive-writer, bounded aggregate reservation, removal-surviving result,
   complete outcome and consumption contracts, exact API/test ownership and runnable
   verification. Any missing policy decision returns to Daedalus/JC rather than
   being selected by an executor.
4. A documentation decision never claims source conformance. Implementation,
   executed public/internal proof and any native presentation acceptance each
   require their own recorded evidence at exact inputs.
5. HAL-018/190 and 363/364 remain unpromoted. Viora/G2 and all unrelated framework
   behavior remain outside this unit.

Documentary correction delivery completes HAL-G1-PROPOSAL-REVIEW-CORRECTION-01
only; the original proposal delivery remains a factual documentary receipt.
Viora G1 readiness remains OPEN. The proposal remains PROPOSED / INACTIVE pending
independent Daedalus source review; this correction is not adoption, compilation
proof or an existing public API.
