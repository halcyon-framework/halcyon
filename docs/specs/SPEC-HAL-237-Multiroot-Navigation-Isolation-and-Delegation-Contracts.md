# SPEC-HAL-237: Multiroot Navigation Isolation and Delegation Contracts

**Status:** Draft (Binding upon adoption)
**Layer:** Navigation Authority / Application Orchestration
**Owner:** Core Architecture
**Depends On:** SPEC-HAL-002, SPEC-HAL-228, SPEC-HAL-229, SPEC-HAL-231, SPEC-HAL-232, SPEC-HAL-235
**Applies To:** Multi-pane applications, split views, embedded workflows, inspectors, tool panels, nested navigation contexts

---

## 1. Purpose

This SPEC defines multiroot navigation isolation and delegation in Halcyon.

It formalizes how multiple navigation roots can coexist within a single application, how they are isolated from one another, and how (and when) navigation authority may be delegated across roots.

The objective is to prevent:
- accidental cross-root navigation
- implicit coupling between unrelated UI regions
- global back-stack corruption

---

## 2. Scope

This SPEC governs:
- definition of navigation roots
- isolation guarantees between roots
- explicit delegation contracts
- interaction between roots and focus / overlays

This SPEC does not define:
- surface rendering
- layout composition
- widget-level navigation triggers

---

## 3. Definitions

### Navigation Root

An independent navigation authority managing its own navigation state and history.

### Root Domain

The scope within which a navigation root is authoritative.

### Delegation

An explicit handoff of navigation authority from one root to another.

---

## 4. Root Isolation Model

### 4.1 Independent State

Each navigation root owns:
- its own NavigationHost
- its own navigation path
- its own guard configuration

### INV-237-A1

Navigation state must not be shared across roots.

---

### 4.2 No Implicit Cross-Root Effects

Navigation events in one root must not:
- modify another root's state
- trigger surface changes in another root
- affect another root's history

### INV-237-A2

Cross-root navigation is forbidden without delegation.

---

## 5. Root Identification

Each navigation root must have:
- a stable root identifier
- a well-defined ownership boundary

Root identity must be explicit and durable for the lifetime of the root.

---

## 6. Delegation Contracts

### 6.1 Explicit Delegation Only

Delegation must be:
- explicitly declared
- unidirectional
- bounded in scope

### INV-237-D1

Implicit delegation is forbidden.

---

### 6.2 Delegation Trigger

Delegation may occur only through:
- explicit navigation intents
- application-level orchestration

Widgets must not directly delegate navigation authority.

---

### 6.3 Delegation Semantics

When delegation occurs:
- the source root suspends navigation
- the target root becomes active
- no state merging occurs

Delegation is not inheritance.

---

## 7. Back Navigation Rules

Back navigation is root-local.

### INV-237-B1

A back action affects only the currently active root.

Cross-root back traversal is forbidden unless explicitly delegated.

---

## 8. Focus and Input Interaction

Focus routing follows the active navigation root.

When delegation occurs:
- focus is transferred to the target root
- source root focus is suspended

This must align with SPEC-HAL-235.

---

## 9. Overlay Interaction

Overlays are scoped to their owning root.

### INV-237-O1

An overlay must not outlive its navigation root.

Delegation must either:
- dismiss overlays
- or explicitly rebind them to the target root

---

## 10. Lifecycle and Termination

When a navigation root is terminated:
- all associated navigation state is discarded
- all associated overlays are invalidated
- no delegation may occur afterward

Root termination is final.

---

## 11. Failure Handling

If a navigation intent targets an inactive or terminated root:
- the intent must be rejected
- no fallback root may be chosen

### INV-237-F1

Navigation failure must be explicit.

---

## 12. Forbidden Patterns

### INV-237-F2

No global navigation stack.

### INV-237-F3

No shared guards across roots.

### INV-237-F4

No widget-driven root switching.

### INV-237-F5

No implicit root activation.

---

## 13. Non-Goals

This SPEC does not address:
- window management
- cross-process navigation
- persistence or restoration of roots

---

## 14. Summary (Normative)

- Navigation roots are isolated
- Authority does not bleed across roots
- Delegation is explicit and constrained
- Back navigation is root-local
- Lifecycle boundaries are strict
