# SPEC-HAL-416: Image View and Animated Image Presentation

- **Date:** 2026-12-09
- **Authority status:** Accepted / binding for the first still-image profile
  in §7. Animated sources and the wider delivery plan remain Draft.
- **Implementation status:** Implemented in current source for the still-image
  profile in §7. Ordinary native macOS presentation, Metal readback and the
  independent public consumer are qualified. No animated source, decoder,
  or published-package support is claimed.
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
Animated GIF is the next deliberately small proof of changing image samples,
but remains a Draft. Actual video needs a separate media timing and frame
handoff contract. No media backend or platform support follows from this
scope.

## 7. Adopted first still-image profile — 2026-12-09

### 7.1 Public values and construction

Add `widgets::image_view` with one ordinary retained `ImageView` and its
`ImageContent`, `ImageFit`, `ImageAlign` and `InvalidImageSize` value/API
types. `ImageContent::new(binding: ImageBinding, logical_size: Size) ->
Result<ImageContent, InvalidImageSize>` validates strictly positive, finite
logical dimensions. These are supplied by the asset owner and express
intrinsic aspect and logical size. Do not recover dimensions from a raw
numeric ID or infer a density. The value carries the existing exact
`ImageBinding` and those checked layout facts. It may clone the binding
evidence, but does not own pixels, extend GPU lifetime or authorize
another binding generation. Renderer admission or revocation is independent
of validating an intrinsic size.

`ImageView::new()` (also the default) is empty, with Contain and centered
alignment. Its ordinary builder methods `with_content(ImageContent)`,
`with_fit(ImageFit)` and `with_alignment(ImageAlign, ImageAlign)` set initial
content, fit and horizontal/vertical alignment. `ImageFit` is Contain or
Cover. Both axes accept Start, Center and End. Use ordinary Flex/ScrollArea
recipes for sizing and placement. An empty view has zero preferred size
before parent constraints. A parent can reserve a slot and attach ordinary
text describing pending, unavailable or failed content. ImageView does not
introduce a file/source error policy, visual placeholder widget, action,
accessibility role or focus target. If the image conveys information, the
host supplies the meaningful text through its ordinary composition.

Both a photograph and its thumbnail are `widget(ImageView::new()...)`.
The thumbnail uses the same content evidence in a smaller ordinary
allocation and can choose Cover. Do not add a Thumbnail or ImageSurface
primitive, a raw texture-ID entry, global image pool, custom render target,
or decoding/download operation in the widget. The public still-image
example uses existing application-owned decoded RGBA8 and the actual
`AppContext::gpu_resources().queue_image_rgba8_srgb(...)` admission and
`ImageBindingRequest::try_resolve()`. A lower-level renderer-only proof
cannot substitute for that ordinary consumer.

### 7.2 Layout and sampled presentation

Use current ordinary parent `Constraints` and assign only the view's size
through Layout. For positive intrinsic size, the preferred scale is 1.
Choose that scale within the uniform-scale interval permitted by both
axes, growing to the minimum or shrinking to the maximum when necessary.
If the parent requires an aspect that cannot fit that interval, fit down
to the upper scale and constrain both axes as the final allocation. This
may leave free space inside the allocated rectangle or a rectangle with
another aspect. It does not stretch sampled content. Empty content
constrains zero preferred size. Never return nonfinite extents for admitted
finite layout facts. When an axis maximum is unbounded, it supplies no
upper scale limit. Ratio/intermediate arithmetic must not overflow on
admitted finite dimensions.

For Contain, preserve aspect and draw the largest scaled rectangle inside
the final allocation, positioned on each axis by the requested alignment.
Use the full normalized source domain. For Cover, fill the allocation
with the aspect-preserving cropped image. A normalized source crop inside
the admitted full UV domain is the equivalent bounded implementation.
Place the unused source extent according to alignment and never use an
out-of-domain UV or draw past the rectangle. Both fits keep all ordinary
ancestor clip/scroll and coordinate semantics. No local geometry mutation
from Paint. Skip empty, nonfinite or unrepresentable projected rectangles
without inventing a source or a pixel.

Present directly through existing admitted Image primitives with the
actual `ImageBinding`, normal local order and untinted white. Keep
HAL-263A's alpha/color behavior and HAL-263B's sampler, current generation,
device and retirement facts. The retained scene registers the exact
sample dependency through existing `push_admitted_image`. Continue using
the current resource invalidation and renderer admission path. A revoked
binding emits no image, without substituting a later registration or
changing layout merely because it was revoked. It does not become a
writable surface or a renderer key chosen by application layout code.

### 7.3 Checked projection, ownership and proof

Add `WidgetTree::set_image_view_content(&mut self, &WidgetHandle<ImageView>,
Option<ImageContent>) -> Result<bool, WidgetAccessError>`. Use the existing
HAL-407 `update_widget` path, validating phase, tree, concrete mount, role
and lease even when the new content is equal. Return false on equal
content and report no effects. A distinct exact binding with unchanged
intrinsic size invalidates paint only. Changed intrinsic size, including a
transition to or from empty, invalidates the ordinary layout needed to
allocate the view. It consequently paints with current geometry. These
are projection effects, not automatic new frame, source lookup, model
callback, application state or whole-subtree invalidation. Availability
invalidation remains the existing resource owner's separate retained
projection. Do not interpret equal projection values or stable raw
registration as evidence of equal current pixels from a live producer.

The application owns current asset/request identity, current decode
result and choices about retaining or clearing pending content. The
renderer owns normalization and current registration. Replacing an
asset or a mounted destination rejects stale application completions
through the existing value and widget lifetime checks. Neither the
content value nor a dropped/retained view handle registers, unregisters
or retires the asset for a different view.

Qualify `examples/image_view.rs` through a real ordinary Screen and
`App::run`, not a renderer-only demo. Use a wide or tall decoded reference
with visibly asymmetric regions. Show the same content as a contained
detail and bounded covering thumbnails, including an alternate alignment.
Show meaningful empty or withdrawn state and an actual same-dimensions
replacement, without remounting the views. Keep app attention on
existing resource admission, exact lifetime and typed projection. Prove
actual normalized crop and containment, independent clipping/resizing and
parent input untouched, changed/equal/clear effects, absent or revoked
generation, same-ID replacement, accepted real native paint and current
sample lifetime with the existing scene/renderer tests. Require actual
GPU readback for the placement/crop witness and state what native
interaction and targets actually ran. Verify the complete public example
also compiles as an independent library consumer before documentation.

GIF composition/timing, video/audio, a new sampled-content producer,
texture streaming, OS image picking, assigned accessible image relationships,
remote loading and multi-platform runtime certification are outside this
adoption.
