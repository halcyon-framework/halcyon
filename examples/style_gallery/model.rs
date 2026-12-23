//! Independent application values; no widget, input or transport authority.

/// The finite registry of independently authored, simultaneously retained visual recipes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Family {
    Classic,
    Soft,
    Web,
    Instrument,
    Windows31,
    Windows95,
    Windows98,
    WindowsNt4,
    Windows2000,
    WindowsXp,
    WindowsVista,
    Windows7,
    Windows8,
    Windows10,
    Windows11,
    Warp,
    OpenLook,
    Cde,
    Athena,
    Motif,
    Gtk2,
    Gtk3,
    Libadwaita,
    Leopard,
    SnowLeopard,
    BigSur,
    ModernMac,
}

/// Application-owned scalar arithmetic, independent of its painted recipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScalarMode {
    Absolute,
    Relative,
    Stepped,
    Rotary,
}

impl Family {
    pub const ALL: [Self; 27] = [
        Self::Classic,
        Self::Soft,
        Self::Web,
        Self::Instrument,
        Self::Windows31,
        Self::Windows95,
        Self::Windows98,
        Self::WindowsNt4,
        Self::Windows2000,
        Self::WindowsXp,
        Self::WindowsVista,
        Self::Windows7,
        Self::Windows8,
        Self::Windows10,
        Self::Windows11,
        Self::Warp,
        Self::OpenLook,
        Self::Cde,
        Self::Athena,
        Self::Motif,
        Self::Gtk2,
        Self::Gtk3,
        Self::Libadwaita,
        Self::Leopard,
        Self::SnowLeopard,
        Self::BigSur,
        Self::ModernMac,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Classic => "1",
            Self::Soft => "2",
            Self::Web => "3",
            Self::Instrument => "4",
            Self::Windows31 => "5",
            Self::Windows95 => "6",
            Self::Windows98 => "7",
            Self::WindowsNt4 => "8",
            Self::Windows2000 => "9",
            Self::WindowsXp => "10",
            Self::WindowsVista => "11",
            Self::Windows7 => "12",
            Self::Windows8 => "13",
            Self::Windows10 => "14",
            Self::Windows11 => "15",
            Self::Warp => "16",
            Self::OpenLook => "17",
            Self::Cde => "18",
            Self::Athena => "19",
            Self::Motif => "20",
            Self::Gtk2 => "21",
            Self::Gtk3 => "22",
            Self::Libadwaita => "23",
            Self::Leopard => "24",
            Self::SnowLeopard => "25",
            Self::BigSur => "26",
            Self::ModernMac => "27",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::Classic => "Raised faces / compact precision",
            Self::Soft => "Capsules / relaxed direct control",
            Self::Web => "Cards / clear selected choices",
            Self::Instrument => "Rotary / rocker / level display",
            Self::Windows31 => "Square frames / bold relief",
            Self::Windows95 => "Compact bevels / grey desktop",
            Self::Windows98 => "Classic relief / brighter highlights",
            Self::WindowsNt4 => "Classic relief / workstation tones",
            Self::Windows2000 => "Classic relief / quieter contrast",
            Self::WindowsXp => "Blue shells / green indicators",
            Self::WindowsVista => "Glazed faces / blue light",
            Self::Windows7 => "Shared glaze / lighter highlights",
            Self::Windows8 => "Flat tiles / square geometry",
            Self::Windows10 => "Flat outlines / clean tracks",
            Self::Windows11 => "Rounded plates / quiet depth",
            Self::Warp => "Rocker switches / ridged grips",
            Self::OpenLook => "Oblong buttons / broad thumbs",
            Self::Cde => "Stone relief / framed choices",
            Self::Athena => "Black outlines / simple blocks",
            Self::Motif => "Deep bevels / compact choices",
            Self::Gtk2 => "Shaped gradients / blue marks",
            Self::Gtk3 => "Rounded bevels / open spacing",
            Self::Libadwaita => "Pill switches / generous forms",
            Self::Leopard => "Glossy capsules / silver grooves",
            Self::SnowLeopard => "Shared gloss / lighter highlights",
            Self::BigSur => "Soft plates / large rounding",
            Self::ModernMac => "Quiet plates / compact accents",
        }
    }

    pub fn scalar_mode(self) -> ScalarMode {
        match self {
            Self::Soft => ScalarMode::Relative,
            Self::Web => ScalarMode::Stepped,
            Self::Instrument => ScalarMode::Rotary,
            _ => ScalarMode::Absolute,
        }
    }

    pub fn historical(self) -> bool {
        !matches!(self, Self::Classic | Self::Soft | Self::Web | Self::Instrument)
    }

    pub fn initial(self) -> Values {
        let (level, on, choice) = match self {
            Self::Classic => (24.0, true, 0),
            Self::Soft => (58.0, false, 1),
            Self::Web => (70.0, true, 2),
            Self::Instrument => (42.0, true, 1),
            _ => (50.0, true, 1),
        };

        Values {
            count: 0,
            on,
            level,
            choice,
            controls_enabled: true,
        }
    }
}

/// Copy-only retained presentation inputs, distinct from framework interaction facts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Values {
    /// Completed ordinary action activations.
    pub count: u64,

    /// Immediately applied local on/off value.
    pub on: bool,

    /// Committed level, in the inclusive logical range 0..100.
    pub level: f32,

    /// Index into the three visible named profiles.
    pub choice: u8,

    /// Desired availability, published by the ordinary framework request owner.
    pub controls_enabled: bool,
}

/// Small fixed commands delivered through each family's own LocalCommands receiver.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Intent {
    Activate,
    Toggle,
    Level(f32),
    Choose(u8),
    Availability,
}

/// One family's model and bounded failure indication; editing uses its own value slot.
pub(super) struct Model {
    pub values:  Values,
    pub note:    String,
    pub failure: Option<&'static str>,
}

impl Model {
    pub fn new(family: Family) -> Self {
        Self {
            values:  family.initial(),
            note:    format!("Note {}", family.title()),
            failure: None,
        }
    }

    /// Applies a delivered command once. Refusal leaves its domain value unchanged.
    pub fn apply(&mut self, intent: Intent) -> Result<(), &'static str> {
        match intent {
            Intent::Activate => {
                let Some(count) = self.values.count.checked_add(1) else {
                    return Err("Action count limit reached");
                };

                self.values.count = count;
            }
            Intent::Toggle => self.values.on = !self.values.on,
            Intent::Level(value) => {
                if !value.is_finite() || !(0.0..=100.0).contains(&value) {
                    return Err("Level must be between 0 and 100");
                }

                self.values.level = value;
            }
            Intent::Choose(index) => {
                if index >= 3 {
                    return Err("Unknown profile");
                }

                self.values.choice = index;
            }
            Intent::Availability => self.values.controls_enabled = !self.values.controls_enabled,
        }

        Ok(())
    }
}

pub(super) const PROFILES: [&str; 3] = ["Quiet", "Studio", "Boost"];
