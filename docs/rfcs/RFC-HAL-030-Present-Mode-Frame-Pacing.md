# **RFC-HAL-030: Present Mode & Frame Pacing**

**Author:** Daedalus
**Date:** 2025-11-24
**Status:** Design – Not Implemented
**Scope:** Rendering Pipeline, Windowing, Timing
**Purpose:** Define deterministic, low-latency frame presentation and pacing rules for Halcyon's renderer to ensure 144–360 Hz stability and prevent jitter across platforms and GPUs.

---

## Implementation Status

**Not implemented**

The renderer uses `PresentMode::AutoVsync` but lacks the deterministic frame pacing logic, adaptive refresh rate handling, and frame timing controls described in this RFC.

---

## 1. Purpose

This RFC establishes a **deterministic, cross-platform presentation model** for Halcyon’s WGPU-based renderer.

Goals:

* Lock frame presentation to a stable, predictable timeline
* Minimize latency (trading-grade responsiveness)
* Avoid jitter, micro-stutter, and adaptive present-mode quirks
* Provide consistent behavior across Vulkan/DX12/Metal
* Fix WGPU’s inconsistent default present modes on some drivers

This is critical for trading UIs where:

* micro-latency matters
* chart scrolling must be smooth
* cursor motion and hover events must feel immediate

---

## 2. Background & Problems

WGPU abstracts OS graphics APIs, but:

* GPU drivers often expose nonstandard present modes
* Vulkan occasionally reports weird modes (`1000361000`, seen in your logs)
* Default modes differ per backend and per GPU vendor
* Frame pacing becomes inconsistent (jitter, irregular frame intervals)
* High-refresh-rate monitors (144–360 Hz) reveal these defects vividly

Additionally:

* Timer precision varies across OS
* Winit’s `request_redraw()` interacts poorly with vsync if misused
* Unthrottled rendering produces unnecessary heat & power draw

Halcyon needs a **strict, predictable** frame loop.

---

## 3. Present Mode Categories

WGPU/Winit abstract present modes into several categories:

### **Immediate**

* No vsync
* Lowest latency
* Can tear
* Perfect for charts and cursor-heavy UIs

### **Mailbox (Low-Latency Vsync)**

* Vsync enabled
* Zero queue backlog
* No tearing
* Ideal for 120+ Hz displays
* Best for general UI

### **Fifo (Guaranteed Vsync)**

* Always vsync
* Lowest jitter
* But ~1 frame latency added
* Good for mobile or low-end hardware

### **Relaxed Fifo**

* Same as Fifo
* Allows dropping frames
* Rarely desired

### **Weird Vendor-Specific Modes**

(e.g., the `1000361000` you saw)

* Drivers report nonstandard Vulkan present modes
* Should be treated as unknown
* Must fall back to safe defaults

---

## 4. Halcyon Present Mode Standard

### Halcyon exposes three modes:

```
enum PresentMode {
    UltraLowLatency,   // Immediate
    VsyncLowLatency,   // Mailbox if available, else Fifo
    VsyncStable,       // Fifo only
}
```

### Default:

```
PresentMode::VsyncLowLatency
```

This matches typical professional workstation behavior:

* low latency
* no tearing
* avoid jittering

---

## 5. Selection Logic

### 5.1 Map Halcyon → WGPU modes

```
UltraLowLatency → IMMEDIATE
VsyncLowLatency → MAILBOX if supported, else FIFO
VsyncStable     → FIFO
```

### 5.2 Sanitization

When WGPU returns unusual modes (like the Vulkan code in your logs):

* Ignore it
* Log warning once
* Substitute with the fallback
* Do NOT spam (rate-limit or mark as “already warned”)

### 5.3 Recreate Swapchain on Mode Switch

Changing present mode requires:

* full swapchain recreate
* pipeline compatibility preserved
* textures/surfaces remain valid

Renderer must provide:

```
renderer.set_present_mode(PresentMode)
```

with live switching.

---

## 6. Frame Pacing

Halcyon requires **monotonic frame pacing**:

* Use `Instant` only
* Never use wall-clock time
* Maintain moving average of GPU frame times
* Adjust pacing to target refresh rate

### 6.1 Modes

#### **Unlocked (UltraLowLatency)**

* Render as fast as possible
* No timer throttling
* `request_redraw()` every frame
* Use CPU/GPU just enough to avoid starvation
* Skip CPU sleeps entirely

#### **Sync-to-VBlank (VsyncLowLatency & VsyncStable)**

Implement pacing loop:

1. Predict next vsync (based on monitor Hz)
2. Ensure CPU side stays slightly ahead
3. Avoid rendering too early (queue stall)
4. Avoid rendering too late (missed vblank)

Target:

```
frame_duration = 1 / monitor_refresh_rate
```

Use a high-precision sleep until ~80% of target, then spin-wait final microseconds.

---

## 7. Event Loop Integration

Winit's behavior varies across platforms.

Halcyon requires:

### **AboutToWait → request_redraw() ALWAYS**

This ensures:

* continuous rendering
* no “dead frames”
* no random pauses

### **Resized event**

* Full renderer.resize()
* Force a reflow (root dirty)
* Force refresh of swapchain
* Immediately request_redraw()

### **Input events**

* Should NOT directly trigger draw
* State updates mark dirty
* Next AboutToWait handles the actual redraw

---

## 8. Swapchain Rebuild Rules

Rebuild swapchain when:

* PresentMode changes
* Surface size changes
* DPI scaling changes
* GPU resets
* OS display changes refresh rate

Swapchain rebuild is synchronous and must:

* preserve frame pacing state
* never drop pending input state
* recreate all dependent textures

---

## 9. Implementation Checklist

### Phase 1 — Mode Abstraction

* [ ] Add `PresentMode` enum
* [ ] Add selection mapping → WGPU backend
* [ ] Add fallback for unknown modes
* [ ] Rate-limit warnings

### Phase 2 — Renderer

* [ ] Integrate present mode into swapchain creation
* [ ] Add `renderer.set_present_mode()`
* [ ] Implement safe rebuild logic
* [ ] Expose current mode to UI (debug/overlay)

### Phase 3 — Frame Loop

* [ ] Implement deterministic pace loop
* [ ] High-precision sleep + spin-wait
* [ ] Use monotonic time only
* [ ] Track frame history for stability

### Phase 4 — Testing

* [ ] 60/120/144/240/360 Hz test
* [ ] Window resize stress test
* [ ] Multi-monitor test
* [ ] GPU hotplug test
* [ ] Logs: ensure no repeated spam
  (Your “Unrecognized present mode 1000361000” problem is solved here.)

---

## 10. Expected Outcome

With this RFC implemented:

* Smooth, jitter-free rendering
* True 120–360 Hz performance
* Correct behavior across Vulkan/DX12/Metal
* No more present-mode spam
* Proper throttling and pacing
* Stable trading-grade UI on all hardware

Halcyon becomes visually stable, low-latency, and predictable.
