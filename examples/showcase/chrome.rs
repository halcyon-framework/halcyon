use halcyon::{
    core::{
        composition::{build, flex, mount, widget},
        layout::{Alignment, Constraints, EdgeInsets, FlexParams, Justification, LayoutResult},
        math::RectF,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetTree},
    },
    utils::id::WidgetInternalId,
    widgets::{divider::Divider, flex::Flex, flex_spacer::FlexSpacer, label::Label, tab_bar::TabBar},
};

#[cfg(target_arch = "wasm32")]
use super::tip::Tip;

/// Presentation for the Showcase's existing header and footer rows.
/// The real Flex still owns child measurement, wrapping and positioning.
pub(super) struct ChromeBand {
    body:   Flex,
    height: f32,
}

impl ChromeBand {
    pub(super) fn new(height: f32) -> Self {
        Self {
            body: Flex::column().with_align_items(Alignment::Stretch).with_justify_content(Justification::Center),
            height,
        }
    }
}

impl WidgetDowncast for ChromeBand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ChromeBand {
    fn id(&self) -> WidgetInternalId {
        self.body.id()
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let mut measured = Vec::with_capacity(children.len());
        let mut content_height: f32 = 0.0;
        let mut content_width: f32 = constraints.min_width;
        let row_min_width = if constraints.max_width.is_finite() { constraints.max_width } else { constraints.min_width };
        for &child in children {
            let result = cx.layout_child_full(child, Constraints::new(row_min_width, constraints.max_width, 0.0, f32::INFINITY));
            content_height += result.size.height;
            content_width = content_width.max(result.size.width);
            measured.push((child, result));
        }
        let size = constraints.constrain(halcyon::core::math::Size::new(content_width, self.height.max(content_height)));
        let mut y = (size.height - content_height).max(0.0) * 0.5;
        content_width = size.width;
        for (child, result) in measured {
            cx.set_child_rect(child, RectF::new(0.0, y, size.width, result.size.height));
            y += result.size.height;
            content_width = content_width.max(result.content_size.width);
        }
        LayoutResult::new(size, halcyon::core::math::Size::new(content_width, content_height.max(size.height)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_rect(rect, cx.theme.colors.surfaces.chrome, 0, cx.scene_key);
    }
}

pub(super) struct MountedChrome {
    pub(super) tab_bar: WidgetHandle<TabBar>,
    update_rate:        WidgetHandle<Label>,
    uptime:             WidgetHandle<Label>,
    process:            WidgetHandle<LiveStat>,
}

struct StatusRowMounts {
    #[cfg(not(target_arch = "wasm32"))]
    update_rate: WidgetHandle<Label>,
    #[cfg(target_arch = "wasm32")]
    update_rate: WidgetHandle<Tip>,
    uptime: WidgetHandle<Label>,
    process: WidgetHandle<LiveStat>,
}

impl MountedChrome {
    pub(super) fn mount(
        tree: &mut WidgetTree,
        parent: NodeId,
        tab_bar: WidgetHandle<TabBar>,
        wrap: bool,
        update_rate: String,
        uptime: String,
        process: String,
    ) -> Self {
        let mut row = Flex::row()
            .with_spacing(10.0)
            .with_align_items(Alignment::Center)
            .with_padding(EdgeInsets::new(3.0, 12.0, 3.0, 12.0));
        if wrap {
            row = row.with_wrap();
        }

        // Fixed slots keep value changes local to paint and preserve the status layout.
        let band = tree.add_child(parent, Box::new(ChromeBand::new(24.0)), None, 8);
        let status = mount(
            tree,
            band,
            flex(
                row,
                build(|scope| {
                    scope.mount(widget(FlexSpacer::new()).with_flex(FlexParams::flexible(1.0)))?;

                    #[cfg(not(target_arch = "wasm32"))]
                    let rate = widget(Label::new(update_rate));
                    #[cfg(target_arch = "wasm32")]
                    let rate = widget(Tip::new("Safari may prefer 60fps. See README."));
                    let update_rate = scope.mount(rate.with_z_order(1).with_flex(FlexParams::fixed(136.0)).capture())?;

                    scope.mount(widget(Divider::vertical()).with_z_order(2))?;
                    let uptime = scope.mount(widget(Label::new(uptime)).with_z_order(3).with_flex(FlexParams::fixed(144.0)).capture())?;
                    scope.mount(widget(Divider::vertical()).with_z_order(4))?;
                    scope.mount(widget(Label::new("GPU: active")).with_z_order(5).with_flex(FlexParams::fixed(96.0)))?;
                    scope.mount(widget(Divider::vertical()).with_z_order(6))?;
                    let process = scope.mount(widget(LiveStat::new(process)).with_z_order(7).with_flex(FlexParams::fixed(216.0)).capture())?;

                    Ok(StatusRowMounts { update_rate, uptime, process })
                }),
            )
            .with_z_order(0),
        )
        .expect("Showcase status row");

        #[cfg(not(target_arch = "wasm32"))]
        let update_rate = status.update_rate;
        #[cfg(target_arch = "wasm32")]
        let update_rate = {
            let tip = tree.resolve_widget(&status.update_rate).expect("Showcase browser update-rate tooltip");
            mount(tree, tip, widget(Label::new(update_rate)).capture()).expect("Showcase browser update-rate label")
        };

        Self {
            tab_bar,
            update_rate,
            uptime: status.uptime,
            process: status.process,
        }
    }

    pub(super) fn tab_scroll_x(&self, tree: &WidgetTree) -> Option<f32> {
        match tree.read_widget(&self.tab_bar, TabBar::scroll_x) {
            Ok(scroll) => Some(scroll),
            Err(WidgetAccessError::RetiredMount) => None,
            Err(error) => panic!("Showcase tab scroll: {error}"),
        }
    }

    pub(super) fn project_clocks(&self, tree: &mut WidgetTree, update_rate: String, uptime: String) {
        project_label(tree, &self.update_rate, update_rate, "update rate");
        project_label(tree, &self.uptime, uptime, "uptime");
    }

    pub(super) fn project_process(&self, tree: &mut WidgetTree, text: String) {
        check_projection(
            tree.update_widget(&self.process, |stat, invalidation| {
                if stat.set_text(text) {
                    invalidation.invalidate_paint();
                }
            }),
            "process metrics",
        );
    }
}

fn project_label(tree: &mut WidgetTree, target: &WidgetHandle<Label>, text: String, context: &str) {
    check_projection(
        tree.update_widget(target, |label, invalidation| {
            if label.text != text {
                label.set_text(text);
                invalidation.invalidate_paint();
            }
        }),
        context,
    );
}

fn check_projection(result: Result<(), WidgetAccessError>, context: &str) {
    match result {
        Ok(()) | Err(WidgetAccessError::RetiredMount) => {}
        Err(error) => panic!("Showcase {context}: {error}"),
    }
}

// ─── LiveStat (status-bar live metric) ───────────────────
//
// SPEC-HAL-354: telemetry needs update ticks, not continuous paint. The screen
// invalidates this owner only when set_text reports a changed readout.
// Rendering and pointer transparency remain the same as an ordinary Label.
struct LiveStat {
    inner: Label,
}

impl LiveStat {
    fn new(text: impl Into<String>) -> Self {
        Self { inner: Label::new(text) }
    }

    fn set_text(&mut self, text: impl Into<String>) -> bool {
        let text = text.into();
        if self.inner.text == text {
            false
        } else {
            self.inner.set_text(text);
            true
        }
    }
}

impl WidgetDowncast for LiveStat {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for LiveStat {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        self.inner.layout(cx, constraints, children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        self.inner.paint(cx, rect, children);
    }

    fn id(&self) -> WidgetInternalId {
        self.inner.id()
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "LiveStat"
    }

    fn needs_update(&self) -> bool {
        true
    }
}
