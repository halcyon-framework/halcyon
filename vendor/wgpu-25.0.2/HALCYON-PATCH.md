# Local WebGPU completion correction

This is the published `wgpu` 25.0.2 package. The upstream MIT and Apache-2.0
licenses are retained alongside the source. Its native backend and public API
are unchanged.

The sole source correction replaces the WebGPU backend's unimplemented
`Queue::on_submitted_work_done` with the real `GPUQueue.onSubmittedWorkDone()`
Promise. The callback runs only after successful resolution. On rejection,
the callback and its captured resources remain quarantined; the browser error
is thrown without claiming completion or allowing resource reuse.

The ordinary non-atomic browser target also selects upstream's
`fragile-send-sync-non-atomic-wasm` capability. This does not authorize WASM
atomics, worker sharing, or a multithreaded browser runtime.

Upstream package archive SHA-256 is recorded in the probe's private
`vendor-provenance.json` receipt. Cargo's root patch pins this exact local
source; no registry cache file is modified.
