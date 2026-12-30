//! Editing Gen 2 (Gold/Silver/Crystal) saves: the field screens and the
//! Gen 2 answers to [`GameEditor`].

mod flags;
mod hof;
mod items;
mod map;
mod overview;
mod pokedex;
mod quick;
mod spans;
mod storage;
mod trainer;
mod widgets;

use pksave::gen2::save::{SaveFile, Version};
use pksave::{AnySave, Diagnostic, LoadError, SaveGame};

use crate::editor::{GameEditor, QuickAction};
use crate::history::spans::FieldSpan;
use crate::screens::hex::Region;
use crate::screens::Screen;

/// The screens of a Gen 2 save, in sidebar order.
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

/// The save being edited, as the Gen 2 screens see it.
pub struct Gen2Doc {
    pub save: SaveFile,
    touched: bool,
}

impl Gen2Doc {
    fn new(save: SaveFile) -> Gen2Doc {
        Gen2Doc {
            save,
            touched: false,
        }
    }

    /// Record that a screen changed the save.
    pub fn touch(&mut self) {
        self.touched = true;
    }
}

/// UI state of the Gen 2 screens.
#[derive(Default)]
struct ScreenState {
    storage: crate::storage::StorageState,
    items: items::ItemsState,
    pokedex: pokedex::PokedexState,
    flags: flags::FlagsState,
    map: map::MapState,
    hof: hof::HofState,
}

/// A Gen 2 save with its screens.
pub struct Gen2Editor {
    pub doc: Gen2Doc,
    state: ScreenState,
}

impl Gen2Editor {
    pub fn open(save: SaveFile) -> Gen2Editor {
        Gen2Editor {
            doc: Gen2Doc::new(save),
            state: ScreenState::default(),
        }
    }

    pub fn new_empty(version: Version) -> Gen2Editor {
        Gen2Editor::open(SaveFile::new_empty(version))
    }
}

impl GameEditor for Gen2Editor {
    fn save(&self) -> &dyn SaveGame {
        &self.doc.save
    }

    fn save_mut(&mut self) -> &mut dyn SaveGame {
        &mut self.doc.save
    }

    fn replace_save(&mut self, bytes: Vec<u8>) -> Result<(), LoadError> {
        self.doc.save = SaveFile::from_bytes(bytes, self.doc.save.version())?;
        Ok(())
    }

    fn checkpoint(&self) -> AnySave {
        AnySave::Gen2(self.doc.save.clone())
    }

    fn rewind(&mut self, checkpoint: AnySave) {
        if let AnySave::Gen2(save) = checkpoint {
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
        let Gen2Editor { doc, state } = self;
        match screen {
            Screen::Overview => overview::ui(ui, doc),
            Screen::Trainer => trainer::ui(ui, doc),
            Screen::Pokemon => crate::storage::ui(ui, doc, &mut state.storage, diagnostics),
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
        // The file itself tells Gold/Silver and Crystal apart.
        ui.label(match self.doc.save.version() {
            Version::GoldSilver => "Gold/Silver",
            Version::Crystal => "Crystal",
        });
    }

    fn screen_for(&self, diag: &Diagnostic) -> Screen {
        screen_for_diagnostic(diag)
    }

    fn field_spans(&self) -> &'static [FieldSpan] {
        spans::table(self.doc.save.version())
    }

    fn region_of(&self, offset: usize) -> Region {
        spans::region_of(self.doc.save.layout(), offset)
    }

    fn region_name(&self, region: Region) -> &'static str {
        spans::region_name(region)
    }

    fn repair_hint(&self) -> &'static str {
        "Recompute the checksum and rewrite the backup copy from what you see here, \
         repairing a file that was already corrupt on load"
    }
}

/// The screen where a finding can be looked at or fixed.
fn screen_for_diagnostic(diag: &Diagnostic) -> Screen {
    match diag.code {
        "W-CHECKSUM-MAIN" | "W-G2-BACKUP" => Screen::Hex,
        "W-ITEM-LIST" | "W-ITEM-ID" | "I-ITEM-POCKET" | "W-ITEM-QTY" => Screen::Items,
        "E-MAP" | "W-POSITION" => Screen::Map,
        "W-NAME" => Screen::Trainer,
        "W-G2-MAIN-DAMAGED" => Screen::Overview,
        // The rest is about Pokémon.
        _ => Screen::Pokemon,
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use pksave::gen2::mon::Mon;

    use super::*;

    /// Draw every screen for a few frames, at phone and desktop size,
    /// for a blank, a filled and a garbage save.
    #[test]
    fn every_screen_draws_and_changes_nothing() {
        for version in Version::ALL {
            let mut filled = SaveFile::new_empty(version);
            for species in [6, 201, 251] {
                filled
                    .add_to_party(&Mon::new(species, 50, "KAY", 1))
                    .expect("room");
            }
            filled.enter_hall_of_fame();
            let noise: Vec<u8> = (0..0x8000u32).map(|i| (i * 167 % 251) as u8).collect();
            let noise = SaveFile::from_bytes(noise, version).expect("long enough");
            // Damaged text shows as a box; anywhere else that is a bug.
            let (panic, tofu) = (
                egui::MissingGlyphPolicy::Panic,
                egui::MissingGlyphPolicy::Tofu,
            );
            for (save, glyphs) in [
                (SaveFile::new_empty(version), panic),
                (filled, panic),
                (noise, tofu),
            ] {
                let before = save.as_bytes().to_vec();
                let mut editor = Gen2Editor::open(save);
                for screen in SCREENS {
                    for size in [egui::vec2(390.0, 760.0), egui::vec2(1200.0, 800.0)] {
                        let mut harness = Harness::builder()
                            .with_size(size)
                            // TODO: name the pickers and steppers, as on
                            // the Gen 1 screens.
                            .with_accessibility_check(false)
                            .build_ui(|ui| {
                                if ui.ctx().missing_glyph_policy() != glyphs {
                                    // Counts from the next frame.
                                    ui.ctx().set_missing_glyph_policy(glyphs);
                                    return;
                                }
                                let diagnostics = editor.doc.save.diagnostics();
                                editor.ui(ui, screen, &diagnostics);
                            });
                        harness.run_steps(4);
                    }
                }
                assert!(!editor.take_touched());
                assert_eq!(editor.doc.save.as_bytes(), before);
            }
        }
    }

    #[test]
    fn rewinding_restores_the_save() {
        let mut editor = Gen2Editor::new_empty(Version::Crystal);
        let checkpoint = editor.checkpoint();
        editor.doc.save.set_money(5);
        editor.rewind(checkpoint);
        assert_ne!(editor.doc.save.money(), 5);
    }
}
