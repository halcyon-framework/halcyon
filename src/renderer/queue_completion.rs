// Register submitted-work completion on the original queue.
pub(crate) fn on_submitted_work_done(queue: &wgpu::Queue, callback: impl FnOnce() + super::gpu_custody::GpuCompletionCallback) {
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    if let Some(queue) = queue.as_webgpu() {
        // Get the browser queue's promise before spawning the local await.
        let completion = queue.on_submitted_work_done();

        wasm_bindgen_futures::spawn_local(async move {
            match wasm_bindgen_futures::JsFuture::from(completion).await {
                Ok(_) => callback(),
                Err(error) => {
                    // Rejection leaves completion unconfirmed, so quarantine
                    // the captured custody by forgetting the callback.
                    core::mem::forget(callback);
                    tracing::error!("WebGPU queue completion was not confirmed: {error:?}");
                    wasm_bindgen::throw_val(error);
                }
            }
        });

        return;
    }

    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown", target_feature = "atomics")))]
    queue.on_submitted_work_done(callback);

    #[cfg(all(target_arch = "wasm32", target_os = "unknown", target_feature = "atomics"))]
    {
        // A foreign backend leaves completion unconfirmed on this profile.
        // Keep the callback's captures alive when refusing the backend.
        core::mem::forget(callback);
        wasm_bindgen::throw_str("Atomic browser GPU custody requires a WebGPU queue");
    }
}
