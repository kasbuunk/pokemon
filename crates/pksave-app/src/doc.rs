//! The open document: the save being edited plus what the shell derives
//! from it (dirty state, changed ranges, diagnostics).

use std::ops::Range;

use pksave::{changed_ranges, Diagnostic, Game, LoadError, Severity};

use crate::editor::Editor;
use crate::screens::Screen;

/// A loaded save plus everything derived from it.
pub struct Doc {
    /// The bytes as loaded (or as last saved) — the dirty baseline.
    pub original: Vec<u8>,
    /// The bytes exactly as opened, never rebaselined by a save: the
    /// "Download original / Save copy of original" payload, so the
    /// pristine file stays recoverable for the whole session.
    pub loaded_original: Vec<u8>,
    /// The save itself, with everything its generation knows about it.
    pub editor: Editor,
    pub file_name: String,
    /// Native: where the file was opened from (backup target on save).
    pub path: Option<std::path::PathBuf>,
    pub diagnostics: Vec<Diagnostic>,
    /// `changed_ranges(original, serialized)`, cached.
    pub changed: Vec<Range<usize>>,
    pub dirty: bool,
    /// The bytes a save would write, cached — recomputed by
    /// [`Doc::end_frame`] after
    /// a [`Doc::touch`], so per-frame consumers (the hex view) don't
    /// serialize the whole buffer every frame.
    serialized: Vec<u8>,
    touched: bool,
}

impl Doc {
    pub fn from_bytes(
        bytes: Vec<u8>,
        file_name: String,
        path: Option<std::path::PathBuf>,
    ) -> Result<Doc, LoadError> {
        let editor = Editor::from_bytes(bytes.clone())?;
        // Genuinely bad checksums in the file as opened must warn.
        let diagnostics = editor.save().diagnostics();
        Ok(Doc {
            original: bytes.clone(),
            loaded_original: bytes.clone(),
            editor,
            file_name,
            path,
            diagnostics,
            changed: Vec::new(),
            dirty: false,
            serialized: bytes,
            touched: false,
        })
    }

    pub fn new_empty(game: Game) -> Doc {
        let editor = Editor::new_empty(game);
        let bytes = editor.save().to_bytes();
        Doc {
            original: bytes.clone(),
            loaded_original: bytes.clone(),
            diagnostics: editor.save().diagnostics_as_saved(),
            editor,
            file_name: "new.sav".to_owned(),
            path: None,
            changed: Vec::new(),
            dirty: false,
            serialized: bytes,
            touched: false,
        }
    }

    /// Record that the shell edited the save this frame (screens report
    /// their own edits through the editor); the expensive dirty/
    /// diagnostics recomputation is deferred to [`Doc::end_frame`] so it
    /// runs at most once per frame.
    pub fn touch(&mut self) {
        self.touched = true;
    }

    /// Recompute derived state if (and only if) something was touched
    /// this frame. Returns whether a recomputation happened.
    pub fn end_frame(&mut self) -> bool {
        let edited_by_screen = self.editor.take_touched();
        if !std::mem::take(&mut self.touched) && !edited_by_screen {
            return false;
        }
        self.refresh();
        true
    }

    /// The bytes exactly as they would be saved (checksums included),
    /// cached — see [`Doc::end_frame`].
    pub fn serialized(&self) -> &[u8] {
        &self.serialized
    }

    fn refresh(&mut self) {
        self.serialized = self.editor.save().to_bytes();
        self.changed = changed_ranges(&self.original, &self.serialized);
        self.dirty = !self.changed.is_empty();
        self.diagnostics = self.editor.save().diagnostics_as_saved();
    }

    /// The edited bytes become the new baseline (after a successful save).
    pub fn mark_saved(&mut self) {
        self.original = self.editor.save().to_bytes();
        self.refresh();
    }

    /// Throw away all edits and reload from the baseline bytes.
    pub fn revert(&mut self) {
        // The baseline loaded before, so it loads again.
        let _ = self.replace_save(self.original.clone());
    }

    /// Swap in other bytes of the same game as the current buffer; the
    /// dirty baseline stays.
    pub fn replace_save(&mut self, bytes: Vec<u8>) -> Result<(), LoadError> {
        self.editor.replace_save(bytes)?;
        self.refresh();
        Ok(())
    }

    pub fn warning_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity >= Severity::Warning)
            .count()
    }

    pub fn badge_count(&self, screen: Screen) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity >= Severity::Warning && self.editor.screen_for(d) == screen)
            .count()
    }
}

/// The Gen 1 save behind a document, for tests that edit fields.
#[cfg(test)]
pub fn gen1_save(doc: &mut Doc) -> &mut pksave::gen1::save::SaveFile {
    let Editor::Gen1(editor) = &mut doc.editor;
    &mut editor.doc.save
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_doc() -> Doc {
        Doc::new_empty(Game::ALL[0])
    }

    fn valid_save_bytes() -> Vec<u8> {
        empty_doc().original
    }

    #[test]
    fn a_screen_edit_reaches_the_document() {
        let mut doc = empty_doc();
        let Editor::Gen1(editor) = &mut doc.editor;
        editor.doc.save.set_player_id(0x1234);
        editor.doc.touch();
        assert!(doc.end_frame());
        assert!(doc.dirty);
        assert!(!doc.end_frame());
    }

    #[test]
    fn end_frame_is_a_no_op_without_a_touch() {
        let mut doc = empty_doc();
        assert!(!doc.end_frame());
        assert!(!doc.dirty);
    }

    #[test]
    fn touch_then_end_frame_recomputes_dirty_once() {
        let mut doc = empty_doc();
        gen1_save(&mut doc).set_player_id(0x1234);
        doc.touch();
        assert!(!doc.dirty, "dirty is deferred until end_frame");
        assert!(doc.end_frame());
        assert!(doc.dirty);
        assert!(!doc.changed.is_empty());
        // The throttle resets: no touch, no recompute.
        assert!(!doc.end_frame());
    }

    #[test]
    fn serialized_cache_tracks_touches() {
        let mut doc = empty_doc();
        assert_eq!(doc.serialized(), doc.original.as_slice());
        gen1_save(&mut doc).set_player_id(0xBEEF);
        // Stale until end_frame.
        assert_eq!(doc.serialized(), doc.original.as_slice());
        doc.touch();
        doc.end_frame();
        assert_eq!(doc.serialized(), doc.editor.save().to_bytes().as_slice());
        assert_ne!(doc.serialized(), doc.original.as_slice());
    }

    #[test]
    fn mark_saved_clears_dirty() {
        let mut doc = empty_doc();
        gen1_save(&mut doc).set_player_id(0x1234);
        doc.touch();
        doc.end_frame();
        assert!(doc.dirty);
        doc.mark_saved();
        assert!(!doc.dirty);
        assert!(doc.changed.is_empty());
    }

    #[test]
    fn revert_restores_the_baseline() {
        let mut doc = empty_doc();
        let before = doc.editor.save().to_bytes();
        gen1_save(&mut doc).set_badges(0xFF);
        doc.touch();
        doc.end_frame();
        assert!(doc.dirty);
        doc.revert();
        assert!(!doc.dirty);
        assert_eq!(doc.editor.save().to_bytes(), before);
    }

    #[test]
    fn routine_edit_raises_no_checksum_warnings() {
        // The live buffer's stored checksums are only recomputed at
        // to_bytes(); diagnostics must reflect the file as it would be
        // saved, not the transient mismatch.
        let mut doc = empty_doc();
        assert_eq!(doc.warning_count(), 0, "fresh file is clean");
        gen1_save(&mut doc)
            .set_money(123_456)
            .expect("money in range");
        doc.touch();
        doc.end_frame();
        assert!(doc.dirty);
        assert_eq!(
            doc.warning_count(),
            0,
            "a routine edit must not warn: {:?}",
            doc.diagnostics
        );
    }

    #[test]
    fn corrupt_on_disk_checksums_still_warn() {
        let mut bytes = valid_save_bytes();
        bytes[pksave::gen1::offsets::MAIN_CHECKSUM] ^= 0xFF;
        let doc = Doc::from_bytes(bytes, "corrupt.sav".into(), None).expect("loads");
        assert!(
            doc.diagnostics.iter().any(|d| d.code == "W-CHECKSUM-MAIN"),
            "genuinely bad checksum on disk must warn: {:?}",
            doc.diagnostics
        );
    }

    #[test]
    fn pinned_checksum_mismatch_still_warns_after_edits() {
        let mut doc = empty_doc();
        // Deliberately pin a wrong main checksum, then make an edit.
        let good = doc.editor.save().to_bytes()[pksave::gen1::offsets::MAIN_CHECKSUM];
        gen1_save(&mut doc)
            .set_checksum_override(pksave::gen1::checksum::Region::Main, good ^ 0xFF);
        gen1_save(&mut doc).set_money(999).expect("money in range");
        doc.touch();
        doc.end_frame();
        assert!(
            doc.diagnostics.iter().any(|d| d.code == "W-CHECKSUM-MAIN"),
            "pinned mismatch surfaces: {:?}",
            doc.diagnostics
        );
        assert!(
            doc.diagnostics
                .iter()
                .any(|d| d.code == "I-CHECKSUM-PINNED"),
            "pin is reported: {:?}",
            doc.diagnostics
        );
    }

    #[test]
    fn loaded_original_survives_mark_saved() {
        let bytes = valid_save_bytes();
        let mut doc = Doc::from_bytes(bytes.clone(), "poke.sav".into(), None).expect("loads");
        gen1_save(&mut doc).set_player_id(0xBEEF);
        doc.touch();
        doc.end_frame();
        doc.mark_saved();
        assert_ne!(doc.original, bytes, "the dirty baseline rebaselined");
        assert_eq!(
            doc.loaded_original, bytes,
            "the download-original payload never rebaselines"
        );
    }

    #[test]
    fn badge_counts_sum_to_warning_count() {
        let bytes = vec![0u8; 0x8000];
        let doc = Doc::from_bytes(bytes, "z.sav".into(), None).expect("valid length");
        let sum: usize = doc
            .editor
            .screens()
            .iter()
            .map(|&s| doc.badge_count(s))
            .sum();
        assert_eq!(sum, doc.warning_count());
    }
}
