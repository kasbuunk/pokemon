//! The generation-independent boundary (`AnySave`, `Game`, `SaveGame`)
//! must agree with the concrete Gen 1 API behind it.

use pksave::gen1::checksum::Region;
use pksave::gen1::data::DEX_TO_INDEX;
use pksave::gen1::offsets;
use pksave::gen1::save::SaveFile;
use pksave::{recognize_unsupported, AnySave, Game, LoadError, SaveGame};

fn codes(diags: &[pksave::Diagnostic]) -> Vec<&'static str> {
    diags.iter().map(|d| d.code).collect()
}

#[test]
fn every_game_creates_a_clean_save_that_reopens() {
    for game in Game::ALL {
        let bytes = AnySave::new_empty(game).as_save_game().to_bytes();
        let reopened = AnySave::from_bytes(bytes.clone()).expect("valid length");
        let save = reopened.as_save_game();
        assert_eq!(save.to_bytes(), bytes, "{}", game.label());
        assert_eq!(save.main_checksum_error(), None, "{}", game.label());
    }
}

#[test]
fn short_and_corrupt_input_behave_like_gen1() {
    assert_eq!(
        AnySave::from_bytes(vec![0; 10]).expect_err("too short"),
        LoadError::TooShort { len: 10 }
    );
    let zeroed = AnySave::from_bytes(vec![0; 0x8000]).expect("corrupt files still open");
    let error = zeroed.as_save_game().main_checksum_error();
    assert!(error.is_some_and(|e| e.contains("stored 0x00, computed 0xFF")));
}

#[test]
fn diagnostics_as_saved_ignores_stale_but_reports_pinned_checksums() {
    let AnySave::Gen1(mut save) = AnySave::new_empty(Game::ALL[0]);
    let clean = codes(&save.diagnostics());
    save.set_money(123_456).expect("in range");
    assert!(codes(&save.diagnostics()).contains(&"W-CHECKSUM-MAIN"));
    assert_eq!(codes(&save.diagnostics_as_saved()), clean);

    save.set_checksum_override(Region::Main, 0x00);
    save.set_money(1).expect("in range");
    let as_saved = codes(&save.diagnostics_as_saved());
    assert!(as_saved.contains(&"W-CHECKSUM-MAIN"));
    assert!(as_saved.contains(&"I-CHECKSUM-PINNED"));
}

#[test]
fn diagnostics_as_saved_keeps_on_disk_corruption_until_an_edit() {
    let mut bytes = AnySave::new_empty(Game::ALL[0]).as_save_game().to_bytes();
    bytes[offsets::MAIN_CHECKSUM] ^= 0xFF;
    let save = SaveFile::from_bytes(bytes).expect("valid length");
    assert!(codes(&save.diagnostics_as_saved()).contains(&"W-CHECKSUM-MAIN"));
}

#[test]
fn summary_reads_the_headline_fields() {
    let AnySave::Gen1(mut save) = AnySave::new_empty(Game::ALL[0]);
    save.set_badges(0b101);
    let mut mon = [0u8; offsets::PARTY_MON_SIZE];
    mon[0] = DEX_TO_INDEX[1];
    mon[0x21] = 42;
    save.party_mut().add(&mon, "RED", "BULBA").expect("room");
    let summary = save.summary();
    assert_eq!(summary.player_name, "RED");
    assert_eq!(summary.badges, 2);
    assert_eq!((summary.hours, summary.minutes), (0, 0));
    assert_eq!(summary.party_levels, [42]);
}

/// A file with the markers and checksum a Gen 2 game writes.
fn gen2_like(data_end: usize, checksum: usize) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x8000];
    bytes[0x2008] = 99;
    for (i, b) in bytes[0x2009..data_end].iter_mut().enumerate() {
        *b = (i * 31 % 251) as u8;
    }
    let sum = bytes[0x2009..data_end]
        .iter()
        .fold(0u16, |sum, &b| sum.wrapping_add(u16::from(b)));
    bytes[checksum..checksum + 2].copy_from_slice(&sum.to_le_bytes());
    bytes[checksum + 2] = 127;
    bytes
}

#[test]
fn gen2_saves_are_recognized() {
    let gold = gen2_like(0x2D69, 0x2D69);
    assert_eq!(recognize_unsupported(&gold), Some("Pokémon Gold/Silver"));
    let crystal = gen2_like(0x2B83, 0x2D0D);
    assert_eq!(recognize_unsupported(&crystal), Some("Pokémon Crystal"));

    // One wrong byte and the file no longer proves what it is.
    let mut corrupt = gold;
    corrupt[0x2100] ^= 1;
    assert_eq!(recognize_unsupported(&corrupt), None);
}

#[test]
fn supported_blank_and_short_files_are_not_mistaken_for_gen2() {
    for game in Game::ALL {
        let bytes = AnySave::new_empty(game).as_save_game().to_bytes();
        assert_eq!(recognize_unsupported(&bytes), None, "{}", game.label());
    }
    for fill in [0x00, 0xFF] {
        assert_eq!(recognize_unsupported(&vec![fill; 0x8000]), None);
    }
    assert_eq!(recognize_unsupported(&[99; 0x2100]), None);
}
