# Renderer RFC Status Summary — November 2025

**Generated:** 2025-11-30
**Scope:** Renderer-related RFCs (HAL-027–086, RFC-R-001–020)

---

## Summary

| Status | Count |
|--------|-------|
| Implemented | 2 |
| Partially Implemented | 3 |
| Not Implemented | 31 |

---

## RFC Status List

### HAL Series (Renderer Infrastructure)

| RFC | Title | Status |
|-----|-------|--------|
| RFC-HAL-027 | SceneGraph Batching & Draw-Call Minimization | **Partially Implemented** |
| RFC-HAL-028 | Modular Shader Pipelines | Not Implemented |
| RFC-HAL-029 | Glyph Atlas Cache | **Implemented** |
| RFC-HAL-030 | Present Mode & Frame Pacing | Not Implemented |
| RFC-HAL-034 | GPU Text Path Merging | Not Implemented |
| RFC-HAL-040 | GPU Resource Lifetime Management | Not Implemented |
| RFC-HAL-063 | Image Loading, Caching & Async Raster Assets | Not Implemented |
| RFC-HAL-064 | macOS Subpixel Text Renderer | Not Implemented |
| RFC-HAL-066 | Unified Glyph Raster Pipeline | **Implemented** |
| RFC-HAL-067 | Subpixel & SDF Text Rendering v2 | Not Implemented |
| RFC-HAL-068 | Text Compositing Effects | Not Implemented |
| RFC-HAL-069 | Animated Text Effects | Not Implemented |
| RFC-HAL-081 | The Halcyon Compositor v1 | Not Implemented |
| RFC-HAL-084 | RenderGraph v2 | Not Implemented |
| RFC-HAL-085 | Halcyon Shader Suite v1 | **Partially Implemented** |
| RFC-HAL-086 | Scroll & Viewport System | Not Implemented |

### RFC-R Series (GPU Rendering Primitives)

| RFC | Title | Status |
|-----|-------|--------|
| RFC-R-001 | Clip Stack Rework | Not Implemented |
| RFC-R-002 | GPU Clip Shaders & Rounded Masks | Not Implemented |
| RFC-R-003 | GPU Path Rendering Primer | Not Implemented |
| RFC-R-004 | GPU Path Renderer (MSAA Vector Pipeline v1) | Not Implemented |
| RFC-R-005 | GPU Distance Field Renderer (Vector SDF Pipeline v2) | Not Implemented |
| RFC-R-006 | GPU Vector Stroke Engine | Not Implemented |
| RFC-R-007 | GPU Blend Engine v1 | Not Implemented |
| RFC-R-008 | GPU Composition Graph v1 | Not Implemented |
| RFC-R-009 | GPU Gradient Pipeline v1 | Not Implemented |
| RFC-R-010 | GPU Procedural Pattern Fills v1 | Not Implemented |
| RFC-R-011 | GPU Blend Modes & Composite Operators | Not Implemented |
| RFC-R-012 | GPU Gradients v2 | Not Implemented |
| RFC-R-013 | GPU Shadows & Soft Masking Pipeline | Not Implemented |
| RFC-R-014 | GPU Drop Shadows & Ambient Soft Shadows | Not Implemented |
| RFC-R-015 | GPU Border Effects v2 | Not Implemented |
| RFC-R-016 | Stroke Tessellation v2 | Not Implemented |
| RFC-R-017 | Advanced Fill Tessellation v2 | Not Implemented |
| RFC-R-018 | Pattern & Gradient Fill Engine v1 | Not Implemented |
| RFC-R-019 | Nine-Patch & Border-Image Rendering | Not Implemented |
| RFC-R-020 | GPU Scissoring, Layered Rect Clips & Stencilless Clip Regions | Not Implemented |

---

## Existing Engine Subsystems in Code

The following renderer modules/files currently exist:

### Core Renderer
- `src/renderer/mod.rs` — Module exports
- `src/renderer/wgpu_renderer.rs` — WgpuRenderer, inline WGSL shaders (rect, text)
- `src/renderer/batcher.rs` — Batcher, DrawBatchKey, FrameBatches, clip stack

### Glyph/Text Pipeline
- `src/renderer/glyph_atlas.rs` — GlyphAtlas, GlyphKey, AtlasEntry, SkylinePacker
- `src/core/glyph_quad.rs` — GlyphToQuadParams, build_quad_from_glyph
- `src/core/scene.rs` — SceneGraph, SceneNode, TextQuad, SceneSwapchain

### Platform Text Backends
- `src/platform/native_font_backend_directwrite.rs` — DirectWrite rasterizer (Windows)
- `src/platform/native_font_backend_coretext.rs` — CoreText rasterizer (macOS)
- `src/platform/native_font_backend_freetype.rs` — FreeType rasterizer (Linux)

### Implemented Shaders (inline WGSL)
- Rect shader (solid fill, basic blending)
- Text shader (grayscale alpha, gamma compensation)

---

## Not Implemented

The following capabilities from the RFCs do not exist in the codebase:

- Modular shader pipeline registry
- Image rendering pipeline
- GPU path rendering (MSAA, SDF)
- GPU stroke engine
- GPU gradient/pattern fills
- GPU blend modes beyond basic alpha
- GPU shadows/effects
- Compositor (surfaces, layers, overlays)
- RenderGraph multi-pass orchestration
- Scroll/viewport system
- Rounded-rect clipping (shader-based)
- Nine-patch/border-image rendering
