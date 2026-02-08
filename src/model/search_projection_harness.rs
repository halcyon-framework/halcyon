//! Search projection harness for demos and tests.
//!
//! Mediates between search intent and projection output. Holds a master
//! option list and produces projections in response to text queries.
//! All text → meaning logic lives here, nowhere else.
//!
//! This is a deliberate harness — not a stopgap, not embedded widget logic.
//! When real data providers exist, they replace this harness without
//! touching ComboBox internals.

use crate::model::selection_resolver::OptionId;
use std::time::{Duration, Instant};

/// Match mode for filtering options against a query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode {
    /// Label must start with query (case-insensitive).
    Prefix,
    /// Label must contain query anywhere (case-insensitive).
    Substring,
}

impl Default for MatchMode {
    fn default() -> Self {
        MatchMode::Prefix
    }
}

/// Output of a search projection query.
pub struct ProjectionOutput {
    pub items: Vec<(OptionId, String)>,
    /// Per-item match range: (byte_offset, byte_len) parallel to items.
    /// Empty when query is empty (no highlighting needed).
    pub match_ranges: Vec<(usize, usize)>,
    pub highlight_hint: Option<OptionId>,
    pub min_visible_rows: usize,
    pub max_visible_rows: usize,
}

/// Search projection harness for demos and tests.
///
/// Pure object: no widget state, no side effects.
/// Receives a query string, produces a projection.
/// Reusable by combo_box_demo and future ComboBox tests.
pub struct SearchProjectionHarness {
    options: Vec<(OptionId, String)>,
    options_lower: Vec<String>,
    min_visible_rows: usize,
    max_visible_rows: usize,
}

impl SearchProjectionHarness {
    pub fn new(options: &[(OptionId, &str)]) -> Self {
        Self {
            options: options
                .iter()
                .map(|(id, label)| (*id, label.to_string()))
                .collect(),
            options_lower: options
                .iter()
                .map(|(_, label)| label.to_lowercase())
                .collect(),
            min_visible_rows: 0,
            max_visible_rows: 8,
        }
    }

    /// Produce a filtered projection from a query string.
    ///
    /// Empty query returns all items (no filter, no match ranges).
    /// Non-empty query filters by match_mode and returns per-item match ranges.
    /// Highlight hint is the first match.
    pub fn query(&self, text: &str, match_mode: MatchMode) -> ProjectionOutput {
        if text.is_empty() {
            return ProjectionOutput {
                items: self.options.clone(),
                match_ranges: Vec::new(),
                highlight_hint: None,
                min_visible_rows: self.min_visible_rows,
                max_visible_rows: self.max_visible_rows,
            };
        }

        let lower = text.to_lowercase();
        let query_byte_len = lower.len();
        let mut filtered = Vec::new();
        let mut match_ranges = Vec::new();

        for ((id, label), label_lower) in self.options.iter().zip(self.options_lower.iter()) {
            let offset = match match_mode {
                MatchMode::Prefix => {
                    if label_lower.starts_with(&lower) {
                        Some(0)
                    } else {
                        None
                    }
                }
                MatchMode::Substring => label_lower.find(&*lower),
            };
            if let Some(byte_offset) = offset {
                filtered.push((*id, label.clone()));
                match_ranges.push((byte_offset, query_byte_len));
            }
        }

        let highlight_hint = filtered.first().map(|(id, _)| *id);

        ProjectionOutput {
            items: filtered,
            match_ranges,
            highlight_hint,
            min_visible_rows: self.min_visible_rows,
            max_visible_rows: self.max_visible_rows,
        }
    }
}

// =============================================================================
// Debounced Search Harness
// =============================================================================

/// Internal state machine for debounced query lifecycle.
enum DebouncedState {
    /// No pending query.
    Idle,
    /// Query received, waiting for debounce window to expire.
    Debouncing {
        query: String,
        match_mode: MatchMode,
        submit_time: Instant,
    },
    /// Debounce expired, query executed, waiting for artificial delay.
    Delayed {
        result: ProjectionOutput,
        fire_time: Instant,
    },
    /// Result ready for immediate retrieval.
    Ready(ProjectionOutput),
}

/// Debounced search projection harness for async-style search demos and tests.
///
/// Wraps `SearchProjectionHarness` with configurable debounce and artificial delay.
/// All timing logic lives here — widgets remain synchronous.
///
/// Debounce semantics:
/// - First non-empty character fires immediately (no debounce on initial input)
/// - Subsequent input within debounce window resets the timer
/// - New input cancels any pending result
/// - Empty query fires immediately and resets first-character tracking
pub struct DebouncedSearchHarness {
    inner: SearchProjectionHarness,
    debounce: Duration,
    delay: Duration,
    state: DebouncedState,
    first_query_fired: bool,
}

impl DebouncedSearchHarness {
    pub fn new(options: &[(OptionId, &str)], debounce: Duration, delay: Duration) -> Self {
        Self {
            inner: SearchProjectionHarness::new(options),
            debounce,
            delay,
            state: DebouncedState::Idle,
            first_query_fired: false,
        }
    }

    /// Submit a new query. Cancels any in-flight request.
    ///
    /// First non-empty character fires immediately (no debounce).
    /// Empty query fires immediately and resets first-character tracking.
    /// Subsequent non-empty input enters debounce window.
    pub fn submit(&mut self, query: String, match_mode: MatchMode) {
        if query.is_empty() {
            // Empty query: fire immediately, reset for next typing session
            let result = self.inner.query(&query, match_mode);
            self.state = DebouncedState::Ready(result);
            self.first_query_fired = false;
            return;
        }

        if !self.first_query_fired {
            // First non-empty character: fire immediately (no debounce)
            self.first_query_fired = true;
            let result = self.inner.query(&query, match_mode);
            if self.delay.is_zero() {
                self.state = DebouncedState::Ready(result);
            } else {
                self.state = DebouncedState::Delayed {
                    result,
                    fire_time: Instant::now(),
                };
            }
        } else {
            // Subsequent input: enter debounce window (cancels any prior pending)
            self.state = DebouncedState::Debouncing {
                query,
                match_mode,
                submit_time: Instant::now(),
            };
        }
    }

    /// Poll for results. Returns Some when results are ready.
    ///
    /// Call this every frame while `is_loading()` returns true.
    pub fn poll(&mut self) -> Option<ProjectionOutput> {
        // Check whether current state should transition
        let ready = match &self.state {
            DebouncedState::Idle => return None,
            DebouncedState::Ready(_) => true,
            DebouncedState::Debouncing { submit_time, .. } => {
                submit_time.elapsed() >= self.debounce
            }
            DebouncedState::Delayed { fire_time, .. } => fire_time.elapsed() >= self.delay,
        };

        if !ready {
            return None;
        }

        match std::mem::replace(&mut self.state, DebouncedState::Idle) {
            DebouncedState::Ready(result) => Some(result),
            DebouncedState::Debouncing {
                query, match_mode, ..
            } => {
                let result = self.inner.query(&query, match_mode);
                if self.delay.is_zero() {
                    Some(result)
                } else {
                    self.state = DebouncedState::Delayed {
                        result,
                        fire_time: Instant::now(),
                    };
                    None
                }
            }
            DebouncedState::Delayed { result, .. } => Some(result),
            DebouncedState::Idle => unreachable!(),
        }
    }

    /// Whether a query is pending (debouncing or delayed).
    pub fn is_loading(&self) -> bool {
        !matches!(self.state, DebouncedState::Idle)
    }

    /// Cancel any pending query and reset to idle.
    pub fn cancel(&mut self) {
        self.state = DebouncedState::Idle;
    }

    /// Reset to initial state (clears pending queries and first-character tracking).
    pub fn reset(&mut self) {
        self.state = DebouncedState::Idle;
        self.first_query_fired = false;
    }
}
