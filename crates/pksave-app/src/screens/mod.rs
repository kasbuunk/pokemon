//! The navigable screens, and the ones that work for every generation:
//! hex, history and the diagnostics table. Screens that edit fields live
//! with their generation, e.g. [`crate::gen1`].

pub mod diagnostics;
pub mod hex;
pub mod history;
pub mod overview;

/// Every screen any generation has. Which ones a save offers, and in
/// what order, is up to [`GameEditor::screens`](crate::editor::GameEditor::screens).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Overview,
    Trainer,
    Pokemon,
    Items,
    Pokedex,
    Flags,
    Map,
    HallOfFame,
    Hex,
    History,
}

/// How the sidebar groups the screens. Shared by all generations, so the
/// app keeps the same shape whichever game is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenGroup {
    /// The overview, above the named groups.
    Top,
    Collection,
    Adventure,
    File,
}

impl ScreenGroup {
    /// Heading in the sidebar; `None` for the ungrouped top.
    pub fn label(self) -> Option<&'static str> {
        match self {
            ScreenGroup::Top => None,
            ScreenGroup::Collection => Some("Collection"),
            ScreenGroup::Adventure => Some("Adventure"),
            ScreenGroup::File => Some("Save file"),
        }
    }
}

impl Screen {
    pub fn group(self) -> ScreenGroup {
        match self {
            Screen::Overview => ScreenGroup::Top,
            Screen::Pokemon | Screen::Items | Screen::Pokedex => ScreenGroup::Collection,
            Screen::Trainer | Screen::Map | Screen::Flags | Screen::HallOfFame => {
                ScreenGroup::Adventure
            }
            Screen::History | Screen::Hex => ScreenGroup::File,
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Screen::Overview => "🏠",
            Screen::Trainer => "👤",
            Screen::Pokemon => "★",
            Screen::Items => "🎒",
            Screen::Pokedex => "📖",
            Screen::Flags => "⚑",
            Screen::Map => "🗺",
            Screen::HallOfFame => "🏆",
            Screen::Hex => "🔧",
            Screen::History => "🕘",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Screen::Overview => "Overview",
            Screen::Trainer => "Trainer",
            Screen::Pokemon => "Pokémon",
            Screen::Items => "Items",
            Screen::Pokedex => "Pokédex",
            Screen::Flags => "Events",
            Screen::Map => "Map",
            Screen::HallOfFame => "Hall of Fame",
            Screen::Hex => "Hex editor",
            Screen::History => "History",
        }
    }
}

/// UI state of the generation-independent screens. Reset when a new file
/// is loaded.
#[derive(Default)]
pub struct ScreenState {
    pub hex: hex::HexState,
    pub history: history::HistoryState,
}
