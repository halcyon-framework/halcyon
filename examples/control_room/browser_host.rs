//! Browser window events for the ordinary Control Room application.

use super::{Actions, Command, ControlRoom, Page, config};
use halcyon::core::{app::App, frame_realization::AppFrameObserver, theme::Theme};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{Event, Window};

const READY: &str = "halcyon-control-room-ready";
const ERROR: &str = "halcyon-control-room-error";
const LIGHT: &str = "halcyon-control-room-light";
const DARK: &str = "halcyon-control-room-dark";
const IS_LIGHT: &str = "halcyon-control-room-is-light";
const IS_DARK: &str = "halcyon-control-room-is-dark";
const PAGES: [&str; 5] = [
    "halcyon-control-room-is-page-1",
    "halcyon-control-room-is-page-2",
    "halcyon-control-room-is-page-3",
    "halcyon-control-room-is-page-4",
    "halcyon-control-room-is-page-5",
];

pub(crate) fn run_web() {
    let window = web_sys::window().expect("browser window");
    let width = window.inner_width().expect("browser host width").as_f64().expect("numeric host width") as f32;
    let height = window.inner_height().expect("browser host height").as_f64().expect("numeric host height") as f32;
    let (page, dark) = startup_options(&window.location().hash().unwrap_or_default());
    let theme = if dark { Theme::dark() } else { Theme::light() };
    let (config, observer) = config().with_size(width, height).with_theme(theme).with_frame_realization_observer();

    let presentation = match FirstPresentation::start(window.clone(), observer) {
        Ok(presentation) => presentation,
        Err(error) => {
            report_error(&format!("Could not observe Control Room presentation: {error:?}"));
            return;
        }
    };
    let mut room = ControlRoom::new(page);
    room.browser = Some(Host {
        window,
        dark,
        page: None,
        presentation,
        palette: None,
    });
    App::new(config).run_with_startup_error_handler(room, |error| report_error(&error.to_string()));
}

fn startup_options(fragment: &str) -> (Page, bool) {
    let mut page = Page::Console;
    let mut dark = true;
    for (name, value) in fragment.trim_start_matches('#').split('&').filter_map(|part| part.split_once('=')) {
        match name {
            "page" => page = value.parse().ok().and_then(Page::from_number).unwrap_or(Page::Console),
            "theme" => dark = value != "light",
            _ => {}
        }
    }

    (page, dark)
}

pub(crate) fn report_error(detail: &str) {
    web_sys::console::error_1(&detail.into());
    if let Some(window) = web_sys::window() {
        dispatch(&window, ERROR);
    }
}

fn dispatch(window: &Window, name: &str) {
    if let Err(error) = Event::new(name).and_then(|event| window.dispatch_event(&event)) {
        web_sys::console::error_1(&error);
    }
}

pub(super) struct Host {
    window:       Window,
    dark:         bool,
    page:         Option<Page>,
    presentation: Rc<FirstPresentation>,
    palette:      Option<PaletteListener>,
}

impl Host {
    pub(super) fn bind_palette(&mut self, actions: &Actions) {
        self.palette = None;
        match PaletteListener::new(self.window.clone(), actions.clone()) {
            Ok(listener) => self.palette = Some(listener),
            Err(error) => report_error(&format!("Could not listen for Control Room palette requests: {error:?}")),
        }
    }

    pub(super) fn publish_palette(&mut self, dark: bool) {
        if self.dark != dark {
            self.dark = dark;
            dispatch(&self.window, if dark { IS_DARK } else { IS_LIGHT });
        }
    }

    pub(super) fn publish_page(&mut self, page: Page) {
        if self.page == Some(page) {
            return;
        }

        self.page = Some(page);
        let window = self.window.clone();
        let callback = Closure::once_into_js(move || dispatch(&window, PAGES[page.index()]));
        self.window.queue_microtask(callback.unchecked_ref());
    }

    pub(super) fn observe_presentation(&self) {
        self.presentation.observe();
    }
}

struct PaletteListener {
    window:   Window,
    callback: Closure<dyn FnMut(Event)>,
}

impl PaletteListener {
    fn new(window: Window, actions: Actions) -> Result<Self, JsValue> {
        let callback = Closure::wrap(Box::new(move |event: Event| {
            actions(Command::BrowserPalette { dark: event.type_() == DARK });
        }) as Box<dyn FnMut(Event)>);
        let listener = Self { window, callback };
        for event in [LIGHT, DARK] {
            listener
                .window
                .add_event_listener_with_callback(event, listener.callback.as_ref().unchecked_ref())?;
        }

        Ok(listener)
    }
}

impl Drop for PaletteListener {
    fn drop(&mut self) {
        for event in [LIGHT, DARK] {
            let _ = self.window.remove_event_listener_with_callback(event, self.callback.as_ref().unchecked_ref());
        }
    }
}

struct FirstPresentation {
    window:   Window,
    waiting:  RefCell<Option<AppFrameObserver>>,
    request:  Cell<Option<i32>>,
    callback: Closure<dyn FnMut()>,
}

impl FirstPresentation {
    fn start(window: Window, observer: AppFrameObserver) -> Result<Rc<Self>, JsValue> {
        let presentation = Rc::new_cyclic(|this: &Weak<Self>| {
            let this = this.clone();
            let callback = Closure::wrap(Box::new(move || {
                if let Some(presentation) = this.upgrade() {
                    presentation.on_browser_frame();
                }
            }) as Box<dyn FnMut()>);
            Self {
                window,
                waiting: RefCell::new(Some(observer)),
                request: Cell::new(None),
                callback,
            }
        });
        presentation.schedule()?;

        Ok(presentation)
    }

    fn schedule(&self) -> Result<(), JsValue> {
        let request = self.window.request_animation_frame(self.callback.as_ref().unchecked_ref())?;
        self.request.set(Some(request));
        Ok(())
    }

    fn observe(&self) {
        let mut waiting = self.waiting.borrow_mut();
        let presented = waiting.as_ref().and_then(AppFrameObserver::latest).is_some_and(|frame| {
            // The browser example has only the primary surface, including its dialogs.
            let [primary] = frame.surfaces() else { return false };
            primary.output_produced() && primary.submitted() && primary.presented_called()
        });
        if presented {
            *waiting = None;
        }
    }

    fn on_browser_frame(&self) {
        self.request.set(None);
        self.observe();
        // The app may be idle after its first submission. Observe without requesting an app frame.
        if self.waiting.borrow().is_none() {
            dispatch(&self.window, READY);
        } else if let Err(error) = self.schedule() {
            report_error(&format!("Could not observe Control Room presentation: {error:?}"));
        }
    }
}

impl Drop for FirstPresentation {
    fn drop(&mut self) {
        if let Some(request) = self.request.take() {
            let _ = self.window.cancel_animation_frame(request);
        }
    }
}
