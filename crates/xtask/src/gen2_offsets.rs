//! `cargo xtask gen2-offsets-check`: compare `pksave::gen2::offsets` with
//! the symbol files of Gold, Silver and Crystal.

use std::collections::HashMap;
use std::path::Path;

use pksave::gen2::offsets::{self as o, Layout};

use crate::offsets_check::parse_sym;

type Symbols = HashMap<String, (u32, u32)>;

/// File offset of an SRAM label.
fn sram(symbols: &Symbols, label: &str) -> Option<usize> {
    let &(bank, address) = symbols.get(label)?;
    Some((bank * 0x2000 + address - 0xA000) as usize)
}

/// File offset of a label in the saved part of WRAM.
fn wram(symbols: &Symbols, label: &str) -> Option<usize> {
    let &(_, start) = symbols.get("wGameData")?;
    let &(_, address) = symbols.get(label)?;
    Some(sram(symbols, "sGameData")? + (address - start) as usize)
}

/// Check one symbol file; returns the problems.
fn check(symbols: &Symbols, l: &Layout) -> Vec<String> {
    let mut expected = vec![
        ("sPartyMail", o::PARTY_MAIL),
        ("sPartyMailBackup", o::PARTY_MAIL_BACKUP),
        ("sOptions", o::OPTIONS),
        ("sCheckValue1", o::CHECK_1),
        ("sGameData", o::GAME_DATA),
        ("sGameDataEnd", l.game_data_end),
        ("sChecksum", l.checksum),
        ("sCheckValue2", l.checksum + 2),
        ("sBox", l.current_box),
        ("sBoxEnd", l.current_box + o::BOX_LEN),
        ("sHallOfFame", l.hall_of_fame),
        (
            "sHallOfFameEnd",
            l.hall_of_fame + o::HOF_TEAMS * o::HOF_TEAM_LEN,
        ),
        ("sBackupOptions", l.backup_options),
        ("sBackupCheckValue1", l.backup_check_1),
        ("sBackupChecksum", l.backup_checksum),
        ("sBackupCheckValue2", l.backup_checksum + 2),
        ("wPlayerID", o::PLAYER_ID),
        ("wPlayerName", o::PLAYER_NAME),
        ("wMomsName", o::MOM_NAME),
        ("wRivalName", o::RIVAL_NAME),
        ("wGameTimeCap", l.game_time),
        ("wGameTimeHours", l.game_time + 1),
        ("wGameTimeMinutes", l.game_time + 3),
        ("wGameTimeSeconds", l.game_time + 4),
        ("wGameTimeFrames", l.game_time + 5),
        ("wObjectFollow_Leader", l.object_follow),
        ("wPlayerStruct", l.object_structs),
        ("wPlayerMapX", l.object_structs + 0x10),
        ("wCmdQueue", l.cmd_queue),
        ("wMapObjects", l.map_objects),
        ("wStatusFlags", l.status_flags),
        ("wMoney", l.money),
        ("wMomsMoney", l.moms_money),
        ("wCoins", l.coins),
        ("wJohtoBadges", l.badges),
        ("wKantoBadges", l.badges + 1),
        ("wTMsHMs", l.tms_hms),
        ("wNumItems", l.num_items),
        ("wNumKeyItems", l.num_key_items),
        ("wNumBalls", l.num_balls),
        ("wNumPCItems", l.num_pc_items),
        ("wPokegearFlags", l.pokegear_flags),
        ("wPlayerState", l.player_state),
        ("wHallOfFameCount", l.hall_of_fame_count),
        ("wEventFlags", l.event_flags),
        ("wCurBox", l.cur_box),
        ("wBoxNames", l.box_names),
        ("wVisitedSpawns", l.visited_spawns),
        ("wWarpNumber", l.warp_number),
        ("wMapGroup", l.map_group),
        ("wMapNumber", l.map_group + 1),
        ("wYCoord", l.map_group + 2),
        ("wXCoord", l.map_group + 3),
        ("wPartyCount", l.party_count),
        ("wPartyMons", l.party_mons),
        ("wPartyMonOTs", l.party_ots),
        ("wPartyMonNicknames", l.party_nicks),
        ("wPokedexCaught", l.dex_caught),
        ("wPokedexSeen", l.dex_seen),
        ("wUnownDex", l.unown_dex),
        ("wUnlockedUnowns", l.unlocked_unowns),
        ("wFirstUnownSeen", l.first_unown_seen),
        ("wDayCareMan", l.day_care[0]),
        ("wDayCareLady", l.day_care[1]),
        ("wBreedMon1Nickname", l.breed_mon[0]),
        ("wBreedMon1", l.breed_mon[0] + 22),
        ("wBreedMon2Nickname", l.breed_mon[1]),
        ("wBreedMon2", l.breed_mon[1] + 22),
    ];
    if let Some(at) = l.player_gender {
        expected.push(("sCrystalData", at));
    }
    if let Some([main, backup]) = l.gs_ball {
        expected.push(("sGSBallFlag", main));
        expected.push(("sGSBallFlagBackup", backup));
    }
    // Where each piece of the backup starts.
    let pieces: &[&str] = if l.backup.len() == 1 {
        &["sBackupGameData"]
    } else {
        &[
            "sBackupPlayerData1",
            "sBackupPlayerData2",
            "sBackupPlayerData3",
            "sBackupCurMapData",
            "sBackupPokemonData",
        ]
    };
    for (label, piece) in pieces.iter().zip(l.backup) {
        expected.push((label, piece.backup));
    }
    let boxes: Vec<String> = (1..=o::NUM_BOXES).map(|n| format!("sBox{n}")).collect();
    for (n, label) in boxes.iter().enumerate() {
        expected.push((label, o::box_offset(n)));
    }

    let mut problems: Vec<String> = expected
        .into_iter()
        .filter_map(|(label, value)| {
            let actual = if label.starts_with('w') {
                wram(symbols, label)
            } else {
                sram(symbols, label)
            };
            match actual {
                Some(actual) if actual == value => None,
                Some(actual) => Some(format!("{label}: 0x{actual:04X}, not 0x{value:04X}")),
                None => Some(format!("{label}: no such label")),
            }
        })
        .collect();
    let covered: usize = l.backup.iter().map(|p| p.len).sum();
    if covered != l.game_data_end - o::GAME_DATA {
        problems.push(format!("the backup covers 0x{covered:X} bytes"));
    }
    problems
}

/// Check every file; returns the process exit code.
pub fn run(gold: &Path, silver: &Path, crystal: &Path) -> i32 {
    let mut failed = false;
    for (path, layout) in [
        (gold, &o::GOLD_SILVER),
        (silver, &o::GOLD_SILVER),
        (crystal, &o::CRYSTAL),
    ] {
        let problems = check(&parse_sym(path), layout);
        println!("{}: {} problem(s)", path.display(), problems.len());
        for problem in &problems {
            println!("  {problem}");
        }
        failed |= !problems.is_empty();
    }
    i32::from(failed)
}
