//! HAL-018: preserve provenance at the source of the existing pointer events.
use std::cell::Cell;
use std::rc::Rc;

use core_graphics::display::CGDisplay;
use core_graphics::geometry::CGPoint;
use objc2::encode::{Encoding, RefEncode};
use objc2::rc::Retained;
use objc2::{msg_send, ClassType};
use objc2_app_kit::{NSEvent, NSEventType, NSWindow};

use super::monitor::{flip_window_screen_coordinates, get_display_id};
use super::window::WinitWindow;
use super::window_delegate::WindowDelegate;
use crate::window::WindowId;

#[repr(C)]
struct OpaqueCGEvent {
    _private: [u8; 0],
}

// AppKit's CGEventRef encoding is ^{__CGEvent=}. The opaque event is
// borrowed through NSEvent and is never dereferenced or owned here.
unsafe impl RefEncode for OpaqueCGEvent {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventGetLocation(event: *const OpaqueCGEvent) -> CGPoint;
}

fn original_event_location(event: &NSEvent) -> Option<CGPoint> {
    let cg_event: *const OpaqueCGEvent = unsafe { msg_send![event, CGEvent] };
    if cg_event.is_null() {
        return None;
    }
    Some(unsafe { CGEventGetLocation(cg_event) })
}

/// One observed Quartz desktop coordinate basis, in desktop points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeDesktopBasis {
    pub display: u32,
    pub main_display: u32,
    pub main_height: f64,
    pub display_bounds: [f64; 4],
    pub backing_scale: f64,
}

/// Actual AppKit outer frame and native outer size constraints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeGeometryObservation {
    pub basis: NativeDesktopBasis,
    pub outer: [f64; 4],
    pub minimum: [f64; 2],
    pub maximum: [f64; 2],
    pub window_number: i64,
    pub ordinary: bool,
}

impl NativeGeometryObservation {
    pub(crate) fn observe(window: &WinitWindow, expected_delegate: Option<&WindowDelegate>) -> Option<Self> {
        let delegate = WindowDelegate::current_for_window(window)?;
        if expected_delegate.is_some_and(|expected| !std::ptr::eq(expected, &*delegate)) {
            return None;
        }
        let screen = window.screen()?;
        let display = get_display_id(&screen);
        let main = CGDisplay::main();
        let bounds = CGDisplay::new(display).bounds();
        let frame = window.frame();
        let origin = flip_window_screen_coordinates(frame);
        let (minimum, maximum) = unsafe { (window.minSize(), window.maxSize()) };
        let basis = NativeDesktopBasis {
            display,
            main_display: main.id,
            main_height: main.bounds().size.height,
            display_bounds: [bounds.origin.x, bounds.origin.y, bounds.size.width, bounds.size.height],
            backing_scale: window.backingScaleFactor(),
        };
        let observation = Self {
            basis,
            outer: [origin.x, origin.y, frame.size.width, frame.size.height],
            minimum: [minimum.width, minimum.height],
            maximum: [maximum.width, maximum.height],
            window_number: unsafe { window.windowNumber() } as i64,
            ordinary: delegate.ordinary_geometry(&screen, frame),
        };
        if basis.backing_scale <= 0.0
            || !basis.backing_scale.is_finite()
            || !basis.main_height.is_finite()
            || !observation.outer.into_iter().all(f64::is_finite)
            || observation.outer[2] <= 0.0
            || observation.outer[3] <= 0.0
        {
            return None;
        }
        Some(observation)
    }
}

/// The originating AppKit primary pointer event, before Winit reduction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativePointerPhase {
    Down,
    Drag,
    Up,
}

#[derive(Debug)]
enum NativeDownEvent {
    AppKit {
        _event: Retained<NSEvent>,
    },
    #[cfg(test)]
    Fixture,
}

#[derive(Debug)]
struct NativePress {
    // Keep the original NSEvent, not NSApplication.currentEvent at a later cut.
    // No native handoff operation is exposed until an exact terminal contract
    // can be established for the asynchronous AppKit drag.
    _down: NativeDownEvent,
    window: WindowId,
    window_number: i64,
    ended: Cell<bool>,
    last_sample: Cell<Option<(u64, f64)>>,
}

impl NativePress {
    fn new(window: WindowId, window_number: i64, down: NativeDownEvent) -> Rc<Self> {
        Rc::new(Self {
            _down: down,
            window,
            window_number,
            ended: Cell::new(false),
            last_sample: Cell::new(None),
        })
    }

    fn admit_sample(&self, window: WindowId, window_number: i64, phase: NativePointerPhase, timestamp: f64) -> Option<u64> {
        if self.ended.get() || self.window != window || self.window_number != window_number || !timestamp.is_finite() {
            return None;
        }
        let index = match self.last_sample.get() {
            None if phase == NativePointerPhase::Down => 1,
            Some((index, previous)) if phase != NativePointerPhase::Down && timestamp >= previous => index.checked_add(1)?,
            _ => return None,
        };
        self.last_sample.set(Some((index, timestamp)));
        Some(index)
    }
}

/// Opaque, non-Send provenance of a particular original native press/sample.
/// Copies retain the same source identity, including through deferred dispatch.
#[derive(Clone, Debug)]
pub struct NativePointerEvent {
    window: WindowId,
    press: Rc<NativePress>,
    phase: NativePointerPhase,
    number: i64,
    source_index: u64,
    timestamp: f64,
    position: [f64; 2],
    geometry: NativeGeometryObservation,
}

impl NativePointerEvent {
    pub fn window_id(&self) -> WindowId {
        self.window
    }
    pub fn phase(&self) -> NativePointerPhase {
        self.phase
    }
    pub fn event_number(&self) -> i64 {
        self.number
    }
    pub fn source_index(&self) -> u64 {
        self.source_index
    }
    pub fn timestamp(&self) -> f64 {
        self.timestamp
    }
    pub fn desktop_position(&self) -> [f64; 2] {
        self.position
    }
    pub fn geometry(&self) -> NativeGeometryObservation {
        self.geometry
    }
    pub fn same_press(&self, other: &Self) -> bool {
        self.window == other.window && Rc::ptr_eq(&self.press, &other.press)
    }
    pub fn source_press_ended(&self) -> bool {
        self.press.ended.get()
    }

    fn capture(window: &WinitWindow, event: &NSEvent, press: Rc<NativePress>, phase: NativePointerPhase) -> Option<Self> {
        // The CGEvent is the same originating event. Its location is already
        // in Quartz desktop coordinates, independent of subsequent window
        // movement. Do not recover it from a client point and a later frame.
        let native_window: &NSWindow = window;
        let native_number = unsafe { event.windowNumber() };
        if native_number != unsafe { native_window.windowNumber() } {
            return None;
        }
        let position = original_event_location(event)?;
        let geometry = NativeGeometryObservation::observe(window, None)?;
        Self::from_facts(
            WindowId(window.id()),
            press,
            phase,
            unsafe { event.eventNumber() } as i64,
            unsafe { event.timestamp() },
            [position.x, position.y],
            geometry,
        )
    }

    fn from_facts(
        window: WindowId,
        press: Rc<NativePress>,
        phase: NativePointerPhase,
        number: i64,
        timestamp: f64,
        position: [f64; 2],
        geometry: NativeGeometryObservation,
    ) -> Option<Self> {
        let bounds = geometry.basis.display_bounds;
        if !position.into_iter().all(f64::is_finite)
            || position[0] < bounds[0]
            || position[0] >= bounds[0] + bounds[2]
            || position[1] < bounds[1]
            || position[1] >= bounds[1] + bounds[3]
        {
            return None;
        }
        let source_index = press.admit_sample(window, geometry.window_number, phase, timestamp)?;
        Some(Self {
            window,
            press,
            phase,
            number,
            source_index,
            timestamp,
            position,
            geometry,
        })
    }
}

/// One source press lifetime in the actual originating view.
#[derive(Debug, Default)]
pub(super) struct NativePointerSource {
    press: Option<Rc<NativePress>>,
}

impl NativePointerSource {
    pub(super) fn retire(&mut self) {
        if let Some(old) = self.press.take() {
            old.ended.set(true);
        }
    }

    pub(super) fn down(&mut self, window: &WinitWindow, event: &NSEvent) -> Option<NativePointerEvent> {
        self.retire();
        if unsafe { event.r#type() } != NSEventType::LeftMouseDown {
            return None;
        }
        let press = NativePress::new(WindowId(window.id()), unsafe { window.windowNumber() } as i64, NativeDownEvent::AppKit { _event: event.retain() });
        let sample = NativePointerEvent::capture(window, event, press.clone(), NativePointerPhase::Down)?;
        self.press = Some(press);
        Some(sample)
    }

    pub(super) fn drag(&self, window: &WinitWindow, event: &NSEvent) -> Option<NativePointerEvent> {
        if unsafe { event.r#type() } != NSEventType::LeftMouseDragged {
            return None;
        }
        NativePointerEvent::capture(window, event, self.press.as_ref()?.clone(), NativePointerPhase::Drag)
    }

    pub(super) fn up(&mut self, window: &WinitWindow, event: &NSEvent) -> Option<NativePointerEvent> {
        self.finish(|press| {
            if unsafe { event.r#type() } != NSEventType::LeftMouseUp {
                return None;
            }
            NativePointerEvent::capture(window, event, press, NativePointerPhase::Up)
        })
    }

    fn finish(&mut self, capture: impl FnOnce(Rc<NativePress>) -> Option<NativePointerEvent>) -> Option<NativePointerEvent> {
        let press = self.press.take()?;
        let sample = capture(press.clone());
        press.ended.set(true);
        sample
    }
}

#[cfg(test)]
fn fixture_geometry(window_number: i64) -> NativeGeometryObservation {
    NativeGeometryObservation {
        basis: NativeDesktopBasis {
            display: 1,
            main_display: 1,
            main_height: 1200.0,
            display_bounds: [0.0, 0.0, 1800.0, 1200.0],
            backing_scale: 2.0,
        },
        outer: [100.0, 120.0, 400.0, 300.0],
        minimum: [240.0, 180.0],
        maximum: [500.0, 400.0],
        window_number,
        ordinary: true,
    }
}

// Test the actual source-token admission without creating or posting NSEvents.
#[cfg(test)]
pub(super) fn fixture_sequence(window: WindowId, number: i64) -> [NativePointerEvent; 3] {
    let press = NativePress::new(window, number, NativeDownEvent::Fixture);
    let geometry = fixture_geometry(number);
    let sample = |press, phase, event_number, timestamp, position| {
        NativePointerEvent::from_facts(window, press, phase, event_number, timestamp, position, geometry).unwrap()
    };
    let down = sample(press.clone(), NativePointerPhase::Down, 31, 1.0, [180.0, 200.0]);
    let drag = sample(press.clone(), NativePointerPhase::Drag, 32, 1.05, [240.0, 200.0]);
    let mut source = NativePointerSource { press: Some(press) };
    let up = source
        .finish(|press| Some(sample(press, NativePointerPhase::Up, 33, 1.1, [260.0, 200.0])))
        .unwrap();
    assert!(source.finish(|_| panic!("a source Up can retire its press only once")).is_none());
    [down, drag, up]
}

#[cfg(test)]
#[test]
fn hal424_native_source_refuses_foreign_stale_and_repeated_down() {
    let window = WindowId::from(1);
    let foreign = WindowId::from(2);
    let press = NativePress::new(window, 17, NativeDownEvent::Fixture);
    let geometry = fixture_geometry(17);
    let sample = |window, geometry, phase, timestamp| NativePointerEvent::from_facts(window, press.clone(), phase, 31, timestamp, [180.0, 200.0], geometry);
    assert!(sample(foreign, geometry, NativePointerPhase::Down, 1.0).is_none());
    assert!(sample(window, fixture_geometry(18), NativePointerPhase::Down, 1.0).is_none());
    assert!(sample(window, geometry, NativePointerPhase::Drag, 1.0).is_none());
    let down = sample(window, geometry, NativePointerPhase::Down, 1.0).unwrap();
    assert!(!down.source_press_ended());
    assert_eq!(down.source_index(), 1);
    assert_eq!(down.event_number(), 31);
    assert_eq!(down.timestamp(), 1.0);
    assert_eq!(down.desktop_position(), [180.0, 200.0]);
    assert_eq!(down.geometry(), geometry);
    assert!(down.same_press(&down.clone()));
    assert!(sample(window, geometry, NativePointerPhase::Down, 1.01).is_none());
    assert!(sample(window, geometry, NativePointerPhase::Drag, 0.99).is_none());
    let drag = sample(window, geometry, NativePointerPhase::Drag, 1.02).unwrap();
    assert!(down.same_press(&drag));
    assert_eq!(drag.source_index(), 2);
    let mut source = NativePointerSource { press: Some(press.clone()) };
    source.retire();
    assert!(down.source_press_ended());
    assert!(sample(window, geometry, NativePointerPhase::Down, 2.0).is_none());
    assert!(sample(window, geometry, NativePointerPhase::Drag, 2.0).is_none());
    assert!(source.finish(|_| panic!("retired press cannot publish a second terminal")).is_none());
    let [next_down, next_drag, next_up] = fixture_sequence(window, 17);
    assert!(!down.same_press(&next_down));
    assert!(next_down.same_press(&next_drag) && next_down.same_press(&next_up));
    assert_eq!([next_down.source_index(), next_drag.source_index(), next_up.source_index()], [1, 2, 3]);
    assert!(next_down.source_press_ended() && next_up.source_press_ended());
}

#[cfg(test)]
#[test]
fn hal424_native_cg_event_location_encoding() {
    use std::ffi::c_void;
    use std::ptr::NonNull;

    use core_graphics::event::{CGEventType, CGMouseButton};
    use core_graphics::event_source::CGEventSourceStateID;
    use core_graphics::sys::CGEventSourceRef;
    use objc2::msg_send_id;

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceCreate(state: CGEventSourceStateID) -> CGEventSourceRef;
        fn CGEventCreateMouseEvent(source: CGEventSourceRef, kind: CGEventType, location: CGPoint, button: CGMouseButton) -> *mut OpaqueCGEvent;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(value: *const c_void);
    }

    struct OwnedCf<T>(NonNull<T>);
    impl<T> Drop for OwnedCf<T> {
        fn drop(&mut self) {
            unsafe { CFRelease(self.0.as_ptr().cast()) };
        }
    }

    // Construct only in-memory events. No NSApplication, window, event post,
    // or query of the current desktop/pointer participates in this witness.
    objc2::rc::autoreleasepool(|_| {
        let source = OwnedCf(NonNull::new(unsafe { CGEventSourceCreate(CGEventSourceStateID::Private) }).expect("private source"));
        let location = CGPoint::new(123.25, 456.5);
        let cg_event = OwnedCf(
            NonNull::new(unsafe { CGEventCreateMouseEvent(source.0.as_ptr(), CGEventType::LeftMouseDown, location, CGMouseButton::Left) })
                .expect("owned CGEvent"),
        );
        let ns_event: Option<Retained<NSEvent>> = unsafe { msg_send_id![NSEvent::class(), eventWithCGEvent: cg_event.0.as_ptr()] };
        let ns_event = ns_event.expect("owned NSEvent for the CGEvent");
        let original = unsafe { CGEventGetLocation(cg_event.0.as_ptr()) };
        let observed = original_event_location(&ns_event).expect("original CGEvent location");
        assert_eq!([original.x, original.y], [location.x, location.y]);
        assert_eq!([observed.x, observed.y], [original.x, original.y]);
        println!("Original CGEvent location: [{}, {}]; NSEvent accessor: [{}, {}]", original.x, original.y, observed.x, observed.y);
    });
}
