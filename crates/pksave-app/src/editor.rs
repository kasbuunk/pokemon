//! The boundary between the app shell and the generations it can edit.
//!
//! The shell (file handling, history, hex view, menus) only talks to
//! [`GameEditor`]. Each generation implements it in its own module and
//! keeps its field screens, labels and layout knowledge there. [`Editor`]
//! is the one place in the app that lists the generations.

use pksave::{AnySave, Diagnostic, Game, LoadError, SaveGame};

use crate::gen1::Gen1Editor;
use crate::gen2::Gen2Editor;
use crate::history::spans::FieldSpan;
use crate::screens::hex::Region;
use crate::screens::Screen;

/// A one-click edit a game offers, shown on the overview and in the
/// Tools menu. All of them can be undone, so none asks for confirmation.
pub struct QuickAction {
    pub label: &'static str,
    pub hint: &'static str,
    /// Shown once it ran, e.g. "Healed the party".
    pub done: &'static str,
}

/// What the app shell needs from a generation.
pub trait GameEditor {
    fn save(&self) -> &dyn SaveGame;
    fn save_mut(&mut self) -> &mut dyn SaveGame;

    /// Replace the save with other bytes of the same game (Revert,
    /// Restore), keeping the chosen variant and the UI state.
    fn replace_save(&mut self, bytes: Vec<u8>) -> Result<(), LoadError>;

    /// The save with everything the editor knows about it (such as pinned
    /// checksums), for undo.
    fn checkpoint(&self) -> AnySave;

    /// Go back to an earlier [`GameEditor::checkpoint`] of this editor.
    fn rewind(&mut self, checkpoint: AnySave);

    /// The one-click edits this game offers.
    fn quick_actions(&self) -> &'static [QuickAction];

    /// Run an entry of [`GameEditor::quick_actions`]. Counts as a screen
    /// edit for [`GameEditor::take_touched`].
    fn run_quick_action(&mut self, index: usize);

    /// Whether a screen edited the save since the last call.
    fn take_touched(&mut self) -> bool;

    /// The screens this game has, in sidebar order.
    fn screens(&self) -> &'static [Screen];

    /// Draw one of the field screens. The shell draws
    /// [`Screen::Hex`] and [`Screen::History`] itself. `diagnostics` are
    /// those of the document, which screens may point out in place.
    fn ui(&mut self, ui: &mut egui::Ui, screen: Screen, diagnostics: &[Diagnostic]);

    /// Status-bar control for the exact game within the generation.
    fn variant_selector(&mut self, ui: &mut egui::Ui);

    /// Which screen a diagnostic most concerns (drives the sidebar badges).
    fn screen_for(&self, diag: &Diagnostic) -> Screen;

    /// Known fields by byte range, for the history diff.
    fn field_spans(&self) -> &'static [FieldSpan];

    /// Hex-view coloring: the region an offset belongs to…
    fn region_of(&self, offset: usize) -> Region;
    /// …and what this game keeps in that region.
    fn region_name(&self, region: Region) -> &'static str;

    /// Tooltip of Repair → Fix all checksums.
    fn repair_hint(&self) -> &'static str;
}

/// The editor for a loaded save, one variant per generation.
/// Dereferences to [`GameEditor`].
pub enum Editor {
    Gen1(Gen1Editor),
    Gen2(Gen2Editor),
}

impl Editor {
    /// Open save bytes with the editor of the generation they belong to.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Editor, LoadError> {
        Ok(match AnySave::from_bytes(bytes)? {
            AnySave::Gen1(save) => Editor::Gen1(Gen1Editor::open(save)),
            AnySave::Gen2(save) => Editor::Gen2(Gen2Editor::open(save)),
        })
    }

    /// Start a blank save for `game`.
    pub fn new_empty(game: Game) -> Editor {
        match game {
            Game::Gen1(variant) => Editor::Gen1(Gen1Editor::new_empty(variant)),
            Game::Gen2(version) => Editor::Gen2(Gen2Editor::new_empty(version)),
        }
    }
}

impl std::ops::Deref for Editor {
    type Target = dyn GameEditor;

    fn deref(&self) -> &Self::Target {
        match self {
            Editor::Gen1(editor) => editor,
            Editor::Gen2(editor) => editor,
        }
    }
}

impl std::ops::DerefMut for Editor {
    fn deref_mut(&mut self) -> &mut Self::Target {
        match self {
            Editor::Gen1(editor) => editor,
            Editor::Gen2(editor) => editor,
        }
    }
}
