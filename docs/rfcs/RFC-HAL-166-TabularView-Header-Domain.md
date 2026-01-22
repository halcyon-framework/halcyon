**INVARIANT-4:**  
Header cell identity is stable across:

- scrolling
- virtualization
- column visibility toggling

Header identity must never be frame-derived.

---

## 6. Interaction Routing

Header input routing is isolated.

**INVARIANT-5:**  
Pointer events entering header bounds are routed exclusively to the Header Domain.

**INVARIANT-6:**  
Header interactions may emit **intent directives** but must not mutate state directly.

Examples of allowed intents:

- request sort toggle
- request column resize start
- request column context menu

Actual mutations are resolved upstream.

---

## 7. Hit-Testing Rules

Hit-testing is performed against header-local geometry only.

Forbidden:

- forwarding header hits into body rows
- body widgets intercepting header input
- geometry inference during hit-testing

Hit zones must be explicitly defined.

---

## 8. Rendering Constraints

Headers are rendered in their own structural pass.

**INVARIANT-7:**  
Headers may not read body geometry or row state.

Visual styling is permitted but non-authoritative.

---

## 9. Forbidden Behaviors

Explicitly illegal:

- computing column widths in header code
- resizing columns directly from header handlers
- sorting data inside header widgets
- collapsing header into body rows
- conditional header existence per column

---

## 10. Scope Boundaries

This RFC does **not** define:

- resize drag semantics
- sort behavior
- pinning
- multi-row headers
- footer domains

Those are layered later.

---

## 11. Relationship to Deprecated RFCs

This RFC replaces header-related intent from:

- RFC-HAL-117
- RFC-HAL-118M
- RFC-HAL-118L

No semantics are inherited.

---

## 12. Next RFC

RFC-HAL-167 will define:

**Body Domain, Row Projection, and Virtualization Wiring**
