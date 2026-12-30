//! Editing Gen 1 (Red/Blue/Yellow) saves: the field screens and the
//! Gen 1 answers to [`GameEditor`]. Each screen is a free `ui` function
//! over `(&mut egui::Ui, &mut Gen1Doc, &mut <screen state>)`.

mod flags;
mod hof;
mod items;
mod map;
mod overview;
mod pokedex;
mod quick;
mod regions;
mod spans;
mod storage;
mod trainer;
mod widgets;

use pksave::gen1::detect::detect_variant;
use pksave::gen1::offsets;
use pksave::gen1::save::{GameVariant, SaveFile};
use pksave::{AnySave, Diagnostic, LoadError, SaveGame};

use crate::editor::{GameEditor, QuickAction};
use crate::history::spans::FieldSpan;
use crate::screens::hex::Region;
use crate::screens::Screen;

const SCREENS: [Screen; 10] = [
    Screen::Overview,
    Screen::Pokemon,
    Screen::Items,
    Screen::Pokedex,
    Screen::Trainer,
    Screen::Map,
    Screen::Flags,
    Screen::HallOfFame,
    Screen::History,
    Screen::Hex,
];

/// The save as the Gen 1 screens see it.
pub struct Gen1Doc {
    pub save: SaveFile,
    pub variant: GameVariant,
    touched: bool,
}

impl Gen1Doc {
    fn new(save: SaveFile, variant: GameVariant) -> Gen1Doc {
        Gen1Doc {
            save,
            variant,
            touched: false,
        }
    }

    /// Record that a screen edited the save; the shell picks this up at
    /// the end of the frame.
    pub fn touch(&mut self) {
        self.touched = true;
    }
}

/// Per-screen UI state (selection, filters). Starts fresh with every
/// opened file.
#[derive(Default)]
struct ScreenState {
    storage: storage::StorageState,
    items: items::ItemsState,
    pokedex: pokedex::PokedexState,
    flags: flags::FlagsState,
    map: map::MapState,
    hof: hof::HofState,
}

/// The Gen 1 editor.
pub struct Gen1Editor {
    pub doc: Gen1Doc,
    state: ScreenState,
}

impl Gen1Editor {
    pub fn open(save: SaveFile) -> Gen1Editor {
        let variant = detect_variant(&save);
        Gen1Editor {
            doc: Gen1Doc::new(save, variant),
            state: ScreenState::default(),
        }
    }

    pub fn new_empty(variant: GameVariant) -> Gen1Editor {
        Gen1Editor {
            doc: Gen1Doc::new(SaveFile::new_empty(variant), variant),
            state: ScreenState::default(),
        }
    }
}

impl GameEditor for Gen1Editor {
    fn save(&self) -> &dyn SaveGame {
        &self.doc.save
    }

    fn save_mut(&mut self) -> &mut dyn SaveGame {
        &mut self.doc.save
    }

    fn replace_save(&mut self, bytes: Vec<u8>) -> Result<(), LoadError> {
        self.doc.save = SaveFile::from_bytes(bytes)?;
        Ok(())
    }

    fn checkpoint(&self) -> AnySave {
        AnySave::Gen1(self.doc.save.clone())
    }

    fn rewind(&mut self, checkpoint: AnySave) {
        if let AnySave::Gen1(save) = checkpoint {
            self.doc.save = save;
        }
    }

    fn quick_actions(&self) -> &'static [QuickAction] {
        &quick::ACTIONS
    }

    fn run_quick_action(&mut self, index: usize) {
        quick::run(&mut self.doc, index);
    }

    fn take_touched(&mut self) -> bool {
        std::mem::take(&mut self.doc.touched)
    }

    fn screens(&self) -> &'static [Screen] {
        &SCREENS
    }

    fn ui(&mut self, ui: &mut egui::Ui, screen: Screen, diagnostics: &[Diagnostic]) {
        let Gen1Editor { doc, state } = self;
        match screen {
            Screen::Overview => overview::ui(ui, doc),
            Screen::Trainer => trainer::ui(ui, doc),
            Screen::Pokemon => storage::ui(ui, doc, &mut state.storage, diagnostics),
            Screen::Items => items::ui(ui, doc, &mut state.items),
            Screen::Pokedex => pokedex::ui(ui, doc, &mut state.pokedex),
            Screen::Flags => flags::ui(ui, doc, &mut state.flags),
            Screen::Map => map::ui(ui, doc, &mut state.map),
            Screen::HallOfFame => hof::ui(ui, doc, &mut state.hof),
            // Drawn by the shell.
            Screen::Hex | Screen::History => {}
        }
    }

    fn variant_selector(&mut self, ui: &mut egui::Ui) {
        ui.label("Variant:");
        let hover = "Label only — the save layout is identical";
        for (variant, label) in [
            (GameVariant::RedBlue, "Red/Blue"),
            (GameVariant::Yellow, "Yellow"),
        ] {
            ui.selectable_value(&mut self.doc.variant, variant, label)
                .on_hover_text(hover);
        }
    }

    fn screen_for(&self, diag: &Diagnostic) -> Screen {
        screen_for_diagnostic(diag)
    }

    fn field_spans(&self) -> &'static [FieldSpan] {
        spans::table()
    }

    fn region_of(&self, offset: usize) -> Region {
        regions::region_of(offset)
    }

    fn region_name(&self, region: Region) -> &'static str {
        regions::region_name(region)
    }

    fn repair_hint(&self) -> &'static str {
        "Recompute and store all 15 checksums (also unpinning any \
         hand-edited checksum bytes), repairing a file that was \
         already corrupt on load"
    }
}

fn screen_for_diagnostic(diag: &Diagnostic) -> Screen {
    let span_start = diag.span.as_ref().map(|s| s.start);
    match diag.code {
        c if c.starts_with("W-CHECKSUM") || c == "I-CHECKSUM-PINNED" => Screen::Hex,
        c if c.starts_with("W-ITEMS") => Screen::Items,
        "W-PARTY-COUNT" | "W-PARTY-SENTINEL" | "W-LEVEL-RANGE" | "W-LEVEL-EXP-MISMATCH" => {
            Screen::Pokemon
        }
        "W-SPECIES-INVALID" => {
            // Party slot, daycare mon or box slot: route by span.
            match span_start {
                Some(at) if (offsets::PARTY..offsets::PARTY + offsets::PARTY_LEN).contains(&at) => {
                    Screen::Pokemon
                }
                _ => Screen::Overview,
            }
        }
        c if c.starts_with("W-BOX") => Screen::Pokemon,
        "W-BCD-MONEY" | "W-BCD-COINS" => Screen::Trainer,
        "W-TEXT-UNTERMINATED" => match span_start {
            Some(at) if at >= offsets::PARTY => Screen::Pokemon,
            _ => Screen::Trainer,
        },
        "W-DEX-RANGE" => Screen::Pokedex,
        "W-MAP-UNKNOWN" => Screen::Map,
        _ => Screen::Overview,
    }
}

#[cfg(test)]
impl Gen1Doc {
    /// A blank document for screen tests.
    fn new_empty(variant: GameVariant) -> Gen1Doc {
        Gen1Doc::new(SaveFile::new_empty(variant), variant)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_route_to_screens() {
        let zeroed = SaveFile::from_bytes(vec![0u8; 0x8000]).expect("valid length");
        let diags = zeroed.diagnostics();
        assert!(!diags.is_empty());
        for d in &diags {
            // Every diagnostic maps to some screen without panicking.
            let _ = screen_for_diagnostic(d);
        }
        let checksum = diags
            .iter()
            .find(|d| d.code.starts_with("W-CHECKSUM"))
            .expect("zeroed save has checksum warnings");
        assert_eq!(screen_for_diagnostic(checksum), Screen::Hex);
    }

    #[test]
    fn a_screen_edit_is_reported_once() {
        let mut editor = Gen1Editor::new_empty(GameVariant::RedBlue);
        assert!(!editor.take_touched());
        editor.doc.touch();
        assert!(editor.take_touched());
        assert!(!editor.take_touched());
    }

    #[test]
    fn replacing_the_save_keeps_the_chosen_variant() {
        let mut editor = Gen1Editor::new_empty(GameVariant::Yellow);
        let red = SaveFile::new_empty(GameVariant::RedBlue).to_bytes();
        editor.replace_save(red.clone()).expect("valid length");
        assert_eq!(editor.save().as_bytes(), red);
        assert_eq!(editor.doc.variant, GameVariant::Yellow);
    }
}
