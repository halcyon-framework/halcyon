//! Native visual acceptance for the SPEC-HAL-012/328 Button appearance path.
//! Run from the repository root: `cargo run --example button_appearance`.

use std::sync::mpsc::{self, Receiver, Sender};

use halcyon::{
    core::{
        animation::Easing,
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        appearance::{
            AppearanceConfigurationId, AppearanceConfigurationOwner, AppearanceFallbackPolicy, AppearanceSelector, AppearanceStroke, AppearanceSurface,
            ButtonAppearanceConfiguration, ButtonAppearanceContract, ButtonAppearanceDefinition, ButtonAppearanceMetrics, ButtonPaintValues, FocusCueModality,
            PreparedButtonStyle, ProductAppearanceOwner, ProductSelectionFact,
        },
        layout::{EdgeInsets, FlexParams, Padding},
        paint::Color,
        presentation::{
            ExchangeRecipe, PresentationAxis, PresentationComposition, PresentationConfiguration, PresentationLimits, PresentationMotionPolicy,
            PresentationOutcome, PresentationRequest, PresentationSettlement, PresentationSource, PresentationTicket,
        },
        theme::Theme,
        widget::Widget,
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    utils::id::TreeWidgetId,
    widgets::{
        button::{Button, ToolbarButtonTone},
        flex::Flex,
        label::Label,
        text_block::TextBlock,
        toolbar::{Toolbar, ToolbarOverflow},
    },
};

fn main() -> Result<(), String> {
    tracing_subscriber::fmt().with_max_level(tracing::Level::WARN).init();
    let theme = Theme::default();
    let screen = AppearanceDemo::new(&theme)?;
    App::new(
        AppConfig::new("Button appearance — native acceptance")
            .with_size(960.0, 820.0)
            .with_theme(theme),
    )
    .run(screen);
    Ok(())
}

fn product_style(theme: &Theme) -> Result<PreparedButtonStyle, String> {
    let contract = ButtonAppearanceContract::standard();
    let mut values = theme.button_appearance_values(&contract);
    let paint = |surface| ButtonPaintValues {
        surface:       AppearanceSurface::Solid(surface),
        radius:        16.0,
        content_color: Color::from_srgb(1.0, 1.0, 1.0, 1.0),
        underlay:      None,
        border:        Some(AppearanceStroke {
            color: Color::from_srgb(0.70, 0.85, 1.0, 1.0),
            width: 2.0,
        }),
        overlay:       None,
    };
    values.metrics = Some(ButtonAppearanceMetrics {
        padding: Padding::symmetric(32.0, 20.0),
    });
    values.resting = Some(paint(Color::from_srgb(0.08, 0.24, 0.65, 1.0)));
    values.hovered = Some(paint(Color::from_srgb(0.02, 0.48, 0.46, 1.0)));
    values.pressed = Some(paint(Color::from_srgb(0.64, 0.08, 0.34, 1.0)));
    values.focus = Some(AppearanceStroke {
        color: Color::from_srgb(1.0, 0.90, 0.12, 1.0),
        width: 4.0,
    });
    let configuration = ButtonAppearanceConfiguration::new(
        AppearanceConfigurationId {
            owner:      AppearanceConfigurationOwner::Product(ProductAppearanceOwner(1)),
            generation: 1,
        },
        contract,
        vec![ButtonAppearanceDefinition {
            selector: AppearanceSelector::button(),
            values,
        }],
        Vec::new(),
    )
    .map_err(|error| format!("Invalid demo configuration: {error:?}"))?;
    configuration
        .prepare_style(AppearanceSelector::button(), AppearanceFallbackPolicy::Reject)
        .map_err(|error| format!("Incomplete demo configuration: {error:?}"))
}

const TOOLBAR_MODE_OWNER: ProductAppearanceOwner = ProductAppearanceOwner(2);

#[derive(Clone, Copy)]
enum Action {
    ToggleSkin,
    ActivateTarget,
    AddItem,
    Refresh,
    ToggleFilters,
    RemoveItem,
}

struct DemoNodes {
    target:    WidgetHandle<Button>,
    target_id: TreeWidgetId,
    status:    WidgetHandle<Label>,
    help:      [NodeId; 2],
}

struct ToolbarNodes {
    filters: WidgetHandle<Button>,
    remove:  WidgetHandle<Button>,
    summary: WidgetHandle<Label>,
}

struct AppearanceDemo {
    placeholder:        Label,
    nodes:              Option<DemoNodes>,
    product_style:      PreparedButtonStyle,
    product_active:     bool,
    activations:        u64,
    actions:            Receiver<Action>,
    sender:             Sender<Action>,
    presentation_cause: u64,
    presentation:       Option<PresentationTicket>,
    toolbar:            Option<ToolbarNodes>,
    items:              u64,
    filters_active:     bool,
    refreshes:          u64,
}

impl AppearanceDemo {
    fn new(theme: &Theme) -> Result<Self, String> {
        let (sender, actions) = mpsc::channel();
        Ok(Self {
            placeholder: Label::new(""),
            nodes: None,
            product_style: product_style(theme)?,
            product_active: false,
            activations: 0,
            actions,
            sender,
            presentation_cause: 0,
            presentation: None,
            toolbar: None,
            items: 3,
            filters_active: false,
            refreshes: 0,
        })
    }

    fn status(&self, id: TreeWidgetId) -> String {
        let skin = if self.product_active { "Product" } else { "Framework" };
        format!("Target: {skin} | ID: {} | Activations: {}", id.0, self.activations)
    }

    fn toolbar_summary(&self) -> String {
        let filters = if self.filters_active { "on" } else { "off" };
        format!("Items: {} | Filters: {filters} | Refreshes: {}", self.items, self.refreshes)
    }

    fn toolbar_command(&self, caption: &str, action: Action, tone: Option<ToolbarButtonTone>) -> Button {
        let sender = self.sender.clone();
        let button = Button::with_text(caption).on_click(move || {
            if let Err(error) = sender.send(action) {
                tracing::error!(%error, "toolbar action receiver was dropped");
            }
        });

        match tone {
            Some(tone) => button.with_toolbar_chrome(tone).with_focus_cue_modality(FocusCueModality::KeyboardOnly),
            None => button,
        }
    }
}

impl Screen for AppearanceDemo {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.nodes.is_some() {
            return &mut self.placeholder;
        }

        let text_size = cx.app.theme.typography.font_size;
        let root = cx.mount_child(Box::new(Flex::column().with_padding(EdgeInsets::all(16.0)).with_spacing(10.0)));
        add_label(cx.tree, root, "Button appearance / native renderer", 0);
        add_text(cx.tree, root, "Tab or Shift+Tab moves focus. Hold Enter or Space to press. Release to activate.", text_size, 1);
        add_text(cx.tree, root, "Product: blue at rest, teal on hover, magenta when pressed, with a yellow focus outline.", text_size, 2);

        let comparison = cx.tree.add_child(root, Box::new(Flex::row().with_wrap().with_spacing(12.0)), None, 3);
        let framework = column(cx.tree, comparison, 0);
        add_label(cx.tree, framework, "Framework / default", 0);
        cx.tree.add_child(framework, Box::new(Button::with_text("Activate")), None, 1);
        add_text(cx.tree, framework, "Unmodified Theme values and padding", text_size, 2);

        let product = column(cx.tree, comparison, 1);
        add_label(cx.tree, product, "Product / solid configuration", 0);
        let mut product_button = Button::with_text("Activate");
        product_button
            .set_appearance(self.product_style.clone(), None)
            .expect("the fixed solid demo style must be admitted by Button");
        cx.tree.add_child(product, Box::new(product_button), None, 1);
        add_text(cx.tree, product, "32 horizontal / 20 vertical padding", text_size, 2);

        add_label(cx.tree, root, "Runtime replacement / one retained Button", 4);
        let sender = self.sender.clone();
        cx.tree.add_child(
            root,
            Box::new(Button::with_text("Switch target: Framework / Product").on_click(move || {
                if let Err(error) = sender.send(Action::ToggleSkin) {
                    tracing::error!(%error, "demo action receiver was dropped");
                }
            })),
            None,
            5,
        );
        let runtime = cx.tree.add_child(root, Box::new(Flex::row().with_wrap().with_spacing(12.0)), None, 6);
        let target_column = column(cx.tree, runtime, 0);
        add_label(cx.tree, target_column, "Switchable target", 0);
        let sender = self.sender.clone();
        let target = cx.tree.add_child(
            target_column,
            Box::new(Button::with_text("Activate").on_click(move || {
                if let Err(error) = sender.send(Action::ActivateTarget) {
                    tracing::error!(%error, "demo action receiver was dropped");
                }
            })),
            None,
            1,
        );
        let reference = column(cx.tree, runtime, 1);
        add_label(cx.tree, reference, "Unchanged / Framework reference", 0);
        cx.tree.add_child(reference, Box::new(Button::with_text("Activate")), None, 1);

        let target_id = cx.tree.widget_id_for_node(target).expect("newly mounted target has an ID");
        let status = add_label(cx.tree, root, self.status(target_id), 7);
        let first_help = add_label(cx.tree, root, "Skin changes size and padding. ID and count stay.", 8);
        let second_help = add_label(cx.tree, root, "Compare with the reference. Close to exit.", 9);
        add_text(
            cx.tree,
            root,
            "Toolbar: Add item uses the primary style. Quiet buttons run commands or toggle Filters. Remove is disabled at zero.",
            text_size,
            10,
        );
        let toolbar_host = cx.tree.add_child(root, Box::new(Flex::column()), None, 11);
        let band = Toolbar::new().with_overflow(ToolbarOverflow::Wrap).mount(cx.tree, toolbar_host);
        let add = self.toolbar_command("Add item", Action::AddItem, None);
        cx.tree.add_child(band.content, Box::new(add), None, 0);
        let refresh = self.toolbar_command("Refresh", Action::Refresh, Some(ToolbarButtonTone::Neutral));
        cx.tree.add_child(band.content, Box::new(refresh), None, 1);
        let mut filters = self.toolbar_command("Filters", Action::ToggleFilters, Some(ToolbarButtonTone::Neutral));
        filters.set_toolbar_chrome(
            ToolbarButtonTone::Neutral,
            Some(ProductSelectionFact {
                owner:    TOOLBAR_MODE_OWNER,
                selected: self.filters_active,
            }),
        );
        let filters = cx.tree.add_child(band.content, Box::new(filters), None, 2);
        let remove = self.toolbar_command("Remove item", Action::RemoveItem, Some(ToolbarButtonTone::Destructive));
        let remove = cx.tree.add_child(band.content, Box::new(remove), None, 3);
        cx.tree.add_child(
            band.content,
            Box::new(
                Button::with_text("Unavailable")
                    .with_toolbar_chrome(ToolbarButtonTone::Neutral)
                    .with_focus_cue_modality(FocusCueModality::KeyboardOnly)
                    .with_enabled(false),
            ),
            None,
            4,
        );
        let summary = add_label(cx.tree, root, self.toolbar_summary(), 12);
        self.toolbar = Some(ToolbarNodes {
            filters: cx.tree.widget_handle(filters).expect("mounted mode Button"),
            remove:  cx.tree.widget_handle(remove).expect("mounted remove Button"),
            summary: cx.tree.widget_handle(summary).expect("mounted toolbar summary"),
        });
        self.nodes = Some(DemoNodes {
            target: cx.tree.widget_handle(target).expect("mounted demo target Button"),
            target_id,
            status: cx.tree.widget_handle(status).expect("mounted demo status Label"),
            help: [first_help, second_help],
        });
        // Application-owned finite policy, not framework motion defaults. These
        // bounds include conservative repeated charges of the shared font lease.
        // The engine's custody/retirement tests measure the solid/text profile.
        cx.tree
            .configure_presentation(PresentationConfiguration {
                owner:   cx.tree.widget_id_for_node(root).expect("mounted root"),
                sources: [target, status, first_help, second_help]
                    .map(|node| PresentationSource::Widget(cx.tree.widget_id_for_node(node).expect("mounted source")))
                    .to_vec(),
                policy:  PresentationMotionPolicy {
                    enabled:                   true,
                    allow_nonessential_motion: true,
                    limits:                    PresentationLimits {
                        groups:                  1,
                        queued_requests:         8,
                        sources:                 4,
                        source_widgets:          16,
                        occurrences:             16,
                        generations:             32,
                        nodes:                   2048,
                        depth:                   24,
                        dependency_edges:        4096,
                        cpu_bytes:               512 * 1024 * 1024,
                        text_bytes:              65536,
                        font_bytes:              512 * 1024 * 1024,
                        resource_bytes:          0,
                        in_flight_bytes:         512 * 1024 * 1024,
                        capture_nodes_per_frame: 4096,
                        max_duration_secs:       1.0,
                        max_historical_age_ms:   4000,
                    },
                },
            })
            .expect("finite demo source custody");
        &mut self.placeholder
    }

    fn take_rebuild_flag(&mut self) -> bool {
        self.nodes.is_none()
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if let Some(tree) = cx.tree.as_deref_mut() {
            self.update(tree);
        }
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        let Some(nodes) = self.nodes.as_ref() else { return };
        let previous_target = (self.product_active, self.activations);
        let previous_toolbar = (self.items, self.filters_active, self.refreshes);

        // Callbacks only enqueue actions. Existing screen update authority owns
        // value replacement; Button classifies its padding/paint invalidation.
        while let Ok(action) = self.actions.try_recv() {
            let target = tree.resolve_widget(&nodes.target).expect("retained demo target Button");
            assert_eq!(tree.widget_id_for_node(target), Some(nodes.target_id));
            match action {
                Action::ToggleSkin => {
                    self.presentation_cause = self.presentation_cause.checked_add(1).expect("demo cause exhausted");
                    let replaces = self.presentation.and_then(|ticket| {
                        tree.presentation_receipts()
                            .iter()
                            .find(|receipt| receipt.ticket == ticket)
                            .filter(|receipt| matches!(receipt.outcome, PresentationOutcome::Reserved | PresentationOutcome::Admitted))
                            .map(|_| ticket.group)
                    });
                    let source = |node| PresentationSource::Widget(tree.widget_id_for_node(node).expect("retained source"));
                    let status = tree.resolve_widget(&nodes.status).expect("retained demo status Label");
                    let request = PresentationRequest {
                        cause: self.presentation_cause,
                        composition: PresentationComposition::Exchange(ExchangeRecipe {
                            replacement: source(target),
                            displaced:   [status, nodes.help[0], nodes.help[1]].map(source).to_vec(),
                            axis:        PresentationAxis::Vertical,
                        }),
                        duration_secs: 0.36,
                        easing: Easing::Linear,
                        replaces,
                        settlement: PresentationSettlement::Canonical,
                    };
                    match tree.request_presentation(request) {
                        Ok(ticket) => self.presentation = Some(ticket),
                        Err(reason) => {
                            tracing::warn!(?reason, "Exchange settled to canonical appearance")
                        }
                    }
                    tree.update_widget(&nodes.target, |button, _| {
                        if self.product_active {
                            button.use_default_appearance();
                        } else {
                            button
                                .set_appearance(self.product_style.clone(), None)
                                .expect("the fixed solid demo style must remain admitted");
                        }
                    })
                    .expect("retained demo target Button");
                    self.product_active = !self.product_active;
                }
                Action::ActivateTarget => self.activations += 1,
                Action::AddItem => self.items += 1,
                Action::Refresh => self.refreshes += 1,
                Action::ToggleFilters => self.filters_active = !self.filters_active,
                Action::RemoveItem => {
                    if self.items > 0 {
                        self.items -= 1;
                    }
                }
            }
        }

        if (self.product_active, self.activations) != previous_target {
            tree.set_label_text(&nodes.status, self.status(nodes.target_id))
                .expect("retained demo status Label");
        }

        if (self.items, self.filters_active, self.refreshes) != previous_toolbar {
            let toolbar = self.toolbar.as_ref().expect("toolbar mounts with demo nodes");
            let (previous_items, previous_filters_active, _) = previous_toolbar;
            if self.filters_active != previous_filters_active {
                tree.update_widget(&toolbar.filters, |button, _| {
                    button.set_toolbar_chrome(
                        ToolbarButtonTone::Neutral,
                        Some(ProductSelectionFact {
                            owner:    TOOLBAR_MODE_OWNER,
                            selected: self.filters_active,
                        }),
                    );
                })
                .expect("retained mode Button");
            }

            if (self.items > 0) != (previous_items > 0) {
                tree.request_widget_enabled_handle(&toolbar.remove, self.items > 0)
                    .expect("ordinary remove availability");
            }

            tree.set_label_text(&toolbar.summary, self.toolbar_summary()).expect("retained toolbar summary");
        }
    }
}

fn add_label(tree: &mut WidgetTree, parent: NodeId, text: impl Into<String>, order: i16) -> NodeId {
    tree.add_child(parent, Box::new(Label::new(text)), None, order)
}

fn add_text(tree: &mut WidgetTree, parent: NodeId, text: &str, size: f32, order: i16) -> NodeId {
    tree.add_child(parent, Box::new(TextBlock::new(text).with_size(size)), None, order)
}

fn column(tree: &mut WidgetTree, parent: NodeId, order: i16) -> NodeId {
    let node = tree.add_child(parent, Box::new(Flex::column().with_spacing(6.0)), None, order);
    tree.set_flex(
        node,
        FlexParams {
            grow:   0.0,
            shrink: 1.0,
            basis:  248.0,
        },
    );
    node
}
