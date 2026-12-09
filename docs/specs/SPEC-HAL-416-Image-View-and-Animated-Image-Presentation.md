# SPEC-HAL-416: Image View and Animated Image Presentation

- **Date:** 2026-12-09
- **Authority status:** Draft - proposed image widget and presentation boundary.
- **Implementation status:** No stock ImageView or animated image profile is
  delivered by this Draft. Existing image submission and sampling are separate.
- **Layer:** Tier 1 image display with optional animated-image sources.

## 1. Consumer outcome

A product detail pane shows a photograph and its attachment list shows smaller
previews. An instruction page can put a short looping animated image into the
same kind of display element. An author supplies content and chooses fit,
sizing and whether this use is a still preview or a running animation.
The screen does not manually replace the widget whenever pixels change.

Use one proposed public ImageView for image display. A Thumbnail is an
ImageView usage/profile, not a second primitive that duplicates loading,
geometry or resource ownership. An animated GIF is content for that same
view. It is not a VideoPlayer, a special scene type, a WebView, or a separately
required GifPlayer. ImageSurface is not an additional public element just to
give the common image-presentation mechanism a name.

## 2. Existing authority and implementation evidence

| Resource or contract | What it establishes |
| --- | --- |
| [HAL-263](SPEC-HAL-263-Image-Pipeline-and-Texture-Resource-Architecture.md), [HAL-263A](SPEC-HAL-263A-Image-Alpha-Contract-Correction.md), [HAL-263B](SPEC-HAL-263B-Image-Registration-Lifetime-Correction.md) | The existing image submission, sampling, alpha/color, lifetime and generation rules. The parent SPEC explicitly excludes loading, async decode, texture streaming and image widget semantics. |
| [ImageNode](../../src/core/scene/mod.rs) and [ImageBinding](../../src/renderer/image_binding.rs) | An already admitted renderer path for displaying an image. Registration identity and availability do not define a ready animation, a texture-update contract or a widget. |
| [HAL-012](SPEC-HAL-012-Theming.md) | Authored appearance/image fills and currently admitted image bindings remain distinct. A theme background image fill does not give a consumer a content view with intrinsic size, framing and source lifecycle. |
| [HAL-403](SPEC-HAL-403-Damage-Aware-Retained-Surface-Composition.md) | Existing sampled-content equality requires current qualified provenance. A texture handle or label does not prove that sampled pixels are unchanged. |
| [HAL-408](SPEC-HAL-408-Component-Composition-and-Lifecycle.md) and [HAL-409](SPEC-HAL-409-Application-State-and-Communication.md) | Ordinary retained construction, scoped mutation and result admission remain authoritative. |

No decoder, asset catalog, URL loader, native video import path or general
GPU streaming API is implied by these mechanisms.

## 3. Ownership and static presentation

| Owner | Responsibility |
| --- | --- |
| Application or asset/source owner | Interpret the file, authored reference or bytes, decide how to fetch/decode or resolve it, and select the image for this view. Report pending, ready, unavailable or failure through owned current data. |
| ImageView | Size and present the supplied current content as an ordinary retained widget using declared fit, alignment and bounded allocation. It does not own application asset lookup, file selection, download, playback clock for video, or a new renderer cache. |
| Renderer/resource owner | Admit, sample and retire resources using the existing image, device, and presentation proofs. Dispose or reject stale/invalid input without a stale image masquerading as current content. |
| Parent composition | Decide placement, exposed semantics and interaction. Any click or open action belongs to an explicit admitted owner. This display does not acquire focus, capture or a handler by merely showing pixels. |

The initial static profile displays a declared admitted current single image.
The host can choose a size constrained by the image's logical dimensions or
use its existing layout constraints. A concrete image needs positive valid
dimensions. Use declared placeholder sizing or an ordinary empty/failure
presentation while no valid source is ready. Do not divide by zero, treat
uninitialized storage as drawable, or invent an intrinsic size from an
opaque identifier.

- **Contain** fits the whole image within the allocated rect while
  preserving aspect and chosen alignment.
- **Cover** preserves aspect and fills the rect, cropping overflow under
  the ordinary clip rather than changing the parent's allocation.
- An explicit sizing or alignment setting changes ordinary presentation.
  It does not change content aspect implicitly or create a new clipping,
  scrolling or z-order mechanism.

A Thumbnail chooses a bounded allocation, chosen fit and a still image.
It can use a supplied preview or a composed first image from an admitted
animated source. It does not imply remote background loading, many live
full-size decoded frames, autoplay on hover or separate image resource
ownership. The application/source picks a useful still if one is available.
When a copy is exposed with accessibility semantics, the caller supplies
its text meaning or explicitly treats it as decorative. No screenshot or
pixels stand in for access already required by the host.

Replacing content with equal layout facts can require ordinary paint or
presented damage without changing layout. Changed dimensions or choices
that affect allocation use the ordinary layout effect. A genuinely
unchanged projection is quiet under existing equality rules. No assumption
of immutable image content is inferred from a caller's reused ID.

## 4. Animated image as a source

An admitted animated image source supplies displayable frames with a logical
canvas, timing and a loop or completion rule. Decode and compose the format's
partial updates, transparency and disposal outside the widget/paint path.
Showing an uncomposed GIF patch as if it were the full image is not compliant.
A format adapter may produce frames eagerly within explicit bounds or on
demand, but the display contract does not require holding an unbounded
decoded sequence. Format choice, dependency and decoding policy are not
adopted in this Draft.

An inline animated-image use opts into playback by supplying the animated
source/use. A still Thumbnail stays still unless the consumer deliberately
uses an animated presentation. Playback state belongs to this occurrence
or an explicitly shared source session with a declared owner. Two ordinary
views of the same file need not share elapsed time, visibility or pause.

The animated source or its owner selects the current full image and the next
due update from its timing and loop policy. Hold the current admitted image
between changes. Once a frame is due, request ordinary existing UI work
where needed. There is no synchronous drawing from a timer, frame per decoded
packet, layout on height/width-preserving changes, or indefinite polling of
a still, paused or finished source.

A view that has lost current presentation participation or retired does not
keep a private UI timer or apply frames to a replacement. For the initial
inline animation profile, suspend per-view playback while hidden through
an observed owner boundary, retain its current selected image or time, and
resume that occurrence on re-entry. Shared sources may continue for other
eligible consumers, but do not cause hidden mounts to request frames.
Do not promise that arbitrary external OS occlusion is observed. A finite
loop completes without restarts due to unrelated layout. A deliberate app
pause or still presentation is supported independently of platform
reduced-motion integration.

**INV-416-RETAIN.** A frame change updates current content in the same live
view. It does not remount the widget or transform the media source into a
writer of tree state, layout or frame scheduling. A delayed image or decode
completion carries the intended current source and live destination under
ordinary result admission. Replacing source A with B, or closing and reopening
a view, cannot admit the old A completion into B by reusing a handle or key.

## 5. Sampled resource handoff and bounds

The common internal need for static images, GIF and video presentation is
the ability to present the **current admitted sample** with known image/format
and lifetime facts. A current content proof, if needed to reuse unchanged
damage, comes from the existing authority. It is distinct from a stable
public image registration. Arbitrary external texture writes, holding a
writable borrowed view, or attaching a user-supplied revision number do not
provide that proof. Preserve HAL-263A sampling and color/alpha and HAL-263B
registration/device rules. Never sample retired or cross-device input
merely because its source still wants to play.

Animated presentation needs a qualified replacement or producer handoff
that supports changing samples. This Draft does not select texture pooling,
external texture import, upload scheduling, in-place mutation or a
zero-copy backend. The existing admitted static image route can qualify
without any new producer contract. When animating, an adoption must show
bounded memory and admissions/retirement for its exact handoff. A producer
cannot reuse or recycle data that a sampled current presentation still
needs. On current-resource refusal or device loss the existing renderer
and source owners define the unavailable/rebuild boundary. Do not draw
stale retired content or claim silent cross-device continuity.

Decoding or producing frames runs outside layout/paint and outside blocking
input phases. Use ordinary constrained ingress and shutdown. Many
attachments and rapid source changes must not retain an unbounded queue,
each decode job's historical images, or wake one UI frame for each
unpresented sample.

## 6. Qualification and delivery order

| Witness | Required behavior for future qualification |
| --- | --- |
| Single photograph and list thumbnails | Display the same asset as ordinary content with contain and chosen crop/cover. Distinct layouts and identities survive. Show a deliberate pending/unavailable state when no valid asset exists. |
| Clip, scroll and resizing | Actual image output fits, crops and clips correctly under ordinary ScrollArea and layout. Only meaningful size changes invalidate layout. The display has no invented input behavior. |
| Cross-surface lifetime | Changing/withdrawing an admitted image or rebuilding an invalid device binding follows existing resource ownership. Late decode or stale binding cannot update a retired or replacement view. |
| Animated GIF | Present an actual fixture with uneven frame delays, composition/disposal and finite/repeat behavior through the same retained view. The canvas is stable and equal-size frame changes do not perform layout. |
| Visible animation next to still previews | The selected animated use advances. Thumbnails keep their supplied stills. Hiding/retiring one occurrence stops its own work without disturbing a still or another eligible animation. |
| Rapid replacement and many assets | Measure or assert bounds on data/queue/custody for the particular handoff. Unchanged admitted content stays quiet, and genuine new pixels do not disappear behind false equality evidence. |

The first consumer profile is static ImageView and still Thumbnail.
Animated GIF is the next deliberately small proof of changing image samples.
Actual video needs a distinct media timing and frame-handoff contract
subject to separate adoption. This Draft does not implement any format, loader,
widget, playback system, texture streaming, new data model or platform
support claim.
