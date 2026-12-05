// Showcase — List View tab content.
//
// Ports examples/listview.rs (the authoritative ListView demo, SPEC-HAL-179/179A)
// into the showcase, substituting `parent` (the showcase's content_node) for the
// standalone's root Flex column:
//
//   content_node (passed in by ShowcaseScreen::build)
//     +- ListView (flex 1.0)
//          +- ScrollArea (horizontal scrollbar enabled, scroll-link + freeze wired)
//          |    +- ListViewBody
//          +- ListViewFooter (0-height structural no-op)
//
// Six columns (Index pinned-left, Name, Description, Status, Choice, Category)
// total 1150px, exceeding the tab content area on a default-sized window, so the
// horizontal scrollbar engages and header/body move in lockstep via the
// HorizontalScrollLink. ROW_COUNT rows prove virtualization (only the visible rows
// are realized). Data is synchronous, in-memory, and deterministic
// (DemoDataSource, SPEC-HAL-188), so the showcase is reproducible across runs.

use std::collections::HashMap;

use super::ShowcaseScreen;
use halcyon::{
    core::{
        app::ScreenFrameContext,
        composition::{list_view, mount},
        layout::FlexParams,
        widget_tree::NodeId,
    },
    prelude::*,
    widgets::{
        list_view::ListView,
        tabular_view::{
            Column, ColumnScrollDomain,
            column::ColumnId,
            data_adapter::{CellCapabilities, CellValue, ColumnInvalidationScope, DataInvalidationEvent, DataSource, Extent, UniverseMode, ValueState},
            row::RowId,
        },
    },
};

// Number of rows (proves virtualization at scale).
const ROW_COUNT: usize = 10_000;

// Footer remains mounted for structural resize completeness, but is hidden in
// the showcase because it has no content of its own.
const FOOTER_HEIGHT: f32 = 0.0;

// Column widths. Total 80 + 200 + 400 + 150 + 120 + 200 = 1150px > tab content width
// on a default window -> horizontal scroll engages.
const COL_INDEX_WIDTH: f32 = 80.0;
const COL_NAME_WIDTH: f32 = 200.0;
const COL_DESC_WIDTH: f32 = 400.0;
const COL_STATUS_WIDTH: f32 = 150.0;
const COL_CHOICE_WIDTH: f32 = 120.0;
const COL_CATEGORY_WIDTH: f32 = 200.0;

// Column identifiers, set after ListView configures its columns.
#[derive(Default)]
struct DemoColumns {
    index:       Option<ColumnId>,
    name:        Option<ColumnId>,
    description: Option<ColumnId>,
    status:      Option<ColumnId>,
    choice:      Option<ColumnId>,
    category:    Option<ColumnId>,
}

// In-memory, deterministic data source (SPEC-HAL-188).
struct DemoDataSource {
    rows:             Vec<RowId>,
    // O(1) RowId -> position lookup. The framework re-queries every visible
    // cell per frame, so an O(N) lookup here would freeze at scale.
    index_by_id:      HashMap<RowId, usize>,
    columns:          DemoColumns,
    choice_overrides: HashMap<RowId, String>,
    pending_events:   Vec<DataInvalidationEvent>,
}

impl DemoDataSource {
    fn new() -> Self {
        let rows: Vec<RowId> = (0..ROW_COUNT).map(|_| RowId::new()).collect();
        let index_by_id: HashMap<RowId, usize> = rows.iter().enumerate().map(|(i, r)| (*r, i)).collect();
        Self {
            rows,
            index_by_id,
            columns: DemoColumns::default(),
            choice_overrides: HashMap::new(),
            pending_events: Vec::new(),
        }
    }

    fn set_columns(&mut self, index: ColumnId, name: ColumnId, description: ColumnId, status: ColumnId, choice: ColumnId, category: ColumnId) {
        self.columns.index = Some(index);
        self.columns.name = Some(name);
        self.columns.description = Some(description);
        self.columns.status = Some(status);
        self.columns.choice = Some(choice);
        self.columns.category = Some(category);
    }

    fn row_index(&self, row_id: RowId) -> Option<usize> {
        self.index_by_id.get(&row_id).copied()
    }
}

fn choice_options() -> Vec<(String, String)> {
    ["Alpha", "Beta", "Gamma", "Delta"]
        .into_iter()
        .map(|value| (value.to_string(), value.to_string()))
        .collect()
}

impl DataSource for DemoDataSource {
    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        let Some(idx) = self.row_index(row) else {
            return ValueState::Missing;
        };

        if Some(column) == self.columns.index {
            ValueState::Ready(CellValue::Int(idx as i64))
        } else if Some(column) == self.columns.name {
            ValueState::Ready(CellValue::String(format!("Item {}", idx)))
        } else if Some(column) == self.columns.description {
            ValueState::Ready(CellValue::String(format!("Description for row {} - demo data with some extra text", idx)))
        } else if Some(column) == self.columns.status {
            let status = match idx % 3 {
                0 => "Active",
                1 => "Pending",
                _ => "Archived",
            };
            ValueState::Ready(CellValue::String(status.to_string()))
        } else if Some(column) == self.columns.choice {
            let choice = self.choice_overrides.get(&row).cloned().unwrap_or_else(|| match idx % 4 {
                0 => "Alpha".to_string(),
                1 => "Beta".to_string(),
                2 => "Gamma".to_string(),
                _ => "Delta".to_string(),
            });
            ValueState::Ready(CellValue::String(choice))
        } else if Some(column) == self.columns.category {
            let category = match idx % 4 {
                0 => "Engineering",
                1 => "Marketing",
                2 => "Finance",
                _ => "Operations",
            };
            ValueState::Ready(CellValue::String(category.to_string()))
        } else {
            ValueState::Missing
        }
    }

    fn capabilities(&self, _row: RowId, column: ColumnId) -> CellCapabilities {
        if Some(column) == self.columns.choice {
            CellCapabilities {
                visible:     true,
                readable:    true,
                editable:    true,
                committable: true,
                redacted:    false,
            }
        } else {
            CellCapabilities::default()
        }
    }

    fn commit_cell(&mut self, row: RowId, column: ColumnId, value: CellValue) -> bool {
        if Some(column) != self.columns.choice {
            return false;
        }

        let CellValue::String(choice) = value else {
            return false;
        };

        self.choice_overrides.insert(row, choice);
        self.pending_events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    vec![row],
            columns: ColumnInvalidationScope::Specific(vec![column]),
        });
        true
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.pending_events)
    }
}

impl ShowcaseScreen {
    /// Build the List View tab content.
    ///
    /// Mirrors examples/listview.rs:233-314, substituting `parent` (the
    /// showcase's content_node) for the standalone's root Flex column.
    pub(super) fn build_list_view(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let source = DemoDataSource::new();

        let mut list_view_value = ListView::new(source);

        // Index is pinned left -- fixed during horizontal scroll.
        let col_index = list_view_value.add_column_raw("Index", Column::new(COL_INDEX_WIDTH).with_scroll_domain(ColumnScrollDomain::PinnedLeft));
        let col_name = list_view_value.add_column("Name", COL_NAME_WIDTH);
        let col_desc = list_view_value.add_column("Description", COL_DESC_WIDTH);
        let col_status = list_view_value.add_column("Status", COL_STATUS_WIDTH);
        let col_choice = list_view_value.add_column("Choice", COL_CHOICE_WIDTH);
        let col_category = list_view_value.add_column("Category", COL_CATEGORY_WIDTH);
        list_view_value.set_column_combo_options(col_choice, choice_options());

        list_view_value
            .adapter_mut()
            .source_mut()
            .set_columns(col_index, col_name, col_desc, col_status, col_choice, col_category);

        list_view_value.set_footer_height(FOOTER_HEIGHT);

        mount(cx.tree, parent, list_view(list_view_value).with_horizontal_scrollbar(true).with_flex(FlexParams::flexible(1.0)))
            .expect("Showcase ListView assembly");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon::{
        core::{
            app::{ScreenContext, UiThreadConfig, spawn_ui_thread},
            event::{FusedInputEvent, PointerButton, PointerDevice, RawButtonState, RawInputEvent, WindowId},
            math::{Point, RectF, Size},
            paint::LAYER_OVERLAY,
            scene::{SceneNode, SceneSwapchain},
            widget_tree::{WidgetHandle, WidgetTree},
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{combo_box::ComboBox, screen_host::ScreenHost, scroll_area::ScrollArea},
    };
    use std::{
        sync::{Arc, mpsc},
        time::{Duration, Instant},
    };

    fn caption(nodes: &[SceneNode], value: &str, overlay: bool) -> Option<Point> {
        nodes.iter().find_map(|node| match node {
            SceneNode::Text(text) if text.text == value && (!overlay || text.z_index >= LAYER_OVERLAY) => Some(text.position),
            SceneNode::RetainedFragment(fragment) => caption(&fragment.children, value, overlay),
            SceneNode::Clip(clip) => caption(&clip.children, value, overlay),
            SceneNode::Layer(layer) => caption(&layer.children, value, overlay),
            SceneNode::Scroll(scroll) => caption(&scroll.children, value, overlay).map(|p| Point::new(p.x - scroll.offset.0, p.y - scroll.offset.1)),
            _ => None,
        })
    }

    #[derive(Debug)]
    struct Observation {
        host:      u64,
        body:      u64,
        rows:      usize,
        residents: usize,
        viewport:  RectF,
        scroll:    (f32, f32),
        index:     Option<Point>,
        choice:    Option<RectF>,
        delta:     Option<Point>,
        committed: usize,
    }

    struct ObservedList {
        screen:   ShowcaseScreen,
        scenes:   Arc<SceneSwapchain>,
        outgoing: mpsc::Sender<Observation>,
        scroll:   mpsc::Receiver<(f32, f32)>,
        host:     Option<WidgetHandle<ListView<DemoDataSource>>>,
    }
    impl Screen for ObservedList {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            self.screen.build(cx)
        }
        fn take_rebuild_flag(&mut self) -> bool {
            self.screen.take_rebuild_flag()
        }
        fn update(&mut self, tree: &mut WidgetTree) {
            self.screen.update(tree);
        }
        fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
            self.screen.handle_input(event, cx)
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            self.screen.flush_pending_actions(cx);
            let (Some(tree), Some(frame)) = (cx.tree.as_deref_mut(), self.scenes.latest()) else {
                return;
            };
            if self.host.is_none() {
                let mut pending = vec![tree.root().unwrap()];
                while let Some(node) = pending.pop() {
                    if tree.node(node).unwrap().widget().as_any().is::<ListView<DemoDataSource>>() {
                        self.host = Some(tree.widget_handle(node).unwrap());
                        break;
                    }
                    pending.extend(tree.children(node));
                }
            }
            let Some(handle) = &self.host else { return };
            let host = tree.resolve_widget(handle).unwrap();
            let scroll = tree.children(host)[0];
            let body = tree.children(scroll)[0];
            if let Ok((x, y)) = self.scroll.try_recv() {
                tree.node_mut(scroll)
                    .unwrap()
                    .widget_mut()
                    .as_any_mut()
                    .downcast_mut::<ScrollArea>()
                    .unwrap()
                    .scroll_to(x, y);
                tree.mark_layout_dirty(scroll);
                return;
            }
            if [host, scroll, body].iter().any(|&node| tree.node(node).unwrap().dirty_layout) {
                return;
            }
            let area = tree.node(scroll).unwrap().widget().as_any().downcast_ref::<ScrollArea>().unwrap();
            let offset = (area.horizontal_scroll_offset(), area.visual_scroll_y());
            let viewport = tree.get_absolute_paint_rect(scroll).unwrap();
            let mut pending = vec![body];
            let mut residents = 0;
            let mut choice = None;
            while let Some(node) = pending.pop() {
                if tree.node(node).unwrap().widget().as_any().is::<ComboBox>() {
                    residents += 1;
                    let (x, y) = tree.cumulative_scroll_offset(node);
                    let rect = tree.get_absolute_paint_rect(node).unwrap().translate(-x, -y);
                    if rect.y >= viewport.y && rect.bottom() <= viewport.bottom() && rect.x >= viewport.x && rect.right() <= viewport.right() {
                        choice = Some(rect);
                    }
                }
                pending.extend(tree.children(node));
            }
            let index = caption(&frame.scene.root, "Index", false);
            let (rows, committed) = tree
                .update_widget(handle, |list, _| {
                    let count = list.row_count();
                    let adapter = list.adapter_mut();
                    let source = adapter.source();
                    assert_eq!(count, source.rows.len());
                    (source.rows.len(), source.choice_overrides.len())
                })
                .unwrap();
            let _ = self.outgoing.send(Observation {
                host: tree.widget_id_for_node(host).unwrap().raw(),
                body: tree.widget_id_for_node(body).unwrap().raw(),
                rows,
                residents,
                viewport,
                scroll: offset,
                index,
                choice,
                delta: caption(&frame.scene.root, "Delta", true),
                committed,
            });
        }
    }

    #[test]
    fn list_view_recipe_preserves_virtualized_showcase_assembly() {
        let scenes = SceneSwapchain::new();
        let (input, events) = mpsc::channel();
        let (outgoing, observations) = mpsc::channel();
        let (scroll, requests) = mpsc::channel();
        let mut config =
            UiThreadConfig::new(Theme::light(), Box::new(FontManagerTextEngine::new_with_system_ui()), Constraints::tight(Size::new(1080.0, 660.0)));
        let observed_scenes = scenes.clone();
        config.initial_screen = Some(Box::new(move || {
            let mut screen = ShowcaseScreen::new();
            screen.current_section = super::super::Section::ListView;
            Box::new(ObservedList {
                screen,
                scenes: observed_scenes,
                outgoing,
                scroll: requests,
                host: None,
            })
        }));
        let worker = spawn_ui_thread(
            config,
            || {
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
                (tree, root)
            },
            events,
            scenes,
        );
        let wait = |label: &str, predicate: &dyn Fn(&Observation) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(8);
            let mut last = String::new();
            loop {
                let observed = observations
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .unwrap_or_else(|e| panic!("expected {label}: {e}; last {last}"));
                if predicate(&observed) {
                    return observed;
                }
                last = format!("{observed:?}");
            }
        };
        let wake = || {
            input
                .send(RawInputEvent::PointerMoved {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    device:    PointerDevice::Mouse,
                    position:  Point::new(10.0, 10.0),
                    delta:     (0.0, 0.0),
                })
                .unwrap();
        };
        // Bring the real Choice column into the existing scrollable viewport.
        scroll.send((50.0, 0.0)).unwrap();
        wake();
        let initial = wait("mounted real Choice window", &|o| o.scroll.0 == 50.0 && o.residents > 0 && o.choice.is_some() && o.index.is_some());
        assert_eq!(initial.rows, ROW_COUNT);
        // Legacy fixed-height HTS includes the bottom boundary row; resident
        // Choice manifests come only from that window (plus any active pin).
        let bound = (initial.viewport.height / 24.0).ceil() as usize + 2;
        assert!(initial.residents <= bound, "{} residents for viewport {:?}, bound {bound}", initial.residents, initial.viewport);
        let identity = (initial.host, initial.body);
        scroll.send((20.0, 2400.0)).unwrap();
        wake();
        let moved = wait("both axes settled", &|o| o.scroll == (20.0, 2400.0) && o.choice.is_some() && o.index.is_some());
        assert_eq!((moved.host, moved.body), identity);
        assert_eq!(moved.index.unwrap().x, initial.index.unwrap().x, "Index stays pinned while linked body/header scroll");
        let choice = moved.choice.unwrap();
        assert!((choice.x - initial.choice.unwrap().x - 30.0).abs() < 0.01);
        assert!(moved.residents <= bound + 1, "bounded manifest plus existing active-editor pin");
        let click = |p: Point| {
            let time = Instant::now();
            input
                .send(RawInputEvent::PointerMoved {
                    window_id: WindowId::PRIMARY,
                    time,
                    device: PointerDevice::Mouse,
                    position: p,
                    delta: (0.0, 0.0),
                })
                .unwrap();
            for (offset, state) in [(1, RawButtonState::Pressed), (2, RawButtonState::Released)] {
                input
                    .send(RawInputEvent::PointerButton {
                        window_id: WindowId::PRIMARY,
                        time: time + Duration::from_millis(offset),
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        state,
                        position: p,
                    })
                    .unwrap();
            }
        };
        click(Point::new(choice.right() - 9.0, choice.y + choice.height * 0.5));
        let opened = wait("actual resident Choice popup", &|o| o.delta.is_some());
        let option = opened.delta.unwrap();
        click(Point::new(option.x + 5.0, option.y + 7.0));
        let committed = wait("real provider Choice commit", &|o| o.committed == 1 && o.delta.is_none());
        assert_eq!((committed.host, committed.body), identity);
        scroll.send((0.0, 0.0)).unwrap();
        wake();
        let restored = wait("restored linked viewport", &|o| o.scroll == (0.0, 0.0));
        assert_eq!((restored.host, restored.body), identity);
        assert_eq!(restored.committed, 1);
        println!(
            "actual Showcase rows {}, resident bound {}, initial/moved/restored {}/{}/{}, host/body {:?}",
            ROW_COUNT, bound, initial.residents, moved.residents, restored.residents, identity
        );
        drop(input);
        worker.join().unwrap();
    }
}
