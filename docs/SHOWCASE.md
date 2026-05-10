# Showcase Expansion Plan

## Vision

The showcase is JC's portfolio piece — the thing he shows
to potential clients and employers. It must demonstrate the
full breadth and quality of Halcyon: every widget type, live
data, professional layout, smooth interactions.

## Current State

- **Dashboard**: 5 radial gauges (live), 7 sparklines (live),
  system status switches. Live at 79fps.
- **Configuration**: TextField, TextArea, SpinBox, Checkboxes,
  Switches, SegmentedControl, Sliders, RangeSlider, Buttons,
  ProgressBar.
- **Processes**: stub
- **Logs**: stub
- **Network**: stub
- **About**: stub

## Missing Widgets (not demonstrated anywhere)

ComboBox, DatePickerField, ColorPickerField, TimePicker,
RadioGroup, LinearGauge, BusyIndicator, Divider,
SectionHeader, TextBlock, SplitPane, EventLog, TagInput,
Toast, TreeView (if available for direct use).

## Expansion Plan

### Phase 1: Configuration tab expansion
Add the missing input widgets to Configuration:
- ComboBox (with real options)
- DatePickerField
- ColorPickerField
- TimePicker
- RadioGroup
- TagInput (if available)
- Slider with show_value + value side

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
