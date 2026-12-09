//! Ordinary App-owned still-image admission, detail and thumbnails.
//! Run: cargo run --locked --offline --example image_view
use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{build, flex, scroll_area, widget},
        layout::{Alignment, EdgeInsets, FlexParams},
        math::Size,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    renderer::image_binding::{ImageBinding, ImageBindingRequest},
    widgets::{
        button::Button,
        flex::Flex,
        image_view::{ImageAlign, ImageContent, ImageFit, ImageView},
        label::Label,
    },
};
use std::{cell::Cell, rc::Rc};

const ASSETS: [u64; 2] = [416_100, 416_101];
const WIDTH: u32 = 120;
const HEIGHT: u32 = 50;

// Application-owned decoded straight-sRGB RGBA8. No widget decodes or uploads.
fn decoded_pixels(alternate: bool) -> Vec<u8> {
    let colors = if alternate {
        [[0, 255, 255, 255], [255, 0, 255, 255], [255, 128, 0, 255], [128, 0, 255, 255]]
    } else {
        [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [255, 255, 0, 255]]
    };
    let mut pixels = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let region = if y >= HEIGHT * 3 / 4 {
                3
            } else if x < WIDTH / 4 {
                0
            } else if x >= WIDTH * 3 / 4 {
                2
            } else {
                1
            };
            pixels.extend_from_slice(&colors[region]);
        }
    }
    pixels
}
#[derive(Clone, Copy)]
enum Command {
    Load,
    Replace,
    Clear,
}
struct StillImages {
    command:         Rc<Cell<Option<Command>>>,
    views:           Option<[WidgetHandle<ImageView>; 3]>,
    status:          Option<WidgetHandle<Label>>,
    requests:        [Option<ImageBindingRequest>; 2],
    admitted:        [Option<ImageBinding>; 2],
    selected:        Option<usize>,
    content:         Option<ImageContent>,
    project_content: bool,
    notice:          String,
}
impl StillImages {
    fn select(&mut self, cx: &mut ScreenContext<'_>, palette: usize) {
        self.selected = Some(palette);
        if self.admitted[palette].is_some() {
            self.present(palette);
        } else {
            if self.requests[palette].is_none() {
                self.requests[palette] = Some(
                    cx.app
                        .gpu_resources()
                        .expect("ordinary App renderer")
                        .queue_image_rgba8_srgb(ASSETS[palette], WIDTH, HEIGHT, decoded_pixels(palette == 1))
                        .expect("valid decoded still pixels"),
                );
            }
            self.notice = "Pending: waiting for the renderer's image admission.".into();
        }
    }
    fn present(&mut self, palette: usize) {
        let binding = self.admitted[palette].as_ref().expect("resolved palette admission");
        self.content = match binding.availability() {
            Ok(()) => {
                self.notice = if palette == 1 {
                    "Ready: alternate colors in the same three mounted views."
                } else {
                    "Ready: red / green / blue with a yellow lower stripe."
                }
                .into();
                Some(ImageContent::new(binding.clone(), Size::new(240.0, 100.0)).expect("positive logical asset dimensions"))
            }
            Err(error) => {
                self.notice = format!("Image unavailable: {error:?}");
                None
            }
        };
        self.project_content = true;
    }
}
impl Screen for StillImages {
    fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
        self.select(cx, 0);
    }
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let (status, views) = cx
            .mount(scroll_area(flex(
                Flex::column()
                    .with_padding(EdgeInsets::all(18.0))
                    .with_spacing(12.0)
                    .with_align_items(Alignment::Stretch),
                build(|scope| {
                    scope.mount(widget(Label::new("One admitted still · contained detail and cropped thumbnails")))?;
                    scope.mount(flex(
                        Flex::row().with_spacing(8.0).with_wrap(),
                        (
                            widget(Button::with_text("Load image").on_click({
                                let c = self.command.clone();
                                move || c.set(Some(Command::Load))
                            })),
                            widget(Button::with_text("Replace colors").on_click({
                                let c = self.command.clone();
                                move || c.set(Some(Command::Replace))
                            })),
                            widget(Button::with_text("Clear views").on_click({
                                let c = self.command.clone();
                                move || c.set(Some(Command::Clear))
                            })),
                        ),
                    ))?;
                    let status = scope.mount(widget(Label::new("No image selected")).capture())?;
                    scope.mount(widget(Label::new("Contained detail: the complete asymmetric image, centered in a reserved slot.")))?;
                    let detail = scope.mount(widget(ImageView::new()).with_flex(FlexParams::fixed(200.0)).capture())?;
                    let (((), start), ((), end)) = scope.mount(flex(
                        Flex::row().with_spacing(18.0),
                        (
                            flex(
                                Flex::column().with_spacing(6.0).with_align_items(Alignment::Stretch),
                                (
                                    widget(Label::new("Cover · start crop")),
                                    widget(ImageView::new().with_fit(ImageFit::Cover).with_alignment(ImageAlign::Start, ImageAlign::Center))
                                        .with_flex(FlexParams::fixed(100.0))
                                        .capture(),
                                ),
                            )
                            .with_flex(FlexParams::fixed(160.0)),
                            flex(
                                Flex::column().with_spacing(6.0).with_align_items(Alignment::Stretch),
                                (
                                    widget(Label::new("Cover · end crop")),
                                    widget(ImageView::new().with_fit(ImageFit::Cover).with_alignment(ImageAlign::End, ImageAlign::Center))
                                        .with_flex(FlexParams::fixed(100.0))
                                        .capture(),
                                ),
                            )
                            .with_flex(FlexParams::fixed(160.0)),
                        ),
                    ))?;
                    Ok((status, [detail, start, end]))
                }),
            )))
            .expect("ordinary still-image composition");
        self.status = Some(status);
        self.views = Some(views);
    }
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        match self.command.take() {
            Some(Command::Load) => self.select(cx, 0),
            Some(Command::Replace) => {
                self.select(cx, if self.selected == Some(1) { 0 } else { 1 });
            }
            Some(Command::Clear) => {
                self.selected = None;
                self.content = None;
                self.project_content = true;
                self.notice = "Empty: views cleared; Load image selects the still again.".into();
            }
            None => {}
        }
        // Both fixed registrations live until renderer teardown. Completion
        // caches an admission but only the latest selection may publish it.
        for palette in 0..ASSETS.len() {
            match self.requests[palette].as_ref().map(ImageBindingRequest::try_resolve) {
                Some(Ok(Some(binding))) => {
                    self.requests[palette] = None;
                    self.admitted[palette] = Some(binding);
                    if self.selected == Some(palette) {
                        self.present(palette);
                    }
                }
                Some(Err(error)) => {
                    self.requests[palette] = None;
                    if self.selected == Some(palette) {
                        self.content = None;
                        self.project_content = true;
                        self.notice = format!("Image unavailable: {error}");
                    }
                }
                _ => {}
            }
        }
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        if std::mem::take(&mut self.project_content) {
            for view in self.views.as_ref().expect("mounted image views") {
                tree.set_image_view_content(view, self.content.clone()).expect("current image mount");
            }
        }
        tree.set_label_text(self.status.as_ref().expect("mounted status"), self.notice.as_str())
            .expect("current status");
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
fn main() {
    App::new(AppConfig::new("Halcyon - Still Image View").with_size(760.0, 640.0)).run(StillImages {
        command:         Rc::new(Cell::new(None)),
        views:           None,
        status:          None,
        requests:        [None, None],
        admitted:        [None, None],
        selected:        None,
        content:         None,
        project_content: false,
        notice:          "Pending image admission".into(),
    });
}
