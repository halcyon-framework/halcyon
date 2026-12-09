# SPEC-HAL-418: Embedded Native Web Content

- **Date:** 2026-12-09
- **Authority status:** Draft - proposed optional native integration.
- **Implementation status:** No public Halcyon WebView is delivered here.
- **Layer:** Foreign platform surface integrated by an application, not an
  ordinary Tier 1 or Tier 2 GPU-scene widget.

## 1. Consumer outcome

A native desktop application already has an interactive HTML report.
The developer wants to put it in a dedicated report panel beside native
Halcyon controls, keep it in the right place during resize, enter and
leave it with the keyboard, and remove it when its tab or window closes.
The application does not need to rebuild that report with another widget
tree, nor does the rest of the window need to become web UI.

This differs from a native Markdown/document view, already covered
independently by
[HAL-390](SPEC-HAL-390-Native-Markdown-Viewer.md). It also differs from
composing browser pixels at any arbitrary depth among Halcyon ImageNodes,
clips, transforms, modal layers and scrollable descendants.

## 2. Existing authority and initial support boundary

[HAL-132](SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts.md)
describes participation of foreign system surfaces. Its design-level
statement is not an implemented WebView API. [HAL-139](SPEC-HAL-139-Host-OS-Integration-Surface.md)
and [HAL-002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md)
keep platform transport and system mediation separate from Halcyon-owned
UI semantics. [HAL-082A](SPEC-HAL-082A-Multi-Window-Architecture-Amendment.md),
[HAL-410](SPEC-HAL-410-Application-Screen-and-Window-Integration.md) and
[HAL-411](SPEC-HAL-411-Retained-Window-View-Attachment.md) retain existing
window, domain, composition and retirement boundaries. Keyboard,
focus/capture and modal rules remain with
[HAL-328](SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md) and
[HAL-127](SPEC-HAL-127-Overlay-Stack-and-Input-Capture-Contract.md).

The proposed first proof is **one dedicated bounded native panel on macOS**
with one admitted application/window host and real HTML contents. Windows,
Linux, mobile and browser/WASM support are not inferred from that proof.
An embedding library can reduce platform boilerplate, but does not choose
Halcyon's composition or focus policy. For example, WRY's documented
native child method on Linux is X11-only and directs Wayland users towards
GTK embedding. This illustrates a support distinction, not a prescribed
library or a Halcyon limitation on all future implementations.
[WRY native child embedding](https://docs.rs/wry/latest/wry/struct.WebViewBuilder.html#method.build_as_child)

## 3. Owners and session boundary

| Owner | Scope |
| --- | --- |
| App/host | Decides which content to admit, navigation policy, hosting lifetime, nonvisual browser-session/storage policy and user-facing failure. |
| Halcyon layout and window/domain owners | Allocate the panel rectangle, decide logical visibility and admitted window/domain, and coordinate policy for focus, input and overlays outside the foreign panel. |
| Native adapter | Applies admitted geometry, visibility and input custody to the exact native surface. Reports readiness, observed native events/failures and teardown through owned qualified inputs. |
| Web engine | Owns HTML rendering, the page's internal widget/layout state, browser media and input inside its admitted panel. It cannot change Halcyon's layout, tree, actions, capture or modality directly. |

A bound WebView occurrence has one declared current host window/domain,
panel, page session and lifetime. Same title, URL, logical panel key or
native handle does not validate work from a previous occurrence. Sharing
or retaining a browser storage/session context is a separate declared
application choice, not implicit sharing across users or reopened panels.
Persistent site data is not a restore token for the native view or
permission to repeat its last action.

The application leases the foreign surface through an explicit owned
integration. Do not retain native handles in ordinary widgets, expose the
native event loop as an application widget API, or create a second
authoritative Halcyon tree/stack to host the browser.

## 4. Geometry, visibility and overlapping UI

The initial profile offers a rectangular native panel in the actual
admitted host. Current logical bounds and scale are projected to native
coordinates by their existing owner. Resize and scale transitions update the
same current occurrence or report failure. Zero-sized, unavailable or
retiring regions cannot receive continuing input as invisible surfaces.
No writable OS rectangle is used as the authority for Halcyon layout.

A native child is not an ordinary retained scene node. The first public
contract must not promise arbitrary ancestor clips, rounding, mixing in
the middle of a draw list, shaders, transforms, gesture-transparent
overlay, scroll nesting, or unrestricted scene composition. If a
containing area cannot preserve the rectangular hosting profile, refuse
that placement rather than lie about visual and hit clipping.

An engine modal must not leave the underlying page visible as an
interactive above-modal target. If native composition cannot guarantee
the requested overlapping order and input exclusion, coordinate suppression
of the native panel before presenting the modal and only restore it to a
still eligible boundary. For other overlapping Halcyon chrome, expose
the supported rule or the unsupported composition. Do not promise
arbitrary overdraw to authors, clip incorrectly or pass input through a
blocked overlay.

**INV-418-CUSTODY.** A native draw/activation event is an observation by the
adapter. It may not establish modal eligibility, bypass the current
window/domain route, authorize global capture, overrule an app command or
change geometry outside its explicitly admitted surface.

## 5. Focus, input and lifecycle

A deliberate user entry transfers input custody to the admitted panel
through the existing host authority. Page input stays with the page while
that custody applies. Host integration must have an explicit usable exit
back to eligible native controls without duplicate delivery, such as a
qualified focus traversal boundary in the admitted platform profile. A
browser/OS focus notification does not resurrect a previous focus or
capture. Do not promise that arbitrary shortcuts, tab traversal, IME or
assistive technology work across the boundary until the exact profile is
qualified.

Hiding/switching away, superseding a mount, entering an incompatible
overlay, or closing the window retires or suspends the proper panel's
presentation/input through existing owners. Preserve page state during a
temporary hide only if the current owner deliberately retains that same
native occurrence. Suspension of input does not falsely claim the engine
stopped all scripts or network activity. Closing detaches resources and
callback destinations. Late browser navigation, ready and focus
notifications cannot reattach or retarget to a newer panel.

Pending/native failure and unsupported platform are explicit outcomes. A
failure leaves an ordinary visible application state rather than a ghost
frame, raw surface handle, unbounded wait or broken window. The owning app
may present an explanation or a deliberately declared alternative. No
hidden automatic substitution as a working WebView.

## 6. Content and native capability boundary

The first profile needs rendering of the app-selected HTML content, not
a privileged JavaScript to Rust channel. Keep host objects, arbitrary
native invocation, filesystem/device/clipboard grants, app credentials
and action injection out of this scope. The app supplies its admitted
navigation/content policy. A redirect, new frame/window or permission
request does not acquire broader host authority because the initial page
was approved. Page downloads, external launches and additional native
capabilities require their own owner/admission contract when applicable.
No default generic bridge is implied.

If a later consumer requires qualified messages, design an explicit set
of typed operations with current page/source identity, payload validation,
authorization and lifetime. Such a future contract must not give the
page a pointer to app state or runtime commands. Use the actual chosen
backend's security guidance and platform behavior at that later adoption.
[WebView2 integration security guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/security)
is an example of a platform requirement source, not a decision to use
WebView2 for the first profile.

## 7. Future qualification

| Witness | Required behavior for the selected platform profile |
| --- | --- |
| Real panel | The normal native app displays interactive HTML next to ordinary controls. No screenshot, browser replacement of the host screen, or second Halcyon App. |
| Resize and input | Actual native focus can enter and leave. Resizing and scale changes move the exact panel and hit area together. Input is delivered once to the eligible owner. |
| Blocking modal or competing overlay | The web panel cannot remain an active background target or visually cover a required modal. Unsupported overlap is reported and the prescribed suppress/restore path is verified. |
| Switching and closing | Hide/reopen the admitted view and retire it under a window/parent close. Late readiness/navigation/activation cannot revive a closed or superseded panel. |
| Content policy and backend refusal | Rejected content, unsupported platform/placement and backend failure leave native controls usable, with no arbitrary host messages or grants. |
| No adoption by an unrelated app | The ordinary renderer, native Markdown, controls, input and application startup are unchanged without a requested foreign panel. |

Offscreen page-to-texture compositing, arbitrary WebViews in scroll
fragments, audio routing across browser engines, secure external-auth
flows, global backend selection and cross-platform parity require their own
decisions and native proofs. This Draft does not claim release support or
enable a backend.
