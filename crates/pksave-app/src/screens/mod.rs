//! The navigable screens, and the ones that work for every generation:
//! hex, history and the diagnostics table. Screens that edit fields live
//! with their generation, e.g. [`crate::gen1`].

pub mod diagnostics;
pub mod hex;
pub mod history;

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

impl Screen {
    pub fn label(self) -> &'static str {
        match self {
            Screen::Overview => "Overview",
            Screen::Trainer => "Trainer",
            Screen::Pokemon => "Pokémon",
            Screen::Items => "Items",
            Screen::Pokedex => "Pokédex",
            Screen::Flags => "Flags",
            Screen::Map => "Map",
            Screen::HallOfFame => "Hall of Fame",
            Screen::Hex => "Hex",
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
