---
doc-id: halcyon-guide-widget-catalog
class: first-class
authority: explanatory-non-binding
halcyon-revision: ff0f676c441f75ed4fdc7b9b9df423118f069a75
verified-at: 2026-12-27
governing-specs:
  - SPEC-HAL-011
  - SPEC-HAL-201
  - SPEC-HAL-273
  - SPEC-HAL-309
  - SPEC-HAL-354
  - SPEC-HAL-405
  - SPEC-HAL-427
---

# Widget catalog

**Building your first screen?** Follow `counter_view` in [hello_world.rs](../../examples/hello_world.rs)
on the `0.298.0-beta` source checkout. Its button declares `Counter::increment`
and its label declares `Counter::text`. The View owns the checked connection
to the mounted label. To see that path while the application runs, follow the
[Inspector walkthrough](inspector.md).

**Looking for a type?** Search this page for its Rust name. The module
column links to its source. For example, the `TimePicker` row gives the
path `halcyon::widgets::time_picker::TimePicker`. The last column links to a source file
and gives the line where you can start reading. A dash means no reading example is linked here.

## Which value should I read?

### TextField and ComboBox

To edit a name, see how [form_field.rs](../../examples/form_field.rs)
sends changes from a `TextField` to a draft at lines 71–72 and handles Save
separately at line 83.

For a choice like a country, decide which question the form needs to answer.

| Question | What to use |
| --- | --- |
| Which offered option is selected now? | `ComboBox::selected_option()` checks the current editor observation and whether the ID is still offered. |
| What did the user just confirm? | `take_committed()` consumes the latest pending commit. The next read returns `None` until another commit arrives. |
| What string goes with that choice? | For a pending existing option, call `committed_value_string()` **before** `take_committed()`. It reads the current nonempty mapping or falls back to the label. |

Highlighting a row alone does not confirm it. The simple constructors
assign IDs by position. If the options can move, provide your own IDs
with `set_options`. Compare [a commit reader](../../examples/combo_box.rs)
at line 152 with [grouped choices](../../examples/grouped_combo_box.rs)
at line 93. The relevant methods are in [combo_box.rs](../../src/widgets/combo_box.rs)
at lines 1690, 1724, 1775, 1798, 1922 and 2072.

### TimePicker and DateTimePicker

Use [time_picker.rs](../../examples/time_picker.rs) to compare 24-hour time,
AM/PM, seconds and a working-hours preset. Start at 09:30 with a 15-minute
step. Move to the minutes column and press Up. `working()` now reads 09:45
while `value()` still reads 09:30. Enter commits the change and calls
the handler. Escape discards the preview. A programmatic `set_value()`
replaces both times without calling the handler.

See [TimePicker](../../src/widgets/time_picker.rs) at lines 186, 253–274,
457–462, 494–510 and 910–922. Check the full time when a form requires
a strict interval. The current preset allows 17:00 to advance to 17:15.
[Known time input differences](audits/contradictions.md#c18-timepicker)
also cover digit entry and the adjustment policy.

For a date in an anchored panel, see the two `DateTimePicker` controls
in [filter_popover.rs](../../examples/filter_popover.rs) at lines 230 and 234.

## How do the pieces fit together?

- **Commands in a band.** In [choice_presentation.rs](../../examples/choice_presentation.rs)
  the `Toolbar` at line 276 contains groups. Follow the actual choice
  control at line 257 to the commit reader at line 326. The group arranges
  its children. The control still handles the choice.
- **A shared label column.** In [the input showcase](../../examples/showcase/tab_inputs.rs),
  compare the `ControlAlignmentGroup` at line 529 with the `ControlCaption`
  at line 549. Keep the alignment local to the rows that belong together.
- **A scrolling body.** In [order_book.rs](../../examples/order_book.rs)
  the book creates its own body at line 182. Give `wire_content` the body
  node and `set_scroll_area` the viewport node. Read row events on the
  same book. See [the container](../../src/widgets/order_book.rs) at
  lines 324, 340 and 401.
- **Records with columns.** Start with `ListView` for flat rows and
  `TreeView` for nested rows. The [tabular guide](tabular-and-hierarchical-views.md)
  explains the shared machinery. For a price ladder aligned with a plot,
  see [plot and market detail](plot-and-market-detail.md).

## Find a type by task

### Start with a window or a form

| Type or entry point | Module | Source to read · line |
| --- | --- | --- |
| `Button` | [`button`](../../src/widgets/button.rs) | [hello_world.rs](../../examples/hello_world.rs) · 37 |
| `Label` | [`label`](../../src/widgets/label.rs) | [hello_world.rs](../../examples/hello_world.rs) · 38 |
| `TextField` | [`text_field`](../../src/widgets/text_field.rs) | [form_field.rs](../../examples/form_field.rs) · 71 |
| `Checkbox` | [`checkbox`](../../src/widgets/checkbox.rs) | [checkbox.rs](../../examples/checkbox.rs) · 65 |
| `Switch` | [`switch`](../../src/widgets/switch.rs) | [switch.rs](../../examples/switch.rs) · 72 |
| `RadioButton` | [`radio_button`](../../src/widgets/radio_button.rs) | — |
| `RadioGroup` | [`radio_group_widget`](../../src/widgets/radio_group_widget.rs) | [radio_button.rs](../../examples/radio_button.rs) · 70 |
| `RadioGroupState`, `RadioGroupEvent` | [`radio_group`](../../src/widgets/radio_group.rs) | — |
| `SegmentedControl` | [`segmented_control`](../../src/widgets/segmented_control.rs) | [segmented_control.rs](../../examples/segmented_control.rs) · 66 |
| `ComboBox` | [`combo_box`](../../src/widgets/combo_box.rs) | [grouped_combo_box.rs](../../examples/grouped_combo_box.rs) · 93 |
| `TagInput` | [`tag_input`](../../src/widgets/tag_input.rs) | [tag_input.rs](../../examples/tag_input.rs) · 144 |
| `KeybindEditor` | [`keybind_editor`](../../src/widgets/keybind_editor.rs) | [keybind_editor.rs](../../examples/keybind_editor.rs) · 121 |
| `ControlCaption` | [`control_caption`](../../src/widgets/control_caption.rs) | [tab_inputs.rs](../../examples/showcase/tab_inputs.rs) · 549 |
| `ControlAlignmentGroup` | [`control_alignment_group`](../../src/widgets/control_alignment_group.rs) | [tab_inputs.rs](../../examples/showcase/tab_inputs.rs) · 529 |

### Arrange the screen

| Type or entry point | Module | Source to read · line |
| --- | --- | --- |
| `Flex` | [`flex`](../../src/widgets/flex.rs) | [form_field.rs](../../examples/form_field.rs) · 76 |
| `Container` | [`container`](../../src/widgets/container.rs) | [switch.rs](../../examples/switch.rs) · 57 |
| `Panel` | [`panel`](../../src/widgets/panel.rs) | [card.rs](../../examples/card.rs) · 35 |
| `GroupBox` | [`groupbox`](../../src/widgets/groupbox.rs) | [card.rs](../../examples/card.rs) · 44 |
| `FixedSpacer` | [`fixed_spacer`](../../src/widgets/fixed_spacer.rs) | [color_picker_field.rs](../../examples/color_picker_field.rs) · 48 |
| `FlexSpacer` | [`flex_spacer`](../../src/widgets/flex_spacer.rs) | [color_picker.rs](../../examples/color_picker.rs) · 51 |
| `Divider` | [`divider`](../../src/widgets/divider.rs) | [divider.rs](../../examples/divider.rs) · 57 |
| `FlowGrid` | [`flow_grid`](../../src/widgets/flow_grid.rs) | [flow_grid_layouts.rs](../../examples/flow_grid_layouts.rs) · 72 |
| `SplitPane` | [`split_pane`](../../src/widgets/split_pane.rs) | [split_pane.rs](../../examples/split_pane.rs) · 168 |
| `ScrollArea` | [`scroll_area`](../../src/widgets/scroll_area.rs) | [treeview_basic.rs](../../examples/treeview_basic.rs) · 69 |
| `ScrollbarState`, `ScrollbarConfig` | [`scrollbar`](../../src/widgets/scrollbar.rs) | — |
| `SectionHeader` | [`section_header`](../../src/widgets/section_header.rs) | [section_header.rs](../../examples/section_header.rs) · 48 |
| `DisclosureSectionHeader`, `SectionBandHeader`, `SectionMetaHeader` | [`section_surfaces`](../../src/widgets/section_surfaces.rs) | [section_surfaces.rs](../../examples/section_surfaces.rs) · 283 |
| `SeparatorGroup` | [`separator_group`](../../src/widgets/separator_group.rs) | — |
| `ExclusionFlow` | [`exclusion_flow`](../../src/widgets/exclusion_flow.rs) | — |
| `ScreenHost` | [`screen_host`](../../src/widgets/screen_host.rs) | [hosted_todo.rs](../../examples/hosted_todo.rs) · 53 |

### Edit numbers, dates and colors

| Type or entry point | Module | Source to read · line |
| --- | --- | --- |
| `Slider` | [`slider`](../../src/widgets/slider.rs) | [slider.rs](../../examples/slider.rs) · 68 |
| `RangeSlider` | [`range_slider`](../../src/widgets/range_slider.rs) | [range_slider.rs](../../examples/range_slider.rs) · 55 |
| `SpinBox` | [`spin_box`](../../src/widgets/spin_box.rs) | [spin_box.rs](../../examples/spin_box.rs) · 68 |
| `TimePicker` | [`time_picker`](../../src/widgets/time_picker.rs) | [time_picker.rs](../../examples/time_picker.rs) · 58 |
| `DateTimePicker` | [`date_time_picker`](../../src/widgets/date_time_picker.rs) | [filter_popover.rs](../../examples/filter_popover.rs) · 230 |
| `DatePickerWidget` | [`date_picker`](../../src/widgets/date_picker.rs) | [date_picker.rs](../../examples/date_picker.rs) · 89 |
| `DatePickerField` | [`date_picker_field`](../../src/widgets/date_picker_field.rs) | [date_picker.rs](../../examples/date_picker.rs) · 189 |
| `ColorPicker` | [`color_picker`](../../src/widgets/color_picker.rs) | [color_picker.rs](../../examples/color_picker.rs) · 52 |
| `ColorPickerField` | [`color_picker_field`](../../src/widgets/color_picker_field.rs) | [color_picker_field.rs](../../examples/color_picker_field.rs) · 54 |

### Present text, images and status

| Type or entry point | Module | Source to read · line |
| --- | --- | --- |
| `TextBlock` | [`text_block`](../../src/widgets/text_block.rs) | [textblock_showcase.rs](../../examples/textblock_showcase.rs) · 44 |
| `TextArea` | [`text_area`](../../src/widgets/text_area.rs) | [grouped_combo_box.rs](../../examples/grouped_combo_box.rs) · 133 |
| `TextEdit` | [`text_edit`](../../src/widgets/text_edit.rs) | — |
| `MarkdownView` | [`markdown`](../../src/widgets/markdown/mod.rs) | [markdown.rs](../../examples/markdown.rs) · 120 |
| `ImageView` | [`image_view`](../../src/widgets/image_view.rs) | [image_view.rs](../../examples/image_view.rs) · 136 |
| `AuxiliaryText` | [`auxiliary_text`](../../src/widgets/auxiliary_text.rs) | — |
| `KeyValueStrip`, `LabelValueReadout`, `ReadoutTable`, `StatusBadge`, `StatusGrid` | [`readout`](../../src/widgets/readout.rs) | [shipment_review.rs](../../examples/shipment_review.rs) · 119 |
| `ProgressBar` | [`progress_bar`](../../src/widgets/progress_bar.rs) | [progress_bar.rs](../../examples/progress_bar.rs) · 70 |
| `BusyIndicator` | [`busy_indicator`](../../src/widgets/busy_indicator.rs) | [busy_indicator.rs](../../examples/busy_indicator.rs) · 61 |
| `Gauge` | [`gauge`](../../src/widgets/gauge.rs) | [gauge.rs](../../examples/gauge.rs) · 159 |
| `LinearGauge` | [`linear_gauge`](../../src/widgets/linear_gauge.rs) | [linear_gauge.rs](../../examples/linear_gauge.rs) · 172 |
| `Sparkline` | [`sparkline`](../../src/widgets/sparkline.rs) | [sparkline.rs](../../examples/sparkline.rs) · 52 |
| `Console`, `ConsoleBody` | [`console`](../../src/widgets/console.rs) | [console.rs](../../examples/console.rs) · 64 |
| `EventLog` | [`event_log`](../../src/widgets/event_log/mod.rs) | [eventlog.rs](../../examples/eventlog.rs) · 146 |
| `NotificationLogWidget` | [`notification_log`](../../src/widgets/notification_log.rs) | [notification.rs](../../examples/notification.rs) · 60 |

### Navigate and run commands

| Type or entry point | Module | Source to read · line |
| --- | --- | --- |
| `Toolbar`, `ToolbarGroup` | [`toolbar`](../../src/widgets/toolbar.rs) | [choice_presentation.rs](../../examples/choice_presentation.rs) · 276 |
| `MenuBar` | [`menu_bar`](../../src/widgets/menu_bar.rs) | — |
| `DropdownMenu` | [`dropdown_menu`](../../src/widgets/dropdown_menu.rs) | [dropdown_menu.rs](../../examples/dropdown_menu.rs) · 135 |
| `ContextMenu` | [`context_menu`](../../src/widgets/context_menu.rs) | — |
| `PopupMenu` | [`popup_menu`](../../src/widgets/popup_menu.rs) | [popup_menu.rs](../../examples/popup_menu.rs) · 138 |
| `ActionPalette` | [`action_palette`](../../src/widgets/action_palette.rs) | — |
| `Breadcrumbs` | [`breadcrumbs`](../../src/widgets/breadcrumbs.rs) | [breadcrumbs.rs](../../examples/breadcrumbs.rs) · 121 |
| `TabBar` | [`tab_bar`](../../src/widgets/tab_bar.rs) | [tab_bar.rs](../../examples/tab_bar.rs) · 80 |
| `TabSwitcher` | [`tab_switcher`](../../src/widgets/tab_switcher.rs) | — |
| `Navigator`, `body::NavigatorBody` | [`navigator`](../../src/widgets/navigator/mod.rs) | [navigator.rs](../../examples/navigator.rs) · 160 |

### Show help and feedback

| Type or entry point | Module | Source to read · line |
| --- | --- | --- |
| `Dialog` (a `Screen`) | [`dialog`](../../src/widgets/dialog.rs) | — |
| `ToastWidget` | [`toast`](../../src/widgets/toast.rs) | — |
| `TooltipHost` | [`tooltip_host`](../../src/widgets/tooltip_host.rs) | [toolbar.rs](../../examples/todo/views/toolbar.rs) · 97 |
| `TooltipSurface` | [`tooltip_surface`](../../src/widgets/tooltip_surface.rs) | [tutorial.rs](../../examples/tutorial.rs) · 136 |

### Browse and edit records

| Type or entry point | Module | Source to read · line |
| --- | --- | --- |
| `List` | [`list`](../../src/widgets/list.rs) | [list.rs](../../examples/list.rs) · 55 |
| `ListView`, `ListViewBody`, `ListViewFooter` | [`list_view`](../../src/widgets/list_view/mod.rs) | [listview_basic.rs](../../examples/listview_basic.rs) · 128 |
| `TreeView`, `TreeViewBody`, `TreeViewFooter` | [`tree_view`](../../src/widgets/tree_view/mod.rs) | [treeview_basic.rs](../../examples/treeview_basic.rs) · 58 |
| `PropertyEditor`, `PropertyEditorBody`, `PropertyEditorFooter` | [`property_editor`](../../src/widgets/property_editor/mod.rs) | [property_editor.rs](../../examples/property_editor.rs) · 569 |
| `TabularSubstrate` | [`tabular_view`](../../src/widgets/tabular_view/mod.rs) | — |

### Explore diagrams and timelines

| Type or entry point | Module | Source to read · line |
| --- | --- | --- |
| `NodeFlowSurface` | [`node_flow_surface`](../../src/widgets/node_flow_surface.rs) | [Test at node_flow_action_tests.rs](../../src/tests/app/node_flow_action_tests.rs) · 61 |
| `TimelineCanvas` | [`timeline_canvas`](../../src/widgets/timeline_canvas.rs) | [bound.rs](../../examples/temporal_demos/bound.rs) · 421 |
| `TimelineHeader` | [`timeline_header`](../../src/widgets/timeline_header.rs) | [bound.rs](../../examples/temporal_demos/bound.rs) · 420 |
| `TimelineSpatialSnapshot` | [`timeline_spatial`](../../src/widgets/timeline_spatial.rs) | — |

### Display market data

| Type or entry point | Module | Source to read · line |
| --- | --- | --- |
| `OrderBook` | [`order_book`](../../src/widgets/order_book.rs) | [order_book.rs](../../examples/order_book.rs) · 176 |
| `OrderBookBody` | [`order_book_body`](../../src/widgets/order_book_body.rs) | [order_book.rs](../../examples/order_book.rs) · 182 |
| `AlignedOrderBook` | [`aligned_order_book`](../../src/widgets/aligned_order_book.rs) | — |

### Find supporting code

| Type or entry point | Module | Source to read · line |
| --- | --- | --- |
| `TextDocument` | [`text_document`](../../src/widgets/text_document.rs) | — |
| `TextLayoutCache` | [`text_layout_cache`](../../src/widgets/text_layout_cache.rs) | — |
| `TextWidgetTestHarness` (tests or `test-harness`) | [`text_widget_test_harness`](../../src/widgets/text_widget_test_harness.rs) | — |
| `paint_disclosure_indicator` | [`disclosure_indicator`](../../src/widgets/disclosure_indicator.rs) | — |
| Crate-private toggle logic | [`disclosure_toggle`](../../src/widgets/disclosure_toggle.rs) | — |
| `MenuSurfaceOverlay` | [`menu_surface`](../../src/widgets/menu_surface.rs) | — |
| `paint_trigger_chrome` | [`trigger_chrome`](../../src/widgets/trigger_chrome.rs) | — |

## Reading the implementation

- [Widget declarations](../../src/widgets/mod.rs) at lines 1–15 introduce
  the core widgets and the geometry rule for framework authors. Reuse
  theme geometry or record the specific invariant that requires an exception.
- The same file points to the choice and table contracts at lines 120–134
  (SPEC-HAL-130/131, 201 and 187/188). For navigation, compare the `TabBar`
  selector at line 136 (SPEC-HAL-219) with `TabSwitcher` at line 147
  (SPEC-HAL-321), which chooses among mounted children.
- For menu dismissal, distinguish the `menu_bar` module's `DismissPolicy`
  from the type in `core::overlay_root`. See lines 139–141
  (SPEC-HAL-333 and SPEC-HAL-127). The tooltip and field references at
  lines 153–163 point to SPEC-HAL-226/226A, 238 and 329.

## Scope and evidence

This inventory covers the 87 public module declarations in
[src/widgets/mod.rs](../../src/widgets/mod.rs) at lines 17–109, once each.
The count is for modules. A module can expose several controls, a helper,
or a component used by another widget. For example, `Toolbar` and
`ToolbarGroup` share a module, while `OrderBookBody` is created by its owner.
The three crate-private modules `cell_editor_factory`, `composite_edit_host` and
`modal_frame` are excluded. `Plot` lives [outside
this module tree](../../src/plot/mod.rs).

The two Hello World lines point to the current View-based example. The
other source locations refer to the revision in the header. The inventory
and walkthroughs report implementation evidence (`none` / `implemented`)
unless the linked audit records a disagreement. The links identify source
locations for reading. They make no claim that every example was built or
run. The node-flow link leads to a test fixture. For full setup and
verification records, use the [examples index](examples-index.md).

[SPEC-HAL-309](../specs/SPEC-HAL-309-Documentation-System.md), lines 400–404,
sets the coverage rule (INV-309-0, binding / implemented). For the rules on retained updates, see
[SPEC-HAL-354](../specs/SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md)
at lines 687–694, including `StatusGrid` and `OrderBookBody`.
