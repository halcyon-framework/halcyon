// =============================================================================
// SPEC-HAL-260A: PropertyEditor (v2 rewrite)
// =============================================================================
//
// In-progress rewrite of `src/widgets/property_editor/` per SPEC-HAL-260A.
// During migration, both `property_editor` (old, SPEC-HAL-260) and
// `property_editor_v2` (new, SPEC-HAL-260A) coexist under `src/widgets/`.
// Final cutover happens in Step 4 Phase F:
//   F1  swap imports in `src/widgets/mod.rs`
//   F2  delete `src/widgets/property_editor/`
//   F3  mark SPEC-HAL-260 superseded (header in old SPEC)
//
// Module location and migration policy: SPEC-HAL-260A §4.2.
// Task sequence: `docs/PropertyEditor-Rewrite-Plan-Step-4.md`.
//
// This file is intentionally banner-only. Submodules (`types`, `policy`,
// `core`, `editor_registry`, `body`, `property_editor`, `footer`) are
// added in T2 onward as each lands.
