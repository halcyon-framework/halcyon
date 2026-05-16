# Showcase Expansion Plan

## Vision

The showcase is JC's portfolio piece — the thing he shows
to potential clients and employers. It must demonstrate the
full breadth and quality of Halcyon: every widget type, live
data, professional layout, smooth interactions.

## Current State

- **Dashboard**: 5 radial gauges (live), 7 sparklines (live),
  system status switches. Live at 79fps.
- **Configuration**: Eight GroupBox subsections. Text Input
  (TextField × 2, SpinBox, TextArea), Selection (Checkboxes,
  Switches, SegmentedControl), Range (Sliders × 2, RangeSlider),
  Buttons & Actions (Buttons × 3, ProgressBar × 2), Dropdowns &
  Pickers (ComboBox, DatePickerField, TimePicker,
  ColorPickerField), Radio & Tags (RadioGroup, TagInput),
  Indicators (LinearGauge × 2, BusyIndicator, Divider,
  SectionHeader), Sliders (Advanced) with value display.
- **Processes**: stub
- **Logs**: stub
- **Network**: stub
- **About**: stub

## Missing Widgets (not demonstrated anywhere)

TextBlock, SplitPane, EventLog, Toast,
TreeView (if available for direct use).

## Expansion Plan

### Phase 1: Configuration tab expansion — ✓ COMPLETE
All seven Phase 1 widgets are demonstrated in
`examples/showcase.rs::build_configuration`. See "Current State"
above.

### Phase 2: Processes tab
Simulated process list using Flex rows:
- Header row (PID, Name, CPU%, Mem, Status)
- 15-20 process rows with mock data
- Some with BusyIndicator spinners
- LinearGauge bars for CPU/memory per process
- "Kill Process" buttons
- SectionHeader for grouping

### Phase 3: Logs tab
Live log viewer:
- EventLog widget showing generated log entries
- Filter controls: ComboBox (log level), TextField (search)
- SectionHeader for sections
- SegmentedControl (All/Errors/Warnings)
- Live log generation from DataEngine

### Phase 4: Network tab
Network monitoring display:
- SplitPane: left = connection list, right = details
- LinearGauge bars for bandwidth
- Sparklines for traffic
- ProgressBar for connection health
- Dividers between sections

### Phase 5: About tab
Framework information:
- TextBlock with Halcyon description
- Version info, build info
- Feature list with checkmarks
- Widget count display
- Links / credits

### Phase 6: Polish
- Consistent GroupBox styling across all tabs
- SectionHeaders where appropriate
- Dividers between logical groups
- Professional spacing and alignment
