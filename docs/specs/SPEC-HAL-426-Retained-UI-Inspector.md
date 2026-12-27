# SPEC-HAL-426 — Retained UI Inspector

**Status** Adopted for the optional developer tool, 2026-12-27.

## 1. Purpose and boundary

An application author should be able to run the same counter, select its
output and see whether an update reached the label, changed its value,
requested layout and produced new paint. A second consumer can receive
observations without writing to a terminal on the UI thread.

The Inspector is a developer tool compiled into a chosen build. This
decision applies exclusively to that tool. All ordinary UI behavior,
validation, correctness diagnostics, failure reporting and recovery must
work without it. It introduces no alternate application execution mode.
The existing F9 export, outlines, layout dump, render audit, frame
receipts and other diagnostics keep their separate contracts.

The Inspector observes the owners defined by
[HAL-407](SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md),
[HAL-425F](SPEC-HAL-425F-Ordinary-Application-Local-Command-Intake.md),
[HAL-354](SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md) and
[HAL-328](SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md).
It does not own application state, property comparison, invalidation,
settlement, rerouting, input capture or renderer scheduling.

## 2. Three independent decisions

**INV-426-BUILD.** Cargo feature `inspector` is absent from the default
set. Debug and release both support it. With the feature off there shall be
zero Inspector-specific runtime work or storage. Exclude its modules,
exports, fields, observation calls and evaluation of their arguments,
keyboard handling, scene data, formatting, subscriptions, queues and any
Inspector-only dependencies at conditional compilation. A run-time switch,
an empty observer, a log filter or reliance on optimization is insufficient.
Do not couple the tool to assertions, test harnesses or other features.

**INV-426-SESSION.** Each WidgetTree owns its own initially inactive
inspection state. No global, thread-local, environment or singleton
authority. When compiled in but inactive, allocation of recording storage,
sampling, preview preparation and event publication are unnecessary and
must not occur. Allow cheap admission checks, activation input and cleanup.
The public control surface works without opening a panel. Disabling ends
panel observation and pauses live subscriptions. Already queued records
remain readable. Re-enabling cannot revive retired subscriptions.

**INV-426-WATCH.** Only explicitly selected concrete mounts are observed.
The panel selection is one such watch. Public watches use existing typed
or erased WidgetHandle validation and concrete mount lifetime. Selecting
a parent does not implicitly watch its descendants. No periodic tree
scan. Temporary layout leases retain identity. Removal (including
subtree removal), replacement under the same ID and tree destruction
end the relevant delivery. A reused slot, matching type or repeated
business key cannot inherit a watch. Retirement is enforced while paused
as well. Subscriptions do not retain widgets or keep the tree alive.

## 3. Stream and data

**INV-426-DELIVERY.** Each external watch has a bounded FIFO and a
nonblocking receive operation that distinguishes an empty stream from a
disconnected one. A receiver can move to another thread. Never wait for
a reader, run consumer code, print, perform I/O or schedule a frame from
a recording site. When full, discard the new record for that reader and
count the loss, observable even without a later event. Slow or dropped
readers must not stall others. Reclaim dropped subscriptions without
requiring a subsequent mutation of the watched widget. Bound both
registration and payload size. A full registry reports refusal explicitly.
Give records an ordering identity and identify the original target.
Closing one receiver has no effect on others.

**INV-426-DATA.** Default records are structural. No command payloads,
model dumps, arbitrary Debug, input text, clipboard, images or automatic
file/network exports. A deliberate value watch may additionally show
bounded post-admission display text of ordinary Label, StatusBadge or
LabelValueReadout, or effective ProgressBar value. Preserve UTF-8, mark
truncation, and keep each opt-in local to its recipient. Never include a
TextField value, protected editor content or rejected input. Panel value
display starts off and resets on selection change and close. A read of
stored public output must never re-run application conversion, formatting,
reduction or projection. No application wrapper or instrumentation is
necessary.

## 4. Owner observations

**INV-426-PROPERTY.** Cover the checked Label text, ImageView content,
TextField text, StatusBadge text, LabelValueReadout label and value,
and ProgressBar value operations. Expose which property was attempted
and its actual changed, unchanged or rejected result. Expose the actual
invalidation reports of the common checked update owner, including paint
versus layout and subtree scope. Separate records for effects and outcome
are permitted. Do not infer change from a dirty bit, recompute equality
or convert refused inputs. Generic updates can report effects without
claiming a known property change. Retain the existing unwind behavior.

**INV-426-WORK.** Associate observed property writes with their containing
local command work when present. Distinguish an original delivery from a
projection-only retry, required from readout policy, and the callback's
actual Complete or Refused result. A callback outcome is not transaction
success. Preserve validation, frozen order, permits, fences, report
consumption and one reduction per delivered command. Do not claim a
callback ran on idle, validation failure or panic. Nested work must not
transfer a completion to an unrelated watch. A later turn must not inherit
an unfinished observation.

**INV-426-REALIZATION.** Distinguish actual layout results and retained
local painting from requests for them. A cached layout or retained
fragment alone cannot report fresh work. A paint record establishes
local paint only. It cannot certify GPU submission, presentation or
physical display. Observing must not set application dirty flags, modify
rectangles, force application layout/paint or create a self-sustaining
redraw loop.

## 5. In-application inspection

**INV-426-INPUT.** Use the shared App input path in both canonical loops.
The exact logical Control + Shift + I chord toggles the read-only panel.
On open choose the live hovered widget, then the focused widget, then
the input root, in that order. With the panel open, Control + Shift + U
selects the current hover, J and K with the same modifiers move forward
and back through the active tree, and P with those modifiers toggles the
selected display preview. Include noninteractive labels in traversal.
Pin selection until deliberate reselection or retirement. Allow
reselection after retirement. No bare letter, pointer, Escape, Tab,
function-key or additional modifier binding.

Use initial Down only for changes. Preserve ordinary reservations, app
and global bindings, Capture, modal and overlay priority. Respect the
active root and input qualification. Consume handled shortcuts once
with the ordinary keyboard boundary and paired-text rules. No activation
in a different root on the basis of stale focus or hover. The panel
captures neither focus nor pointer input.

**INV-426-PANEL.** Present the panel through the existing retained scene
as a final, noninteractive transient. Identify the selected widget,
hierarchy context, geometry, current inspection controls, recent observed
operation and outcome, effects, work and delivered layout/paint facts.
Show retirement honestly. Bound the visible data, clip to available space
and use the active theme and text engine. Respect host and modal isolation.
No insertion into the application widget hierarchy, overlay hit regions
or accessibility model. A visible change, including close, must update
the next eligible scene even on a clean root. Stable presentation permits
the existing clean-frame fast path. Do not observe Inspector drawing.

## 6. Required proof

1. Build normal debug and optimized release artifacts, each with and
   without the feature. Inspect actual compiled code and data with
   positive controls in both profiles. Check source boundaries including
   storage, arguments, dependencies and interfaces. No claim of identical
   binaries or zero cost when compiled in.
2. Use real mounted handles and owner operations to prove admission,
   equality, effective values, invalidation, original work versus retry,
   idle behavior, privacy, overload, disconnect, pause and lifetime.
3. Exercise the common keyboard route and retained scene with the real
   panel, clean reuse, close, watch selection and independent trees.
   Check actual output and distinguish the kind of observation obtained.
4. Verify the untouched counter and a second ordinary consumer. Publish
   the exact Cargo commands, controls and receiver semantics with the
   user guide. Preserve the default build and existing input behavior.
