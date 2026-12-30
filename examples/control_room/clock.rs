//! One bounded wake source owned by the selected live sheet, never by a global timer.

use halcyon::core::app::UiWakeHandle;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use web_time::Instant;

pub(super) struct Clock {
    pending:  Arc<AtomicBool>,
    last:     Instant,
    #[cfg(not(target_arch = "wasm32"))]
    stop:     Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
    #[cfg(not(target_arch = "wasm32"))]
    worker:   Option<std::thread::JoinHandle<()>>,
    #[cfg(target_arch = "wasm32")]
    interval: i32,
    #[cfg(target_arch = "wasm32")]
    callback: wasm_bindgen::closure::Closure<dyn FnMut()>,
}

impl Clock {
    pub fn new(wake: UiWakeHandle) -> Self {
        let pending = Arc::new(AtomicBool::new(false));
        let signal = pending.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let stop = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
            let shutdown = stop.clone();
            let worker = std::thread::spawn(move || {
                let (lock, condition) = &*shutdown;
                let mut stopped = lock.lock().expect("clock shutdown owner");
                let mut interval = std::time::Duration::from_secs(2);
                loop {
                    let result = condition.wait_timeout_while(stopped, interval, |stopped| !*stopped).expect("clock wait");
                    stopped = result.0;
                    if *stopped {
                        break;
                    }

                    interval = std::time::Duration::from_millis(1000);
                    if !signal.swap(true, Ordering::Release) && wake.wake().is_err() {
                        break;
                    }
                }
            });
            Self {
                pending,
                last: Instant::now(),
                stop,
                worker: Some(worker),
            }
        }

        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            let callback = wasm_bindgen::closure::Closure::wrap(Box::new(move || {
                if !signal.swap(true, Ordering::Release) {
                    if let Err(error) = wake.wake() {
                        web_sys::console::error_1(&error.to_string().into());
                    }
                }
            }) as Box<dyn FnMut()>);
            let interval = web_sys::window()
                .expect("browser window")
                .set_interval_with_callback_and_timeout_and_arguments_0(callback.as_ref().unchecked_ref(), 1000)
                .expect("browser clock registration");
            Self {
                pending,
                last: Instant::now(),
                interval,
                callback,
            }
        }
    }

    pub fn take(&mut self) -> Option<f64> {
        if !self.pending.swap(false, Ordering::Acquire) {
            return None;
        }

        let now = Instant::now();
        let elapsed = now.duration_since(self.last).as_secs_f64();
        self.last = now;
        Some(elapsed)
    }
}

impl Drop for Clock {
    fn drop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            *self.stop.0.lock().expect("clock shutdown owner") = true;
            self.stop.1.notify_one();
            if let Some(worker) = self.worker.take() {
                worker.join().expect("owned clock stops without waiting for its deadline");
            }
        }

        #[cfg(target_arch = "wasm32")]
        {
            web_sys::window().expect("browser window").clear_interval_with_handle(self.interval);
        }
    }
}
