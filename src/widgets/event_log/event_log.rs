//! Composition facade for the real ListView, entry source and detail child.
//!
//! SPEC-HAL-313 retains generic expansion ownership. This facade configures
//! columns, a painter and a TextBlock factory, then may transfer the ListView.

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::text_selection::TextSelectionPolicy,
    model::tabular::row_expansion::{ExpandedHeightPolicy, ExpansionPolicy},
    widgets::{
        list_view::{ListView, ListViewBody, ListViewFooter},
        tabular_view::{
            column::{Column, ColumnScrollDomain},
            data_adapter::DataSource,
            row::RowId,
        },
        text_block::TextBlock,
    },
};

use super::{
    data_source::{EventLogDataSource, SharedEventLogSource, TimestampFormatter},
    severity_painter::EventLogCellPainter,
    types::EventLogEntry,
};

// Stored configuration is distinct from options applied to the real ListView.

/// Stored interaction-policy value in [`EventLogConfig`].
///
/// The current facade stores this value without applying it to the inner ListView.
/// Selecting a variant does not itself change input, selection, filtering or actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventLogPolicy {
    /// Stored display-only request; does not currently disable ListView interaction.
    DisplayOnly,

    /// Default stored policy value; does not configure ListView input by itself.
    Selectable,

    /// Stored interactive request; does not install filters, actions or acknowledgement UI.
    Interactive,
}

impl Default for EventLogPolicy {
    /// Returns the stored [`Self::Selectable`] value.
    fn default() -> Self {
        EventLogPolicy::Selectable
    }
}

// Existing column widths; only severity receives an explicit pinned domain.
const SEVERITY_COLUMN_WIDTH: f32 = 24.0;
const TIMESTAMP_COLUMN_WIDTH: f32 = 110.0;
const SOURCE_COLUMN_WIDTH: f32 = 120.0;
const MESSAGE_COLUMN_WIDTH: f32 = 400.0;

/// Stored facade configuration with a limited set of constructor-applied options.
///
/// Construction applies source-column visibility, the timestamp formatter and
/// expansion policy. Policy, row height, font size, capacity and detail-panel height
/// are retained without corresponding application/enforcement. The returned
/// [`EventLog::config`] remains this original value, not live ListView settings.
pub struct EventLogConfig {
    /// Stored policy, default Selectable; currently not applied to ListView input.
    pub policy: EventLogPolicy,

    /// Stored raw row-height value, default 24.0; currently not applied to ListView geometry.
    pub row_height: f32,

    /// Stored raw font-size value, default 13.0; currently not applied to ListView or detail text.
    pub font_size: f32,

    /// Initial source-column visibility, default true; applied at construction.
    pub show_source_column: bool,

    /// Optional shared display/copy formatter; `None` uses the default UTC time-of-day formatter.
    pub timestamp_formatter: Option<TimestampFormatter>,

    /// Stored entry-capacity value, default 10,000; does not bound the current Vec storage.
    pub capacity: usize,

    /// Generic substrate expansion policy, default SingleExpand; applied at construction.
    pub expansion_policy: ExpansionPolicy,

    /// Stored raw detail-height value, default 160.0; current expansion instead uses Natural height.
    pub detail_panel_height: f32,
}

impl Default for EventLogConfig {
    /// Creates the documented stored defaults, including visible Source, SingleExpand and detail height 160.0.
    fn default() -> Self {
        Self {
            policy:              EventLogPolicy::default(),
            row_height:          24.0,
            font_size:           13.0,
            show_source_column:  true,
            timestamp_formatter: None,
            capacity:            10_000,
            expansion_policy:    ExpansionPolicy::SingleExpand,
            detail_panel_height: 160.0,
        }
    }
}

// The facade retains source access after transferring its single ListView.

/// Composition facade over a real ListView and shared structured-entry source.
///
/// Configures severity/time/source/message columns, a read-only severity painter
/// and generic substrate expansion with a real selectable TextBlock child. It is
/// not a separate Widget or input router. [`take_list_view`](Self::take_list_view)
/// transfers the ListView once; entry push/clear and structured formatting remain
/// usable through the facade's retained source afterward.
pub struct EventLog {
    // Taking the ListView does not remove shared entry/copy access from this facade.
    list_view:        Option<ListView<SharedEventLogSource>>,
    source:           Rc<RefCell<EventLogDataSource>>,
    config:           EventLogConfig,
    source_column_id: crate::widgets::tabular_view::column::ColumnId,
}

impl EventLog {
    /// Builds the real ListView/source/adapter/painter composition from `config`.
    ///
    /// Creates widths 24/110/120/400 for severity/time/source/message, with only severity
    /// explicitly pinned left and Message flexible. Applies source visibility, timestamp
    /// formatter and expansion policy; the other stored config fields are not applied.
    ///
    /// Generic expansion uses Natural height and a size-13, selection-enabled TextBlock:
    /// detail when `Some`, otherwise message, or empty text for an absent row. The
    /// substrate owns expansion membership, intent and mounted child lifecycle.
    pub fn new(config: EventLogConfig) -> Self {
        // Build inner data source.
        let inner = if let Some(ref fmt) = config.timestamp_formatter {
            EventLogDataSource::new().with_timestamp_formatter(fmt.clone())
        } else {
            EventLogDataSource::new()
        };
        let source = Rc::new(RefCell::new(inner));

        // Build shared wrapper for ListView.
        let shared = SharedEventLogSource::new(source.clone());
        let mut list_view = ListView::new(shared);

        // Create columns.
        let sev_col = Column::new(SEVERITY_COLUMN_WIDTH)
            .with_min_width(SEVERITY_COLUMN_WIDTH)
            .with_max_width(SEVERITY_COLUMN_WIDTH)
            .with_scroll_domain(ColumnScrollDomain::PinnedLeft)
            .with_resizable(false)
            .with_reorderable(false);
        let severity_id = list_view.add_column_raw("", sev_col);

        let ts_col = Column::new(TIMESTAMP_COLUMN_WIDTH).with_reorderable(false);
        let timestamp_id = list_view.add_column_raw("Time", ts_col);

        let source_col = Column::new(SOURCE_COLUMN_WIDTH).with_visible(config.show_source_column);
        let source_id = list_view.add_column_raw("Source", source_col);

        let msg_col = Column::new(MESSAGE_COLUMN_WIDTH).with_flex(1.0);
        let message_id = list_view.add_column_raw("Message", msg_col);

        // Register column mapping on the data source.
        source.borrow_mut().set_columns(severity_id, timestamp_id, source_id, message_id);

        // Configure cell decoration without acquiring generic expansion state.
        let painter = EventLogCellPainter::new(severity_id, timestamp_id, source_id, message_id, source.clone());
        list_view.set_cell_painter(Box::new(painter));

        // SPEC-HAL-313: Configure expansion from EventLogConfig.
        list_view.set_expansion_policy(config.expansion_policy);
        list_view.set_expanded_height_policy(ExpandedHeightPolicy::Natural);

        // HAL313: the mounted TextBlock owns detail text and character selection;
        // the factory supplies a widget, not a second expansion controller.
        let factory_source = source.clone();
        list_view.set_row_widget_factory(move |row_id: RowId| {
            let text = {
                let ds = factory_source.borrow();
                ds.get(row_id)
                    .map(|e| e.detail.as_deref().unwrap_or(&e.message).to_string())
                    .unwrap_or_default()
            };

            Box::new(TextBlock::new(text).with_size(13.0).with_selection_policy(TextSelectionPolicy::Enabled))
        });

        Self {
            list_view: Some(list_view),
            source,
            config,
            source_column_id: source_id,
        }
    }

    fn lv(&self) -> &ListView<SharedEventLogSource> {
        self.list_view.as_ref().expect("ListView already taken")
    }

    fn lv_mut(&mut self) -> &mut ListView<SharedEventLogSource> {
        self.list_view.as_mut().expect("ListView already taken")
    }

    // Entry operations retain shared source ownership independently of ListView transfer.

    /// Appends an entry through the shared source and queues its invalidation.
    ///
    /// Remains usable after ListView transfer; does not directly mount, wake or invalidate a tree.
    pub fn push(&self, entry: EventLogEntry) {
        self.source.borrow_mut().push(entry);
    }

    /// Clears shared entries and queues source-order replacement.
    ///
    /// Remains usable after ListView transfer and preserves the source's earlier pending events.
    pub fn clear(&self) {
        self.source.borrow_mut().clear();
    }

    /// Borrows the original stored configuration, not current mutable ListView settings.
    pub fn config(&self) -> &EventLogConfig {
        &self.config
    }

    /// Borrows the retained ListView before ownership transfer.
    ///
    /// # Panics
    ///
    /// Panics after [`Self::take_list_view`] has removed it.
    pub fn list_view(&self) -> &ListView<SharedEventLogSource> {
        self.lv()
    }

    /// Mutably borrows the retained ListView before ownership transfer.
    ///
    /// # Panics
    ///
    /// Panics after [`Self::take_list_view`] has removed it.
    pub fn list_view_mut(&mut self) -> &mut ListView<SharedEventLogSource> {
        self.lv_mut()
    }

    /// Transfers the ListView once for ordinary widget-tree composition.
    ///
    /// After transfer, list access, body/footer construction and source-visibility
    /// mutation panic. [`push`](Self::push), [`clear`](Self::clear) and
    /// [`format_rows_for_copy`](Self::format_rows_for_copy) still use the shared source.
    ///
    /// # Panics
    ///
    /// Panics if the ListView has already been taken.
    pub fn take_list_view(&mut self) -> ListView<SharedEventLogSource> {
        self.list_view.take().expect("ListView already taken")
    }

    /// Returns a real ListView body part without mounting it.
    ///
    /// # Panics
    ///
    /// Panics after [`Self::take_list_view`] has removed the ListView.
    pub fn create_body_widget(&self) -> ListViewBody<SharedEventLogSource> {
        self.lv().create_body_widget()
    }

    /// Returns a real ListView footer part without mounting it.
    ///
    /// # Panics
    ///
    /// Panics after [`Self::take_list_view`] has removed the ListView, or if a footer
    /// has already been created for that ListView.
    pub fn create_footer_widget(&mut self) -> ListViewFooter<SharedEventLogSource> {
        self.lv_mut().create_footer_widget()
    }

    /// Changes the retained Source column's visibility without rewriting stored config.
    ///
    /// # Panics
    ///
    /// Panics after [`Self::take_list_view`] has removed the ListView.
    pub fn set_source_visible(&mut self, visible: bool) {
        let col_id = self.source_column_id;
        self.lv_mut().set_column_visible(col_id, visible);
    }

    /// Formats selected row IDs in source insertion order as plain structured text.
    ///
    /// Deduplicates requested IDs, ignores missing rows and emits
    /// `[timestamp] [trimmed LEVEL] [source] message`, joining records with a newline.
    /// Always includes source text even if its column is hidden. Order follows the
    /// source, not the caller's selection order or an external sorted/filtered view.
    ///
    /// Uses the configured shared formatter; writes no clipboard and installs no input
    /// handler. Remains usable after [`Self::take_list_view`].
    pub fn format_rows_for_copy(&self, selected_row_ids: &[crate::widgets::tabular_view::row::RowId]) -> String {
        let source = self.source.borrow();
        let fmt = source.timestamp_formatter().clone();
        let row_ids = source.row_ids();

        // Match against insertion order; external sorted/filtered view order is separate.
        let selected_set: std::collections::HashSet<_> = selected_row_ids.iter().copied().collect();
        let mut lines: Vec<String> = Vec::new();

        for &rid in row_ids {
            if selected_set.contains(&rid) {
                if let Some(entry) = source.get(rid) {
                    let ts = fmt(entry.timestamp_ms);
                    let line = format!("[{}] [{}] [{}] {}", ts, entry.level.tag().trim(), entry.source, entry.message,);
                    lines.push(line);
                }
            }
        }

        lines.join("\n")
    }
}
