---
doc-id: halcyon-generated-api-quick-reference
class: generated
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-24
governing-specs:
  - SPEC-HAL-309
---

# API Quick Reference (Generated)

**Generated mechanically** from rust-analyzer-backed Grip semantic
inspection at revision `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`
(INV-309-8). Authority is exactly that revision — nothing more.

**Method:** `grip serve --surface proxy`, workspace
`the Halcyon checkout`, commands of the form
`inspect <Type> facets members limit <n>` and
`inspect <Type> facets source`. Signatures below are verbatim anchored
extracts. **Coverage is partial and every truncation is recorded** — to
extend, rerun the listed command with `after <next_cursor>`.

| Type | Extracted | Omitted | Continuation |
|---|---|---|---|
| `Widget` trait | 58 + 3 core fns | 0 | complete (members + head read) |
| `Screen` trait | full source | 0 | complete |
| `WidgetTree` | 60 | 62 | `inspect WidgetTree facets members limit 60 after 60` |
| `Theme` | 27 | 0 | complete |
| `DensityMode` | full source | 0 | complete |
| `TextEngine` trait | full source | 0 | complete |
| `SceneBuilder` | 40 | 49 | `inspect SceneBuilder facets members limit 40 after 40` |
| `SceneGraph` | 9 | 0 | complete |
| `WgpuRenderer` | 50 | 153 | `inspect WgpuRenderer facets members limit 50 after 50` |
| `TabularSubstrate` | 40 | 111 | `inspect TabularSubstrate facets members limit 40 after 40` |
| `ListViewCore` | 30 | 85 | `inspect ListViewCore facets members limit 30 after 30` |
| `DataSource` trait | 10 | 0 | complete |
| `ActionRegistry` | 16 | 0 | complete |
| `BindingRegistry` | 11 | 0 | complete |
| `UpdateContext` | 14 | 0 | complete |
| `SignalStore` | 11 | 0 | complete |
| `App` / `AppConfig` | full | 0 | complete |
| `Constraints` / `LayoutResult` | full source | 0 | complete |
| `ScrollContainer` | head + doc | fields past :55 | `read src/core/scroll_container.rs 55 200` |
| `KeyboardAuthorityMode`, `AgentServerProfile` | full source | 0 | complete |

## core::app

```rust
// src/core/app.rs:9060-9074
pub struct App { config: AppConfig }
pub fn new(config: AppConfig) -> Self
pub fn run<S: Screen + 'static>(mut self, screen: S)

// src/core/app.rs:7108-7190
pub struct AppConfig {
    pub title: String,
    pub width: f32,
    pub height: f32,
    pub theme: Theme,
    pub agent_tx: Option<AgentEventSender>,
    pub agent_action_rx: Option<AgentActionReceiver>,
    pub agent_server_port: Option<u16>,
    pub agent_server_profile: AgentServerProfile,
    pub tower_config: Option<TowerConfig>,
}
pub fn new(title: impl Into<String>) -> Self
pub fn with_size(mut self, width: f32, height: f32) -> Self
pub fn with_theme(mut self, theme: Theme) -> Self
pub fn with_agent_channel(mut self) -> (Self, AgentEventReceiver, AgentActionSender)

// Screen trait — src/core/app.rs:4785-4909
fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget
fn on_enter(&mut self, _cx: &mut ScreenContext<'_>)
fn on_leave(&mut self, _cx: &mut ScreenContext<'_>)
fn handle_app_event(&mut self, _event: &AppEvent, _cx: &mut ScreenContext<'_>)
fn handle_signal(&mut self, _signal: &SignalEnvelope, _cx: &mut ScreenContext<'_>) -> bool
fn paint_child_window_scene(&self, _window: &ChildWindowSceneState, _cx: &mut ChildWindowPaintContext<'_>) -> bool
fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool
fn flush_pending_actions(&mut self, _cx: &mut ScreenContext<'_>)
fn covers_point(&self, _logical_pos: Point) -> bool
fn dismiss_policy(&self) -> DismissPolicy
fn mark_rebuild(&mut self)
fn take_rebuild_flag(&mut self) -> bool          // default: true
fn update(&mut self, _tree: &mut WidgetTree)
```

## core::widget (trait Widget — src/core/widget/mod.rs:2058-2765)

```rust
fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult
fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId])
fn paint_overlay(&self, _cx: &mut PaintContext, _rect: RectF, _tree_widget_id: TreeWidgetId)
fn update(&mut self, _dt: f32, _cx: &mut UpdateContext)
fn needs_update(&self) -> bool
fn needs_animation(&self) -> bool
fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool
fn hit_testable(&self) -> bool
fn focusable(&self) -> bool
fn clip_bounds(&self) -> Option<RectF>
fn clip_bounds_rounded(&self) -> Option<RoundedCorners>
fn scroll_offset(&self) -> Option<(f32, f32)>
fn scroll_container(&self) -> Option<&ScrollContainer>
fn scroll_container_mut(&mut self) -> Option<&mut ScrollContainer>
fn wants_scroll(&self) -> bool
fn needs_viewport_constraint(&self) -> bool
fn sync_scroll(&mut self, _scroll_y: f32) -> bool
fn take_requested_scroll_y(&mut self) -> Option<f32>
fn separator_hit_bands(&self) -> Option<Vec<f32>>
fn height_stable(&self) -> bool
fn on_mount(&mut self); fn on_unmount(&mut self); fn pre_layout(&mut self)
fn text_info(&self) -> Option<(&str, f32, Color)>
fn content_key(&self) -> Option<WidgetContentKey>
fn layout_axis(&self) -> Option<Axis>
fn on_focus(&mut self, _cx: &mut EventContext); fn on_blur(&mut self, _cx: &mut EventContext)
fn on_capture_enter(&mut self, _cx: &mut EventContext); fn on_capture_leave(&mut self, _cx: &mut EventContext)
fn focus_indicator_geometry(&self, own_rect: RectF) -> FocusIndicatorGeometry
fn paints_own_focus_indicator(&self) -> bool
fn is_focus_scope(&self) -> bool; fn defines_focus_scope(&self) -> bool
fn accepts_keyboard_activation(&self) -> bool; fn on_keyboard_activate(&mut self, _cx: &mut EventContext)
fn capture_eligible(&self) -> bool
fn on_hover_enter(&mut self, _cx: &mut EventContext); fn on_hover_leave(&mut self, _cx: &mut EventContext)
fn gesture_surface(&self) -> &'static [GestureKind]
fn on_gesture_commit(&mut self, _cx: &mut EventContext, _kind: GestureKind)
fn on_gesture_cancel(&mut self, _cx: &mut EventContext, _kind: GestureKind)
fn handle_projected_action(&mut self, _cx: &mut EventContext, _logical_id: LogicalItemId, _logical_index: usize, _action: ProjectedAction) -> bool
fn deferred_wiring(&self) -> Option<&dyn DeferredWiring>; fn deferred_wiring_mut(&mut self) -> Option<&mut dyn DeferredWiring>
fn provided_authority(&self) -> Option<(&dyn Any, TypeId)>; fn provided_authority_mut(&mut self) -> Option<(&mut dyn Any, TypeId)>
fn as_authority_owner(&mut self) -> Option<&mut dyn AuthorityOwner>
fn drag_payload(&self) -> Option<Box<dyn Any>>
fn paint_drag_proxy(&self, _cx: &mut PaintContext, _rect: RectF, _alpha: f32)
fn accepts_drop(&self, _payload_type: TypeId) -> bool
fn on_drag_enter(&mut self); fn on_drag_leave(&mut self); fn on_drop(&mut self, _payload: Box<dyn Any>) -> bool
fn clear_read_only_text_selection(&mut self) -> bool
fn set_paint_disabled(&mut self, _disabled: bool)
fn has_pending_anchor_resolution(&self) -> bool
fn as_anchor_resolver(&self) -> Option<&dyn AnchorResolver>
fn as_input_projection_provider(&self) -> Option<&dyn InputProjectionProvider>
fn debug_type_name(&self) -> &'static str
```

```rust
// UpdateContext — src/core/widget/mod.rs:1931-2005
pub fn theme(&self) -> Option<&Theme>
pub fn start_animation<T: Interpolatable + Copy + 'static>(&mut self, anim: Animation<T>) -> Option<TransitionHandle>
pub fn invalidate_paint(&mut self)
pub fn invalidate_paint_subtree(&mut self)
pub fn invalidate_layout(&mut self)
```

## core::layout / scroll

```rust
// src/core/layout.rs:24-33, :106-111
pub struct LayoutResult { pub size: Size, pub content_size: Size,
    pub viewport_size: Option<Size>, pub scroll_offset: Option<(f32, f32)> }
pub struct Constraints { pub min_width: f32, pub max_width: f32,
    pub min_height: f32, pub max_height: f32 }

// src/core/scroll_container.rs:28-55
pub enum ScrollInputMode { Normal, Drag }
pub struct ScrollContainer { pub content_size: Size, pub viewport_size: Size, /* dual offsets… (fields past :55 not extracted) */ }
```

## core::widget_tree (WidgetTree — first 60 of 122 members)

```rust
// src/core/widget_tree.rs:205-1053
pub root: Option<NodeId>
pub fn new() -> Self
pub fn create_root(&mut self, widget: Box<dyn Widget>, key: Option<WidgetKey>, z_order: i16) -> NodeId
pub fn add_child(&mut self, parent_id: NodeId, widget: Box<dyn Widget>, key: Option<WidgetKey>, z_order: i16) -> NodeId
pub fn remove_node(&mut self, node_id: NodeId)
pub fn node(&self, node_id: NodeId) -> Option<&WidgetNode>
pub fn node_mut(&mut self, node_id: NodeId) -> Option<&mut WidgetNode>
pub fn iter_nodes(&self) -> impl Iterator<Item = (NodeId, &WidgetNode)>
pub fn find_by_id(&self, widget_id: TreeWidgetId) -> Option<NodeId>
pub fn children(&self, parent_id: NodeId) -> Vec<NodeId>
pub fn clear_children(&mut self, parent_id: NodeId)
pub fn parent(&self, node_id: NodeId) -> Option<NodeId>
pub fn drain_pending_removals(&mut self) -> Vec<TreeWidgetId>
pub fn drain_pending_node_removals(&mut self) -> Vec<NodeId>
pub fn scroll_anchor_nodes(&self) -> &[NodeId]
pub fn begin_layout_scroll_anchor(&mut self, anchor_node: NodeId, affected_region_node: NodeId, intent: LayoutScrollAnchorIntent) -> bool
pub fn for_each_node_in_stable_order(&self, f: impl FnMut(NodeId))
pub fn lookup_authority<'a, A: Authority + 'static>(&'a self, from_node: NodeId) -> Option<Projection<'a, A>>
pub fn find_authority_owner<A: Authority + 'static>(&self, from_node: NodeId) -> Option<TreeWidgetId>
pub fn intent_buffers_mut(&mut self) -> &mut IntentBuffers
pub fn drain_intent_buffers(&mut self) -> Vec<(TreeWidgetId, Vec<Box<dyn Intent>>)>
pub fn is_descendant(&self, node_id: NodeId, ancestor_id: NodeId) -> bool
pub fn filter_focus_scopes(&self, nodes: &[NodeId]) -> Vec<NodeId>
pub fn set_rect(&mut self, node_id: NodeId, rect: RectF); pub fn get_rect(&self, node_id: NodeId) -> Option<RectF>
pub fn set_flex(&mut self, node_id: NodeId, flex: FlexParams); pub fn get_flex(&self, node_id: NodeId) -> FlexParams
pub fn set_agent_hint(&mut self, node_id: NodeId, hint: impl Into<String>)
pub fn wants_scroll(&self, node_id: NodeId) -> bool
pub fn needs_viewport_constraint(&self, node_id: NodeId) -> bool
pub fn height_stable(&self, node_id: NodeId) -> bool
pub fn set_overflow(&mut self, node_id: NodeId, overflow: OverflowMode)
pub fn set_layout_scroll_offset(&mut self, node_id: NodeId, offset: Option<(f32, f32)>)
pub fn set_absolute_xy(&mut self, node_id: NodeId, pos: Point)
// 62 further members not extracted — see continuation command above
```

## core::theme

```rust
// src/core/theme.rs:47-58, :2006-2293
pub enum DensityMode { Compact /*default*/, Regular, Comfortable }
pub struct Theme { pub density: DensityMode, pub geometry: GeometrySpec,
    pub typography: TypographySpec, pub colors: ColorSpec,
    pub interaction: InteractionSpec, pub styles: StyleSpec,
    pub spacing: SpacingSpec, pub padding: PaddingSpec,
    pub borders: BorderSpec, pub radii: RadiusSpec,
    pub scrollbar_geom: ScrollbarGeometrySpec, pub list_geom: ListGeometrySpec,
    pub shadows: ShadowSpec, pub focus_ring: FocusRingSpec, pub tooltip: TooltipSpec }
pub fn dark() -> Self; pub fn dark_with_density(density: DensityMode) -> Self
pub fn light() -> Self; pub fn light_with_density(density: DensityMode) -> Self
pub fn is_dark(&self) -> bool; pub fn toggle(&mut self); pub fn set_density(&mut self, density: DensityMode)
pub fn control_border(&self, focused: bool, captured: bool, error: bool) -> (Color, f32)
pub fn chrome_radius(&self, category: ControlChromeCategory, requested: f32, is_round: bool) -> f32
pub fn control_chrome(&self, category: ControlChromeCategory, state: ControlChromeState, validation: ControlValidationState) -> ControlChromeSpec
impl Default for Theme { fn default() -> Self { Self::light() } }   // :2289-2293
```

## core::text_engine (trait TextEngine — src/core/text_engine.rs:221-271)

```rust
fn measure(&mut self, text: &str, font_size: f32) -> (f32, f32)
fn metrics(&mut self, text: &str, font_size: f32) -> TextMetrics
fn font_metrics(&mut self, font_size: f32) -> TextMetrics    // default impl
fn shape(&mut self, text: &str, font_size: f32) -> GlyphRun
fn draw(&mut self, run: &GlyphRun, x: f32, y: f32, color: Color, sink: &mut dyn PaintSink)
fn draw_with_backgrounds(&mut self, run: &GlyphRun, x: f32, y: f32, color: Color, backgrounds: Vec<TextBackgroundSpan>, sink: &mut dyn PaintSink)
fn shaper(&self) -> Option<&TextShaper>                       // default None
```

## core::scene (first 40 of 89 SceneBuilder members; SceneGraph complete)

```rust
// src/core/scene/mod.rs:1096-1189
pub struct SceneGraph { pub root: Vec<SceneNode>, pub clear_color: Color, /* key_widget_map */ }
pub fn new() -> Self; pub fn clear(&mut self)
pub fn key_widget_map(&self) -> &HashMap<SceneNodeKey, u64>
pub fn find_node_by_key(&self, key: SceneNodeKey) -> Option<&SceneNode>

// src/core/scene/mod.rs:1218-1843 (SceneBuilder, extracted subset)
pub fn new() -> Self; pub fn with_scale_factor(scale_factor: f32) -> Self
pub fn scale_factor(&self) -> f32; pub fn set_clear_color(&mut self, color: Color)
pub fn set_current_painting_widget(&mut self, widget_id: u64); pub fn clear_current_painting_widget(&mut self)
pub fn begin_clip(&mut self, rect: RectF, rounded: Option<RoundedCorners>); pub fn end_clip(&mut self)
pub fn with_clip<F, R>(&mut self, rect: RectF, rounded: Option<RoundedCorners>, f: F) -> R
pub fn clip_stack_depth(&self) -> usize
pub fn begin_scroll(&mut self, offset: (f32, f32)); pub fn end_scroll(&mut self)
pub fn push_rect(&mut self, rect: RectF, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>)
pub fn push_border_rect(&mut self, rect: RectF, fill_color: Color, border_color: Color, border_width: f32, radius: f32, z_index: ZIndex, key: Option<SceneNodeKey>)
pub fn push_rounded_rect(&mut self, rect: RectF, color: Color, radius: f32, z_index: ZIndex, key: Option<SceneNodeKey>)
pub fn push_text(&mut self, position: Point, text: String, font_size: f32, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>)
pub fn push_text_with_backgrounds(&mut self, position: Point, text: String, font_size: f32, color: Color, backgrounds: Vec<TextBackgroundSpan>, z_index: ZIndex, key: Option<SceneNodeKey>)
pub fn push_text_probe(&mut self, position: Point, text: String, font_size: f32, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>)
pub fn push_image(&mut self, rect: RectF, texture_id: u64, uv_rect: RectF, tint: Color, z_index: ZIndex, key: Option<SceneNodeKey>)
// 49 further members not extracted
```

## runtime (actions)

```rust
// src/runtime/actions.rs:333-620
pub struct ActionRegistry { pub actions: HashMap<ActionId, Action>,
    pub shortcut_map: HashMap<Shortcut, ActionId>, pub list: Vec<ActionId>,
    pub binding_registry: BindingRegistry }
pub fn add(&mut self, action: Action)
pub fn find_action_by_shortcut(&self, shortcut: &Shortcut) -> Option<ActionId>
pub fn execute(&self, id: ActionId, cx: &mut AppContext)
pub fn try_execute_shortcut(&self, shortcut: &Shortcut, cx: &mut AppContext) -> bool
pub fn all(&self) -> impl Iterator<Item = &Action>
pub fn by_scope(&self, scope: ActionScope) -> impl Iterator<Item = &Action>
pub fn search_basic<'a>(&'a self, query: &str, out: &mut Vec<&'a Action>)
pub fn search_fuzzy<'a>(&'a self, query: &str, out: &mut Vec<(&'a Action, i32)>)
pub fn search<'a>(&'a self, query: &str, out: &mut Vec<&'a Action>)

// src/runtime/binding_registry.rs:123-221
pub fn add(&mut self, binding: Binding)
pub fn remove_by_tag(&mut self, tag: &str); pub fn remove_all_runtime(&mut self)
pub fn resolve(&mut self)
pub fn lookup(&mut self, pattern: &InputPattern) -> Option<ActionId>
pub fn has_binding(&mut self, pattern: &InputPattern) -> bool
```

## model::signal_store

```rust
// src/model/signal_store.rs:40-123
pub fn create<T: 'static + Clone + PartialEq>(&mut self, initial: T) -> SignalHandle<T>
pub fn get<T: 'static + Clone>(&self, handle: SignalHandle<T>) -> T
pub fn set<T: 'static + Clone + PartialEq>(&mut self, handle: SignalHandle<T>, value: T)
pub fn watch<T: 'static + Clone>(&mut self, handle: SignalHandle<T>, node_id: NodeId) -> T
pub fn take_pending_dirty(&mut self) -> Vec<NodeId>
pub fn remove_subscriber(&mut self, node_id: NodeId); pub fn remove_subscribers(&mut self, node_ids: &[NodeId])
```

## widgets::tabular_view (DataSource trait — src/widgets/tabular_view/data_adapter.rs:460-549)

```rust
fn row_ids(&self) -> &[RowId]
fn order_access(&self) -> OrderAccess
fn order_revision(&self) -> OrderRevision
fn order_window(&self, request: OrderWindowRequest) -> ValueState<OrderWindow>
fn locate_row(&self, revision: OrderRevision, row_id: RowId) -> ValueState<Option<usize>>
fn sort_key_for_column(&self, column: ColumnId) -> Option<SortKey>
fn sort_capability(&self, _key: &SortKey) -> SortCapability
fn applied_sort(&self) -> Option<AppliedSortSnapshot>
fn request_sort(&mut self, request: SortRequest) -> SortRequestOutcome
fn commit_cell(&mut self, _row: RowId, _column: ColumnId, _value: CellValue) -> bool
```

## Not Extracted (scope statement)

Widget-corpus constructors (`src/widgets/*` beyond the tabular types
above), Plot API, paragraph/text-editing types, compositor/renderer
internals past the §tables, and the remaining truncated members. The
widget inventory file `src/widgets/mod.rs` was dirty in the working tree
at generation time and was deliberately not read. Extend with the
continuation commands in the coverage table; regenerate wholesale after
the market-detail unit settles.
