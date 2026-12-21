//! HAL-424 ordinary-owner investigation. Arguments: A, B or C, optionally
//! --dark and --scale=1.25. --observe is a compatibility no-op: observations are
//! always installed. All configurations use the same mounted Screen.
use halcyon::{
    core::{
        app::{
            App, AppConfig, Screen, ScreenContext, ScreenFrameContext, UiScale, WindowChrome, WindowChromeContext, WindowChromeError, WindowChromeSlot,
            WindowCommand, WindowGeometry, WindowOptions, WindowResizeDirection,
        },
        appearance::ButtonMaterialPolicy,
        composition::{PopoverHandle, PopoverStatus, flex, modal_frame, open_popover, panel, scroll_area, widget, window_move_region, window_resize_region},
        frame_realization::AppFrameObserver,
        layout::{Alignment, EdgeInsets, FlexParams},
        paint::Color,
        theme::Theme,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    model::local_commands::{
        LocalCommandEmitter, LocalCommandProjection, LocalCommandSettleError, LocalCommandSettlementState, LocalCommandWork, LocalCommands,
    },
    widgets::{button::Button, fixed_spacer::FixedSpacer, flex::Flex, label::Label},
};
use std::{cell::Cell, rc::Rc};

const CONTENT_WIDTH: u32 = 620;
const CONTENT_HEIGHT: u32 = 420;
const TOP: u32 = 50;
const SIDE: u32 = 18;
const BOTTOM: u32 = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Configuration {
    A,
    B,
    C,
}

impl Configuration {
    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::A => "A — Native frame / OS move & resize",
            Self::B => "B — Halcyon frame / OS move & resize",
            Self::C => "C — Halcyon frame / Halcyon move & resize",
        }
    }

    pub(crate) fn extent(self) -> (u32, u32) {
        if self == Self::A {
            (CONTENT_WIDTH, CONTENT_HEIGHT)
        } else {
            (CONTENT_WIDTH + 2 * SIDE, CONTENT_HEIGHT + TOP + BOTTOM)
        }
    }

    pub(crate) fn geometry(self) -> WindowGeometry {
        if self == Self::C { WindowGeometry::Managed } else { WindowGeometry::Native }
    }

    fn native_extent(self, scale: UiScale) -> (u32, u32) {
        let (w, h) = self.extent();
        ((w as f32 * scale.get()).round() as u32, (h as f32 * scale.get()).round() as u32)
    }
}

pub(crate) fn chrome(configuration: Configuration, dark: bool) -> WindowChrome {
    let active = Color::from_hex(if dark { 0x38485a } else { 0xd8e5f1 });
    let inactive = Color::from_hex(if dark { 0x404247 } else { 0xe7e8eb });

    WindowChrome::custom(move |cx| mount_chrome(cx, configuration, active, inactive))
}

fn mount_chrome(cx: &mut WindowChromeContext<'_>, configuration: Configuration, active: Color, inactive: Color) -> Result<(), WindowChromeError> {
    use WindowResizeDirection::*;

    // Both custom configurations have the same measured chrome. The
    // framework resize regions are inset from the native outer edges.
    let edge = |direction, width, height| window_resize_region(direction, widget(FixedSpacer::new(width, height))).with_background(active, inactive);
    let (_, (_, minimize, maximize, restore, fullscreen, exit_fullscreen, close)) = cx.mount(
        WindowChromeSlot::Top,
        flex(
            Flex::column().with_padding(EdgeInsets::all(4.0)).with_align_items(Alignment::Stretch),
            (
                flex(
                    Flex::row().with_align_items(Alignment::Stretch),
                    (
                        edge(TopLeft, 14.0, 10.0).with_flex(FlexParams::fixed(14.0)),
                        edge(Top, 0.0, 10.0).with_flex(FlexParams::flexible(1.0)),
                        edge(TopRight, 14.0, 10.0).with_flex(FlexParams::fixed(14.0)),
                    ),
                )
                .with_flex(FlexParams::fixed(10.0)),
                flex(
                    Flex::row().with_align_items(Alignment::Stretch).with_spacing(4.0),
                    (
                        window_move_region(widget(Label::new(format!("Window geometry / {configuration:?}"))))
                            .with_background(active, inactive)
                            .with_flex(FlexParams::flexible(1.0)),
                        widget(Button::with_text("Min")).with_flex(FlexParams::fixed(46.0)).capture(),
                        widget(Button::with_text("Max")).with_flex(FlexParams::fixed(46.0)).capture(),
                        widget(Button::with_text("Restore")).with_flex(FlexParams::fixed(64.0)).capture(),
                        widget(Button::with_text("Full")).with_flex(FlexParams::fixed(48.0)).capture(),
                        widget(Button::with_text("Exit full")).with_flex(FlexParams::fixed(64.0)).capture(),
                        widget(Button::with_text("Close")).with_flex(FlexParams::fixed(54.0)).capture(),
                    ),
                )
                .with_flex(FlexParams::fixed(32.0)),
            ),
        ),
    )?;

    cx.bind_command(&minimize, WindowCommand::Minimize)?;
    cx.bind_command(&maximize, WindowCommand::Maximize)?;
    cx.bind_command(&restore, WindowCommand::Restore)?;
    cx.bind_command(&fullscreen, WindowCommand::SetFullscreen(true))?;
    cx.bind_command(&exit_fullscreen, WindowCommand::SetFullscreen(false))?;
    cx.bind_command(&close, WindowCommand::Close)?;

    cx.mount(
        WindowChromeSlot::Bottom,
        flex(
            Flex::row().with_padding(EdgeInsets::all(4.0)).with_align_items(Alignment::Start),
            (
                edge(BottomLeft, 14.0, 10.0).with_flex(FlexParams::fixed(14.0)),
                edge(Bottom, 0.0, 10.0).with_flex(FlexParams::flexible(1.0)),
                edge(BottomRight, 14.0, 10.0).with_flex(FlexParams::fixed(14.0)),
            ),
        ),
    )?;

    cx.mount(
        WindowChromeSlot::Left,
        flex(
            Flex::column().with_padding(EdgeInsets::all(4.0)).with_align_items(Alignment::Start),
            (edge(Left, 10.0, 0.0).with_flex(FlexParams::flexible(1.0)),),
        ),
    )?;

    cx.mount(
        WindowChromeSlot::Right,
        flex(
            Flex::column().with_padding(EdgeInsets::all(4.0)).with_align_items(Alignment::Start),
            (edge(Right, 10.0, 0.0).with_flex(FlexParams::flexible(1.0)),),
        ),
    )?;

    Ok(())
}

#[derive(Clone, Copy, Debug)]
enum Intent {
    Count,
    Secondary,
    Navigate,
    Back,
    Rebuild,
    Modal,
    Popover,
}

pub(crate) struct Workspace {
    configuration:     Configuration,
    chrome:            WindowChrome,
    alternate:         bool,
    commands:          LocalCommands<Intent>,
    clicks:            u32,
    failure:           Option<&'static str>,
    rebuild:           bool,
    status:            Option<WidgetHandle<Label>>,
    references:        Option<(WidgetHandle<Button>, WidgetHandle<Button>, WidgetHandle<Label>)>,
    popover_anchor:    Option<WidgetHandle<Button>>,
    popover_requested: bool,
    popover:           Option<PopoverHandle>,
    popover_dismiss:   Option<WidgetHandle<Button>>,
    popover_close:     Rc<Cell<bool>>,
    observer:          AppFrameObserver,
    last_observed:     u64,
    initial_scale:     UiScale,
}

impl Workspace {
    pub(crate) fn new(configuration: Configuration, chrome: WindowChrome, observer: AppFrameObserver) -> Self {
        Self {
            configuration,
            chrome,
            alternate: false,
            commands: LocalCommands::new(),
            clicks: 0,
            failure: None,
            rebuild: true,
            status: None,
            references: None,
            popover_anchor: None,
            popover_requested: false,
            popover: None,
            popover_dismiss: None,
            popover_close: Rc::new(Cell::new(false)),
            observer,
            last_observed: 0,
            initial_scale: UiScale::ONE,
        }
    }

    fn button(emitter: &LocalCommandEmitter<Intent>, name: &str, intent: Intent) -> Button {
        Button::with_text(name).on_click(emitter.callback(intent))
    }
}

impl Screen for Workspace {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let emitter = cx.bind_local_commands(&mut self.commands).expect("workspace construction owner");

        let (heading, (_, leading, _, trailing), (_, _, _, _, anchor), (_, _, _, _, _, _, _, status), _) = cx
            .mount(flex(
                Flex::column()
                    .with_padding(EdgeInsets::all(16.0))
                    .with_spacing(10.0)
                    .with_align_items(Alignment::Stretch),
                (
                    widget(Label::new(format!(
                        "Retained workspace / {} — {}",
                        if self.alternate { "Details" } else { "Overview" },
                        self.configuration.description()
                    )))
                    .with_flex(FlexParams::fixed(24.0))
                    .capture(),
                    flex(
                        Flex::row().with_align_items(Alignment::Stretch).with_spacing(8.0),
                        (
                            widget(Label::new("Left")).with_flex(FlexParams::fixed(40.0)),
                            widget(Self::button(&emitter, "Reference 144 × 42", Intent::Count))
                                .with_flex(FlexParams::fixed(144.0))
                                .capture(),
                            panel(widget(Label::new("Expanding content")))
                                .with_theme_border()
                                .with_flex(FlexParams::flexible(1.0)),
                            widget(Self::button(&emitter, "Right reference", Intent::Count))
                                .with_flex(FlexParams::fixed(144.0))
                                .capture(),
                        ),
                    )
                    .with_flex(FlexParams::fixed(42.0)),
                    flex(
                        Flex::row().with_align_items(Alignment::Stretch).with_spacing(6.0),
                        (
                            widget(Self::button(&emitter, "New window", Intent::Secondary)).with_flex(FlexParams::fixed(102.0)),
                            widget(Self::button(
                                &emitter,
                                if self.alternate { "Back" } else { "Details" },
                                if self.alternate { Intent::Back } else { Intent::Navigate },
                            ))
                            .with_flex(FlexParams::fixed(78.0)),
                            widget(Self::button(&emitter, "Rebuild", Intent::Rebuild)).with_flex(FlexParams::fixed(76.0)),
                            widget(Self::button(&emitter, "Modal", Intent::Modal)).with_flex(FlexParams::fixed(70.0)),
                            widget(Self::button(&emitter, "Popover", Intent::Popover))
                                .with_flex(FlexParams::fixed(82.0))
                                .capture(),
                        ),
                    )
                    .with_flex(FlexParams::fixed(32.0)),
                    scroll_area(flex(
                        Flex::column()
                            .with_padding(EdgeInsets::all(8.0))
                            .with_spacing(8.0)
                            .with_align_items(Alignment::Stretch),
                        (
                            panel(widget(Label::new("01   Fixed row • 38 points")))
                                .with_theme_border()
                                .with_flex(FlexParams::fixed(38.0)),
                            panel(widget(Label::new("02   Fixed row • 38 points")))
                                .with_theme_border()
                                .with_flex(FlexParams::fixed(38.0)),
                            panel(widget(Label::new("03   Fixed row • 38 points")))
                                .with_theme_border()
                                .with_flex(FlexParams::fixed(38.0)),
                            panel(widget(Label::new("04   Fixed row • 38 points")))
                                .with_theme_border()
                                .with_flex(FlexParams::fixed(38.0)),
                            panel(widget(Label::new("05   Fixed row • 38 points")))
                                .with_theme_border()
                                .with_flex(FlexParams::fixed(38.0)),
                            panel(widget(Label::new("06   Fixed row • 38 points")))
                                .with_theme_border()
                                .with_flex(FlexParams::fixed(38.0)),
                            panel(widget(Label::new("07   Fixed row • 38 points")))
                                .with_theme_border()
                                .with_flex(FlexParams::fixed(38.0)),
                            widget(Label::new(format!("References activated: {}", self.clicks)))
                                .with_flex(FlexParams::fixed(24.0))
                                .capture(),
                        ),
                    ))
                    .with_flex(FlexParams::flexible(1.0)),
                    panel(widget(Label::new("Bottom reference • fixed 28 points")))
                        .with_theme_border()
                        .with_flex(FlexParams::fixed(28.0)),
                ),
            ))
            .expect("ordinary shared workspace");

        self.references = Some((leading, trailing, heading));
        self.status = Some(status);
        self.popover_anchor = Some(anchor);
        self.popover = None;
        self.popover_dismiss = None;

        tracing::debug!(target: "halcyon::native_geometry", configuration = ?self.configuration, details = self.alternate, "ordinary workspace mounted");
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Self {
            commands,
            configuration,
            chrome,
            clicks,
            failure,
            initial_scale,
            observer,
            popover_requested,
            status,
            ..
        } = self;

        let result = commands.settle(cx, |work, cx| {
            if let LocalCommandWork::Command(intent) = work {
                match intent {
                    Intent::Count => match clicks.checked_add(1) {
                        Some(next) => *clicks = next,
                        None => *failure = Some("Count limit reached"),
                    },
                    Intent::Secondary => {
                        let (width, height) = configuration.native_extent(*initial_scale);
                        let options = WindowOptions::new(format!("Geometry comparison / Secondary — {}", configuration.description()), width, height)
                            .with_window_chrome(chrome.clone())
                            .with_window_geometry(configuration.geometry());
                        let mut secondary = Self::new(*configuration, chrome.clone(), observer.clone());
                        secondary.initial_scale = *initial_scale;

                        if let Err(error) = cx.open_window(options, secondary) {
                            *failure = Some("Secondary window unavailable");
                            tracing::warn!(kind = ?error.kind(), "secondary window refused");
                        }
                    }
                    Intent::Navigate => {
                        let mut next = Self::new(*configuration, chrome.clone(), observer.clone());
                        next.alternate = true;
                        next.initial_scale = *initial_scale;

                        cx.nav_push_screen(Box::new(next));
                    }
                    Intent::Back => cx.nav_pop_screen(),
                    Intent::Rebuild => cx.invalidate(),
                    Intent::Modal => cx.nav_open_modal(Box::new(Shield {
                        close:   Rc::new(Cell::new(false)),
                        dismiss: None,
                    })),
                    Intent::Popover => *popover_requested = true,
                }

                tracing::debug!(target: "halcyon::native_geometry", operation = ?intent, count = *clicks, "ordinary workspace intent reduced");
            }

            let text = failure.map_or_else(|| format!("References activated: {clicks}"), |message| format!("References activated: {clicks} — {message}"));

            let Some((tree, status)) = cx.tree.as_deref_mut().zip(status.as_ref()) else {
                return LocalCommandProjection::Refused;
            };

            match tree.set_label_text(status, text) {
                Ok(_) => LocalCommandProjection::Complete,
                Err(error) => {
                    tracing::warn!(?error, "workspace projection refused");

                    LocalCommandProjection::Refused
                }
            }
        });

        match result {
            Err(LocalCommandSettleError::Suspended) => return,
            Ok(settlement) => {
                if settlement.report.has_failures() {
                    *failure = Some("Workspace reported an error");
                }

                if settlement.state == LocalCommandSettlementState::ProjectionRefused {
                    failure.get_or_insert("Workspace view unavailable");

                    return;
                }
            }
            Err(error) => {
                *failure = Some("Workspace commands unavailable");
                tracing::warn!(?error, "workspace settlement refused");
            }
        }

        if let Some(message) = *failure {
            let Some((tree, status)) = cx.tree.as_deref_mut().zip(status.as_ref()) else {
                return;
            };

            if let Err(error) = tree.set_label_text(status, format!("References activated: {clicks} — {message}")) {
                tracing::warn!(?error, "workspace failure presentation refused");
            }
        }
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        if self.popover_close.replace(false)
            && let Some(handle) = &self.popover
        {
            handle.close(tree);
        }

        if self.popover.as_ref().is_some_and(|handle| matches!(handle.status(), PopoverStatus::Closed(_))) {
            self.popover = None;
            self.popover_dismiss = None;
            tracing::debug!(target: "halcyon::native_geometry", "ordinary popover closed");
        }

        if std::mem::take(&mut self.popover_requested)
            && self.popover.is_none()
            && let Some(anchor) = &self.popover_anchor
        {
            let close = self.popover_close.clone();

            match open_popover(
                tree,
                anchor,
                flex(
                    Flex::column().with_padding(EdgeInsets::all(8.0)).with_spacing(6.0),
                    (
                        widget(Label::new("Ordinary anchored content")),
                        widget(Button::with_text("Dismiss").on_click(move || close.set(true)))
                            .with_flex(FlexParams::fixed(32.0))
                            .capture(),
                    ),
                ),
            ) {
                Ok((handle, (_, dismiss))) => {
                    self.popover = Some(handle);
                    self.popover_dismiss = Some(dismiss);
                }
                Err(error) => tracing::warn!(?error, "existing Popover profile refused"),
            }
        }

        // Consume this diagnostic handle only after ordinary Layout produced
        // its real positive allocation. Observation never requests another frame.
        if let Some(rect) = self
            .popover_dismiss
            .as_ref()
            .and_then(|handle| tree.resolve_widget(handle).ok())
            .and_then(|node| tree.get_absolute_paint_rect(node))
            .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
        {
            tracing::debug!(target: "halcyon::native_geometry", owner = "popover", dismiss_rect = ?rect, "ordinary dismiss allocation");
            self.popover_dismiss = None;
        }

        if let Some(observation) = self.observer.latest()
            && observation.attempt_id().sequence() != self.last_observed
        {
            self.last_observed = observation.attempt_id().sequence();
            if let Some((left, right, text)) = &self.references {
                let a = tree.resolve_widget(left).ok().and_then(|node| tree.get_absolute_paint_rect(node));
                let b = tree.resolve_widget(right).ok().and_then(|node| tree.get_absolute_paint_rect(node));
                let c = tree.resolve_widget(text).ok().and_then(|node| tree.get_absolute_paint_rect(node));
                tracing::debug!(target: "halcyon::native_geometry", previous_attempt = self.last_observed,
                    left_reference = ?a, right_reference = ?b, text_reference = ?c, "retained reference allocations");
            }
        }
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}

struct Shield {
    close:   Rc<Cell<bool>>,
    dismiss: Option<WidgetHandle<Button>>,
}

impl Screen for Shield {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let close = self.close.clone();
        let (_, dismiss) = cx
            .mount(modal_frame(
                "Modal",
                flex(
                    Flex::column().with_spacing(8.0),
                    (
                        widget(Label::new("The ordinary modal owns input.")),
                        widget(Button::with_text("Dismiss").on_click(move || close.set(true)))
                            .with_flex(FlexParams::fixed(36.0))
                            .capture(),
                    ),
                ),
            ))
            .expect("ordinary modal");

        self.dismiss = Some(dismiss);
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        // The retained control keeps its real owner; only this one observation
        // handle is consumed after its first actual allocation becomes available.
        if let Some(rect) = self
            .dismiss
            .as_ref()
            .and_then(|handle| tree.resolve_widget(handle).ok())
            .and_then(|node| tree.get_absolute_paint_rect(node))
            .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
        {
            tracing::debug!(target: "halcyon::native_geometry", owner = "modal", dismiss_rect = ?rect, "ordinary dismiss allocation");
            self.dismiss = None;
        }
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if self.close.replace(false) {
            cx.nav_close_modal();
            tracing::debug!(target: "halcyon::native_geometry", "ordinary modal close queued");
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut configuration = Configuration::A;
    let mut dark = false;
    let mut ui_scale = UiScale::ONE;

    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "A" => configuration = Configuration::A,
            "B" => configuration = Configuration::B,
            "C" => configuration = Configuration::C,
            "--dark" => dark = true,
            "--observe" => {}
            _ if argument.starts_with("--scale=") => {
                ui_scale = UiScale::try_from(argument[8..].parse::<f32>()?).map_err(|error| format!("Invalid UI scale: {error:?}"))?;
            }
            _ => return Err(format!("Expected A, B, C, --dark, --observe or --scale=<number>; got {argument}").into()),
        }
    }

    let mut theme = if dark { Theme::dark() } else { Theme::light() };
    theme.button_material_policy = ButtonMaterialPolicy::SdfV3;

    let declaration = if configuration == Configuration::A { WindowChrome::Native } else { chrome(configuration, dark) };
    let (width, height) = configuration.native_extent(ui_scale);
    let config = AppConfig::new(format!("Geometry comparison — {}", configuration.description()))
        .with_size(width as f32, height as f32)
        .with_theme(theme)
        .with_ui_scale(ui_scale)
        .with_window_chrome(declaration.clone())
        .with_window_geometry(configuration.geometry());

    use tracing_subscriber::{filter::Targets, layer::SubscriberExt, util::SubscriberInitExt};

    let filter = Targets::new()
        .with_default(tracing::Level::WARN)
        .with_target("halcyon::native_geometry", tracing::Level::DEBUG);
    tracing_subscriber::registry().with(filter).with(tracing_subscriber::fmt::layer()).init();

    let (config, observer) = config.with_frame_realization_observer();
    let mut screen = Workspace::new(configuration, declaration, observer);
    screen.initial_scale = ui_scale;
    App::new(config).run(screen);

    Ok(())
}
