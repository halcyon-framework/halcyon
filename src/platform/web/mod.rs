//! Browser event-loop activation before asynchronous renderer initialization.

use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use winit::event::{Event, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::platform::web::EventLoopExtWebSys;
use winit::window::WindowId;

type Handler = Box<dyn FnMut(Event<()>, &ActiveEventLoop)>;

/// The bootstrap owns no UI tree. It transfers one complete runtime callback
/// after the host has supplied a real nonempty primary-window size.
pub(crate) struct BrowserAppLoop {
    handler: Rc<RefCell<Option<Handler>>>,
    ready: Option<JsFuture>,
    proxy: EventLoopProxy<()>,
}

impl BrowserAppLoop {
    pub(crate) fn start(event_loop: EventLoop<()>, primary: WindowId) -> Self {
        let proxy = event_loop.create_proxy();
        let handler: Rc<RefCell<Option<Handler>>> = Rc::new(RefCell::new(None));
        let target = handler.clone();
        let mut resolve_size = None;
        let promise = js_sys::Promise::new(&mut |resolve, _reject| {
            resolve_size = Some(resolve);
        });
        event_loop.spawn(move |event, active| {
            if let Some(handler) = target.borrow_mut().as_mut() {
                handler(event, active);
            } else if matches!(&event, Event::WindowEvent {
                window_id,
                event: WindowEvent::Resized(size),
            } if *window_id == primary && size.width > 0 && size.height > 0)
            {
                if let Some(resolve) = resolve_size.take() {
                    resolve
                        .call0(&JsValue::UNDEFINED)
                        .expect("internal browser size promise must resolve");
                }
            }
        });
        Self {
            handler,
            ready: Some(JsFuture::from(promise)),
            proxy,
        }
    }

    pub(crate) async fn wait_for_initial_size(&mut self) -> Result<(), JsValue> {
        self.ready
            .take()
            .expect("one browser activation")
            .await
            .map(|_| ())
    }

    pub(crate) fn install(self, handler: impl FnMut(Event<()>, &ActiveEventLoop) + 'static) {
        let previous = self.handler.replace(Some(Box::new(handler)));
        assert!(
            previous.is_none(),
            "browser runtime is installed exactly once"
        );
        self.proxy
            .send_event(())
            .expect("browser activation wake failed");
    }
}
