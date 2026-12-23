//! Inert menu declarations shared by the HAL-222/HAL-223 menu family.
//!
//! Rows carry caller-assigned IDs and presentation data. The menu surface, not
//! these declarations, owns navigation, dismissal and qualified leaf activation.

use crate::core::icon::IconId;

/// Caller-assigned menu-row identifier.
///
/// This `u32` alias supplies no allocation or uniqueness validation. Keep IDs
/// unambiguous within the menu structures and bindings that consume them.
pub type MenuItemId = u32;

/// An authored action/navigation row or noninteractive separator.
///
/// The declaration owns no hover, focus, open state or executable callback.
/// A nonempty submenu is interpreted by the shared surface as a branch; branches
/// navigate without emitting their own ID. An empty submenu is unavailable.
#[derive(Clone)]
pub enum MenuItem {
    /// A labeled leaf command or declarative submenu branch.
    ActionRow {
        /// Caller-assigned identity used for qualified leaf emission or branch lookup.
        id: MenuItemId,

        /// Authored row caption; managed projection may supply an effective caption.
        label: String,

        /// Optional leading registry icon, independent of marks and disclosure gutters.
        icon: Option<IconId>,

        /// Optional display-only shortcut hint; this is not a key binding.
        shortcut: Option<String>,

        /// Authored unavailability gate; a disabled row cannot activate or open a branch.
        disabled: bool,

        /// None declares a leaf; nonempty children declare a branch, and empty children are unavailable.
        submenu: Option<Vec<MenuItem>>,
    },

    /// A noninteractive separator, skipped by highlight navigation.
    Separator,
}
