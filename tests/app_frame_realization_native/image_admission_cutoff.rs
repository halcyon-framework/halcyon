//! Ordinary App/Screen proof. The worker observes receipts and sends only UI wakes.
use super::*;
use halcyon::{
    core::{
        composition::{flex, widget},
        layout::{Alignment, EdgeInsets, FlexParams},
        widget_tree::{WidgetHandle, WidgetTree},
    },
    renderer::{
        image_binding::{ImageBinding, ImageBindingFailure, ImageBindingRequest},
        wgpu_renderer::PendingImageUnregistration,
    },
    widgets::{
        flex::Flex,
        image_view::{ImageContent, ImageView},
        label::Label,
    },
};
use objc2::{class, msg_send, msg_send_id, rc::Retained, runtime::AnyObject};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

const IMAGE: u64 = 263_709;

#[derive(Clone, Copy, Debug)]
enum Stage {
    InitialAdmission,
    InitialOutput(u64),
    ReplacementAdmission,
    ReplacementOutput(u64),
    WithdrawalOutput(u64),
    Done,
}

struct ImageScreen {
    title:             String,
    evidence:          PathBuf,
    observer:          AppFrameObserver,
    done:              Arc<AtomicBool>,
    worker:            Option<std::thread::JoinHandle<()>>,
    stage:             Stage,
    request:           Option<ImageBindingRequest>,
    old:               Option<ImageBinding>,
    new:               Option<ImageBinding>,
    content:           Option<ImageContent>,
    project:           bool,
    notice:            &'static str,
    image:             Option<WidgetHandle<ImageView>>,
    label:             Option<WidgetHandle<Label>>,
    identity:          Option<WidgetInternalId>,
    mounts:            u8,
    original_pixel:    Option<[u8; 3]>,
    replacement_pixel: Option<[u8; 3]>,
    started:           Instant,
}

impl Drop for ImageScreen {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.join().expect("bounded receipt observer finished");
        }
        if !std::thread::panicking() {
            assert!(matches!(self.stage, Stage::Done), "Screen retired before the image workflow completed");
        }
    }
}

impl ImageScreen {
    fn sequence(&self) -> u64 {
        self.observer.latest().map_or(0, |receipt| receipt.attempt_id().sequence())
    }

    fn output_after(&self, after: u64) -> Option<Arc<AppFrameRealization>> {
        let receipt = self.observer.latest()?;
        if receipt.attempt_id().sequence() <= after || receipt.compile_outcome() != &AppFrameCompileOutcome::Compiled {
            return None;
        }
        assert_eq!(receipt.surfaces().len(), 1);
        let output = &receipt.surfaces()[0];
        if !(output.output_produced() && output.submitted() && output.presented_called()) {
            return None;
        }
        assert!(output.text_realization().unwrap().outcome().is_complete());
        Some(receipt)
    }

    fn capture(&self, tree: &WidgetTree, stage: &str, expected_channel: Option<usize>, receipt: &AppFrameRealization) -> [u8; 3] {
        let image = self.image.as_ref().unwrap();
        assert_eq!(tree.read_widget(image, Widget::id).unwrap(), self.identity.unwrap());
        assert_eq!(self.mounts, 1);
        let rect = tree.get_absolute_paint_rect(tree.resolve_widget(image).unwrap()).unwrap();
        let text = tree.read_widget(self.label.as_ref().unwrap(), |label| label.text.clone()).unwrap();
        assert_eq!(text, self.notice);
        let window = owned_native_window(&self.title);
        assert!(window.isVisible());
        let number = unsafe { window.windowNumber() };
        assert!(number > 0);
        let file = self.evidence.join(format!("{stage}.png"));
        assert!(!file.exists(), "native original must not be overwritten");
        assert!(
            std::process::Command::new("/usr/sbin/screencapture")
                .args(["-x", "-o", "-t", "png", "-l", &number.to_string()])
                .arg(&file)
                .status()
                .expect("capture this App's own window")
                .success()
        );
        let path = objc2_foundation::NSString::from_str(file.to_str().unwrap());
        let bitmap: Retained<AnyObject> = unsafe { msg_send_id![class!(NSBitmapImageRep), imageRepWithContentsOfFile: &*path] };
        let width: isize = unsafe { msg_send![&*bitmap, pixelsWide] };
        let height: isize = unsafe { msg_send![&*bitmap, pixelsHigh] };
        let view = window.contentView().unwrap();
        let bounds = view.bounds();
        let backing = unsafe { view.convertSizeToBacking(bounds.size) };
        // The whole-window original includes native decoration outside content.
        // Sample well inside the flat image using the actual content backing scale.
        assert!(width >= backing.width.round() as isize);
        let scale = backing.width / bounds.size.width;
        let header = height - backing.height.round() as isize;
        assert!(header >= 0);
        let sample = |x: f64, y: f64| -> [u8; 3] {
            let x = (x * scale).round() as isize;
            let y = header + (y * scale).round() as isize;
            assert!(x >= 0 && x < width && y >= 0 && y < height);
            unsafe {
                let color: Retained<AnyObject> = msg_send_id![&*bitmap, colorAtX: x y: y];
                let space: Retained<AnyObject> = msg_send_id![class!(NSColorSpace), sRGBColorSpace];
                let color: Retained<AnyObject> = msg_send_id![&*color, colorUsingColorSpace: &*space];
                let r: f64 = msg_send![&*color, redComponent];
                let g: f64 = msg_send![&*color, greenComponent];
                let b: f64 = msg_send![&*color, blueComponent];
                [r, g, b].map(|v| (v * 255.0).round() as u8)
            }
        };
        let center = sample(f64::from(rect.x + rect.width * 0.5), f64::from(rect.y + rect.height * 0.5));
        let background = sample(5.0, f64::from(rect.y + rect.height * 0.5));
        let has_color_class = |pixel: [u8; 3], channel: usize| (0..3).filter(|&i| i != channel).all(|i| pixel[channel].saturating_sub(pixel[i]) >= 64);
        match expected_channel {
            // Native captures carry the monitor profile. Observe distinct source
            // colors and measured components, not unconverted upload bytes.
            Some(channel) => assert!(
                has_color_class(center, channel),
                "{stage}: actual pixel {center:?} lacks 64-level dominance of channel {channel} over both other channels"
            ),
            None => {
                assert!(center.into_iter().zip(background).all(|(a, b)| a.abs_diff(b) <= 2), "withdrawn image must show the ordinary background");
                assert!(!has_color_class(center, 0) && !has_color_class(center, 1), "withdrawn center must reject both image color classes");
                assert_ne!(Some(center), self.original_pixel);
                assert_ne!(Some(center), self.replacement_pixel);
            }
        }
        println!(
            "HAL263B_NATIVE stage={stage} pid={} window={number} attempt={} output=true submitted=true present_called=true rect={rect:?} pixel={center:?} background={background:?} label={text:?} mount={:?} capture={}",
            std::process::id(),
            receipt.attempt_id().sequence(),
            self.identity.unwrap(),
            file.display()
        );
        center
    }
}

impl Screen for ImageScreen {
    fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
        self.request = Some(
            cx.app
                .gpu_resources()
                .unwrap()
                .queue_image_rgba8_srgb(IMAGE, 2, 2, [255, 0, 0, 255].repeat(4))
                .unwrap(),
        );
        let observer = self.observer.clone();
        let wake = cx.app.ui_waker().unwrap();
        let done = self.done.clone();
        self.worker = Some(std::thread::spawn(move || {
            let started = Instant::now();
            let mut last = None;
            while !done.load(Ordering::Acquire) {
                assert!(started.elapsed() < Duration::from_secs(30), "bounded native receipt observation timed out");
                if let Some(receipt) = observer.latest() {
                    if last != Some(receipt.attempt_id()) && receipt.surfaces().iter().any(|s| s.output_produced() && s.submitted() && s.presented_called()) {
                        last = Some(receipt.attempt_id());
                        wake.wake().expect("fixture has a newly presented receipt to observe");
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }));
    }

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let (label, image) = cx
            .mount(flex(
                Flex::column()
                    .with_padding(EdgeInsets::all(20.0))
                    .with_spacing(12.0)
                    .with_align_items(Alignment::Stretch),
                (widget(Label::new(self.notice)).capture(), widget(ImageView::new()).with_flex(FlexParams::fixed(120.0)).capture()),
            ))
            .unwrap();
        self.identity = Some(cx.tree.read_widget(&image, Widget::id).unwrap());
        self.image = Some(image);
        self.label = Some(label);
        self.mounts += 1;
    }

    fn startup_ready(&self) -> Result<bool, String> {
        Ok(self.old.is_some())
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        let image = self.image.as_ref().unwrap();
        assert_eq!(tree.read_widget(image, Widget::id).unwrap(), self.identity.unwrap());
        if std::mem::take(&mut self.project) {
            tree.set_image_view_content(image, self.content.clone()).unwrap();
        }
        tree.set_label_text(self.label.as_ref().unwrap(), self.notice).unwrap();
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        assert!(self.started.elapsed() < Duration::from_secs(30), "native image workflow timed out");
        match self.stage {
            Stage::InitialAdmission | Stage::ReplacementAdmission => {
                let Some(binding) = self.request.as_ref().unwrap().try_resolve().unwrap() else {
                    return;
                };
                assert_eq!(binding.identity().texture_id(), IMAGE);
                assert_eq!(binding.availability(), Ok(()));
                let content = ImageContent::new(binding.clone(), Size::new(120.0, 120.0)).unwrap();
                let after = self.sequence();
                if matches!(self.stage, Stage::InitialAdmission) {
                    self.old = Some(binding);
                    self.notice = "Original red image";
                    self.stage = Stage::InitialOutput(after);
                } else {
                    let old = self.old.as_ref().unwrap();
                    assert_eq!(old.availability(), Err(ImageBindingFailure::Replaced));
                    assert_ne!(old.identity().generation(), binding.identity().generation());
                    assert_ne!(self.content.as_ref().unwrap(), &content, "old ImageContent must not become its replacement");
                    println!("HAL263B_NATIVE replaced old={:?} new={:?} old_failure=Replaced", old.identity(), binding.identity());
                    self.new = Some(binding);
                    self.notice = "New green generation";
                    self.stage = Stage::ReplacementOutput(after);
                }
                self.request = None;
                self.content = Some(content);
                self.project = true;
            }
            Stage::InitialOutput(after) => {
                let Some(receipt) = self.output_after(after) else { return };
                self.original_pixel = Some(self.capture(cx.tree.as_deref().unwrap(), "01-original", Some(0), &receipt));
                assert_eq!(self.old.as_ref().unwrap().availability(), Ok(()));
                self.request = Some(
                    cx.app
                        .gpu_resources()
                        .unwrap()
                        .queue_image_rgba8_srgb(IMAGE, 2, 2, [0, 255, 0, 255].repeat(4))
                        .unwrap(),
                );
                self.notice = "Replacement queued";
                self.stage = Stage::ReplacementAdmission;
                println!("HAL263B_NATIVE queue_same_number={IMAGE} old_still_selected=true after_attempt={}", receipt.attempt_id().sequence());
            }
            Stage::ReplacementOutput(after) => {
                let Some(receipt) = self.output_after(after) else { return };
                self.replacement_pixel = Some(self.capture(cx.tree.as_deref().unwrap(), "02-replacement", Some(1), &receipt));
                assert_ne!(self.original_pixel, self.replacement_pixel);
                assert_eq!(self.new.as_ref().unwrap().availability(), Ok(()));
                assert_eq!(self.content, Some(ImageContent::new(self.new.as_ref().unwrap().clone(), Size::new(120.0, 120.0)).unwrap()));
                cx.app
                    .gpu_resources()
                    .unwrap()
                    .pending_unregistrations
                    .lock()
                    .unwrap()
                    .push(PendingImageUnregistration {
                        texture_id:        IMAGE,
                        retained_textures: Vec::new(),
                    });
                self.notice = "Withdrawal queued";
                self.stage = Stage::WithdrawalOutput(receipt.attempt_id().sequence());
            }
            Stage::WithdrawalOutput(after) => {
                let Some(receipt) = self.output_after(after) else { return };
                assert_eq!(self.new.as_ref().unwrap().availability(), Err(ImageBindingFailure::Unregistered));
                assert_eq!(self.old.as_ref().unwrap().availability(), Err(ImageBindingFailure::Replaced));
                self.capture(cx.tree.as_deref().unwrap(), "03-withdrawn", None, &receipt);
                println!("HAL263B_NATIVE withdrawal_failure=Unregistered exact_new={:?} selected_content_retained=true", self.new.as_ref().unwrap().identity());
                self.stage = Stage::Done;
                self.done.store(true, Ordering::Release);
                cx.request_exit();
            }
            Stage::Done => {}
        }
    }
}

pub(super) fn run() {
    let title = format!("Halcyon same-ID Image proof {}", std::process::id());
    let evidence = std::env::var_os("HAL263B_NATIVE_EVIDENCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("target/app-frame-image-cutoff/{}", std::process::id())));
    std::fs::create_dir_all(&evidence).unwrap();
    let (config, observer) = AppConfig::new(&title).with_size(320.0, 220.0).with_frame_realization_observer();
    let done = Arc::new(AtomicBool::new(false));
    App::new(config).run(ImageScreen {
        title,
        evidence,
        observer,
        done: done.clone(),
        worker: None,
        stage: Stage::InitialAdmission,
        request: None,
        old: None,
        new: None,
        content: None,
        project: false,
        notice: "Waiting for image",
        image: None,
        label: None,
        identity: None,
        mounts: 0,
        original_pixel: None,
        replacement_pixel: None,
        started: Instant::now(),
    });
    assert!(done.load(Ordering::Acquire), "App returned before the actual image workflow completed");
    println!("HAL263B_NATIVE PASS regular_app_return=true same_mount=true initial/replacement/withdrawal=observed");
}
