// RFC-HAL-226: Tooltip Payload Model
// Plain data — no callbacks, no behavior, no timers.

/// Tooltip content payload.
/// Plain data only — no callbacks, no behavior (INV-226-A1).
#[derive(Debug, Clone)]
pub enum TooltipPayload {
    /// Plain text tooltip.
    Text(String),
}
