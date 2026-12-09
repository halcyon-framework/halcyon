# SPEC-HAL-417: Media Presentation and Audio Integration

- **Date:** 2026-12-09
- **Authority status:** Draft - proposed optional application integrations.
- **Implementation status:** This document delivers neither a stock media
  player/video surface nor a general Halcyon audio playback service.
- **Layer:** Sample presentation, optional player composition and an
  application-owned media/audio service. Audio output is not a widget tier.

## 1. Consumer outcomes

A support application can show a recording beside a request record. The
operator presses Play, reads the request while the recording plays, can
pause or seek, and can close the view without receiving stale picture,
focus or status updates afterwards. Another application can preview an
audio attachment or play a short cue once when an import completes even
though it has no video UI.

These are not the same requirement. An app with a cue need not instantiate
a video player. A silent live preview need not own an audio device.
A media control is built from ordinary Halcyon widgets. Halcyon is not
thereby a sound engine or media format distribution.

## 2. Authority and scope

[HAL-002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md) and
[HAL-409](SPEC-HAL-409-Application-State-and-Communication.md) preserve
existing UI owner, action and async admission rules.
[HAL-412](SPEC-HAL-412-Work-Session-Restoration.md) describes the separate
proposed session boundary. Recovering a screen must not silently restart a
medium or replay a cue.

[HAL-416](SPEC-HAL-416-Image-View-and-Animated-Image-Presentation.md)
defines the proposed shared current-image presentation obligations.
[HAL-263](SPEC-HAL-263-Image-Pipeline-and-Texture-Resource-Architecture.md),
[HAL-263A](SPEC-HAL-263A-Image-Alpha-Contract-Correction.md),
[HAL-263B](SPEC-HAL-263B-Image-Registration-Lifetime-Correction.md) and
[HAL-403](SPEC-HAL-403-Damage-Aware-Retained-Surface-Composition.md) govern
existing renderer sampling, resource and damage proof. They do not
authorize native media textures, clock ownership or writing pixels behind
an existing immutable proof.

This Draft does not select a media or audio library, codec list, hardware
decode path, system effect, file-loading strategy, deployment dependency
or platform availability. The application can use a separately selected
backend without making it a dependency required by a Halcyon screen.

## 3. Layers and ownership

| Layer | Responsibility |
| --- | --- |
| Application or media session | Explicit source and lifetime, permitted controls, command acceptance, selected output and ownership of data, errors and any request. |
| Media backend | Decode, buffer and present on an appropriate media clock. Where applicable select synchronized picture and audio, manage device output, playback state, seek/drain and actual failure. |
| Proposed VideoSurface | A leaf showing a current backend-selected and renderer-admitted picture. It uses ordinary fit, clip, retained identity and damage. It neither plays audio nor seeks, decodes or owns a media clock. |
| Optional Tier 2 VideoPlayer or audio player UI | Compose actual Button/Slider/label/etc. controls with ordinary actions, current status and a surface if needed. No independent reproduction of decoder or audio-device state. |
| Tier 3 editing surface | An editable timeline, tracks, selection and editing actions can use these capabilities. Its project model, permission to edit, export and gesture semantics remain separate. |

The proposed shared presentation mechanism in HAL-416 is internal until
there is an independent public use for a lower-level surface. Do not
force an ImageSurface widget, a VideoPlayer, a global playback singleton,
or a format client into the base widget set.

## 4. Frame, clock and resource contract

For recorded playback the backend chooses a frame appropriate to the
current presentation time. The UI must not display the newest decoded
packet as an unconditional proxy for that time. In a declared live-preview
profile a backend may intentionally choose the latest eligible image.
The timing policy is explicit and owned by the relevant media session.

A frame offered to Halcyon has an exact current source/session, playback
generation where needed, timed or live presentation validity, dimensions,
and content/resource provenance sufficient for the actual admitted render
route. Changes to source, seek, format, media window or destination retire
the affected current association. A delayed pre-seek image is not the first
frame of the new seek. A refused or expired frame does not become an
accepted display event. An owner may keep its currently valid image
while waiting, or publish a deliberate empty/pending state under its policy.

The presentation path is bounded. An ordinary frame may consume the most
recent eligible **presentation-ready** offer rather than executing every
intermediate work item. Dropping superseded display offers does not advance
the media clock or tell the audio backend to skip sound. Images
which can still be sampled may not be recycled prematurely. Do not claim
zero-copy, native hardware import, valid GPU sampling or historical
texture availability merely because the decoder produced a handle. A
specific admitted normalization/import and custody path must be shown.

A new picture with unchanged layout facts invalidates ordinary image paint
or damage only. Rendering a frame does not change the audio cursor, force
a callback draw or reset the widget tree. Pausing, ending and retiring
leave no unbounded output or UI wake queue. A currently hidden view does
not cause repeated UI frames. Whether an independent session continues
audio or playback when one view disappears is app/session policy, not
an assumption based on native window focus.

**INV-417-CLOCK.** The media layer owns frame selection and synchronization.
Halcyon owns presentation of admitted content in its ordered frame loop.
Neither a render event nor a callback from an audio thread is playback
or navigation authority.

## 5. Audio cases and control flow

### 5.1 Short cues

A cue is an explicit application effect attached to a real accepted event.
For example, the import-completion owner can play one selected cue when
its job transitions to Completed. Rendering a completion label, reapplying
the same view state or reopening the view does not play it again. The
system does not make every Button, hover, error paint or startup produce a
sound. The app supplies applicable mute/preferences and may keep the
visual result even if the device or sound is unavailable. Repeated job or
delivery handling uses the existing operation identity/ordering contract.

### 5.2 Continuous playback

A live session admits application commands such as Play, Pause, Seek and
Volume through its backend. Existing controls emit these actions. The
player projects acknowledged current state, including loading, playing,
paused, ended or failure as appropriate. A requested seek or play is not
evidence of backend success. Volume, mute, audio device and buffering
are not state owned by the Slider or the video surface. A retired control
cannot redirect an outstanding command to an unrelated session.

Audio output and decoding must not block UI phases. An audio callback
cannot take a UI-tree lock, invoke widget methods, navigate or manufacture
input. Report failures and current playback state via owned ingress and
current application admission. For audio-only playback the input and
view protocol are the same without any picture resource. When playing
audio and video together, one declared media session supplies coherent
time. Do not attempt to synchronize an arbitrary UI timer and an
independent audio cue service.

**INV-417-OPTIONAL.** No application gets a mandatory device open,
audio dependency, sound side effects or a new runtime when it uses a
Halcyon input or display control. Backend absence is an explicit
availability outcome, not a reason to block startup or fake playback.

## 6. Future validation

| Witness | Required outcome |
| --- | --- |
| Short sound and no device | One completion cue follows one real accepted completed job. Repaint, reopen and duplicate delivery are silent. No device or mute does not block the ordinary workflow or display a false success. |
| Audio-only preview | Play and pause a real audio asset through ordinary controls. Current accepted state and time are visible without a VideoSurface or a private tree dependency. |
| Video-only preview | Display actual changing admitted images. Pause holds the current image without layout churn or repeated wake. Audio is not required. |
| Recorded picture and sound | Play, pause and seek a timed fixture. Prove the selected post-seek image and A/V agreement against the backend's admitted clock within a declared test tolerance, not just texture upload success. |
| Lifetime and discontinuity | Replace the source, complete an old seek later, hide/close the view and reopen it. Old frames, output state or commands cannot target the new owner. Shared-session audio follows its declared app policy. |
| Producer and renderer failure | Bounded ingress, rapid supersession, lost device or admission failure and a view still showing a valid sample are distinct. No false immutable proof, blocking paint, backlog or resurrection. |
| Existing app without media | Existing apps and controls do not open audio devices, link a new mandatory backend or change ordinary input, rendering or startup. |

Recording, microphones, mixing desks, editing, platform- or codec-wide
availability, DRM, network streaming policies, autoplay integration,
subtitle formats and deployment security of a chosen backend are outside
this first Draft. A native embedded browser may run its own media
capabilities. That is not proof of a Halcyon audio or video integration.
