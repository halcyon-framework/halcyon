# SPEC-HAL-239: System File Dialog Bridge — Intent and Authority

**Status:** Draft
**Layer:** Application Bridge / OS Integration Layer
**Scope:** File Open, File Save, Directory Selection
**Owner:** Application Runtime Team
**Applies To:** All runtime-initiated file interactions, system modal requests

---

## 0. Purpose

This SPEC defines the structural contract and authority model for interacting with system-provided file dialogs (open/save), establishing that Halcyon does not reimplement these surfaces and instead delegates to the OS.

It clarifies the non-widget nature of these interactions and sets rules for intent dispatch, result resolution, and security boundaries.

---

## 1. Invariants

### INV-239.1: OS UI Is Canonical

File dialogs are owned, rendered, and governed by the host operating system. Halcyon does not recreate them.

- UI is not themeable, stylable, or interceptable
- Dialog window is managed entirely by the OS

### INV-239.2: Intent-Driven Invocation

File dialog interaction is triggered via a typed intent, not via direct control instantiation.

- Example: `Intent::OpenFile(OpenFileParams)`
- App logic issues the intent; runtime fulfills it

### INV-239.3: Async and Non-Blocking

Dialog invocation is asynchronous. Control flow does not block.

- Result arrives via future, callback, or message channel
- Canceled dialog = null or error variant

### INV-239.4: Scope-Limited Access

File selection results must be scoped and sandboxed based on app permissions.

- File handles or paths must respect runtime security constraints
- Dialog may enforce starting directory, filters, mode

### INV-239.5: No Visual Composition

System file dialogs are not visual children of the Halcyon view tree.

- No layering, no z-order control
- No parent layout participation

---

## 2. Supported Modes

- **OpenFile** — single or multi-file selection
- **SaveFile** — target path for saving
- **PickDirectory** — folder selection

All modes are configured via parameter structs. The dialog bridge dispatches based on these parameters.

---

## 3. Dispatch and Resolution Flow

```
[UI Control] --> [Dispatch Intent: OpenFile]
    |
    v
[System File Dialog]
    |
    v
[Result: FilePath(s) or Cancel]
    |
    v
[Return to Caller (Async Result)]
```

---

## 4. Integration Notes

- Dialogs may appear modal but must not freeze event loop
- Integration layer must abstract platform-specific APIs
- Caller should not assume result path structure

---

## 5. Out of Scope

- Virtual file systems or sandbox emulation
- Asset browsing UI (see HAL-240+)
- Cloud file pickers or remote mounts
