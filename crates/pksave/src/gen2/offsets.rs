//! Save-file layout of the international Gen 2 releases.
//!
//! Every constant is `bank * 0x2000 + address - 0xA000` of an SRAM label
//! in the symbol files of pret/pokegold and pret/pokecrystal. WRAM labels
//! are translated through the block they are saved in, e.g. `wMoney` is
//! `sGameData + (wMoney - wGameData)`. `cargo xtask gen2-offsets-check`
//! compares this file with those symbols.

/// Size of the battery-backed RAM.
pub const SRAM_SIZE: usize = 0x8000;

/// Names of players, Pokémon and trainers: 10 characters and a terminator.
pub const NAME_LEN: usize = 11;
/// Longest player name the games accept.
pub const PLAYER_NAME_MAX: usize = 7;
/// Bytes per box name.
pub const BOX_NAME_LEN: usize = 9;

/// Pokémon in a full party.
pub const PARTY_CAPACITY: usize = 6;
/// Number of PC boxes.
pub const NUM_BOXES: usize = 14;
/// Pokémon in a full box.
pub const BOX_CAPACITY: usize = 20;
/// Bytes of a boxed Pokémon.
pub const BOX_MON_SIZE: usize = 0x20;
/// Bytes of a party Pokémon.
pub const PARTY_MON_SIZE: usize = 0x30;
/// Bytes of one box, without the two bytes of padding in its bank.
pub const BOX_LEN: usize = 0x44E;
/// Bytes of one held mail message.
pub const MAIL_LEN: usize = 0x2F;

/// `sPartyMail`: the mail of each party member.
pub const PARTY_MAIL: usize = 0x0600;
/// `sPartyMailBackup`: copied over [`PARTY_MAIL`] on load.
pub const PARTY_MAIL_BACKUP: usize = 0x071A;
/// `sOptions`, eight bytes.
pub const OPTIONS: usize = 0x2000;
/// Bytes of the options block.
pub const OPTIONS_LEN: usize = 8;
/// `sCheckValue1`.
pub const CHECK_1: usize = 0x2008;
/// `sGameData`: start of the checksummed data.
pub const GAME_DATA: usize = 0x2009;
/// Marker the games look for at `sCheckValue1`.
pub const CHECK_VALUE_1: u8 = 99;
/// Marker the games look for at `sCheckValue2`.
pub const CHECK_VALUE_2: u8 = 127;

/// `wPlayerID`, big-endian.
pub const PLAYER_ID: usize = 0x2009;
/// `wPlayerName`.
pub const PLAYER_NAME: usize = 0x200B;
/// `wMomsName`.
pub const MOM_NAME: usize = 0x2016;
/// `wRivalName`.
pub const RIVAL_NAME: usize = 0x2021;

/// Hall of Fame teams kept.
pub const HOF_TEAMS: usize = 30;
/// Bytes of one Hall of Fame team.
pub const HOF_TEAM_LEN: usize = 0x62;
/// Bytes of one Hall of Fame Pokémon.
pub const HOF_MON_LEN: usize = 0x10;

/// Offset of box `n` (0-13) in its bank.
///
/// # Panics
/// If `n` is not a box.
pub const fn box_offset(n: usize) -> usize {
    assert!(n < NUM_BOXES);
    if n < 7 {
        0x4000 + n * 0x450
    } else {
        0x6000 + (n - 7) * 0x450
    }
}

/// A piece of the main data and where its backup lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupPiece {
    /// Offset in the main data.
    pub main: usize,
    /// Offset of the copy.
    pub backup: usize,
    /// Length of both.
    pub len: usize,
}

/// Where everything is that differs between Gold/Silver and Crystal.
/// Each field is named after its label in the disassembly.
#[derive(Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Layout {
    /// End of the checksummed data.
    pub game_data_end: usize,
    /// `sChecksum`, little-endian; `sCheckValue2` follows it.
    pub checksum: usize,
    /// `sBox`: working copy of the current box.
    pub current_box: usize,
    pub hall_of_fame: usize,

    pub backup: &'static [BackupPiece],
    pub backup_options: usize,
    pub backup_check_1: usize,
    /// `sBackupChecksum`; `sBackupCheckValue2` follows it.
    pub backup_checksum: usize,

    /// `wGameTimeCap`, then hours (16-bit), minutes, seconds, frames.
    pub game_time: usize,
    pub object_follow: usize,
    pub object_structs: usize,
    pub cmd_queue: usize,
    pub map_objects: usize,
    pub status_flags: usize,
    pub money: usize,
    pub moms_money: usize,
    pub coins: usize,
    /// `wJohtoBadges`, then `wKantoBadges`.
    pub badges: usize,
    pub tms_hms: usize,
    pub num_items: usize,
    pub num_key_items: usize,
    pub num_balls: usize,
    pub num_pc_items: usize,
    pub pokegear_flags: usize,
    pub player_state: usize,
    pub hall_of_fame_count: usize,
    pub event_flags: usize,
    pub cur_box: usize,
    pub box_names: usize,
    pub visited_spawns: usize,
    pub warp_number: usize,
    /// `wMapGroup`, `wMapNumber`, `wYCoord`, `wXCoord`.
    pub map_group: usize,

    pub party_count: usize,
    pub party_mons: usize,
    pub party_ots: usize,
    pub party_nicks: usize,
    pub dex_caught: usize,
    pub dex_seen: usize,
    pub unown_dex: usize,
    pub unlocked_unowns: usize,
    pub first_unown_seen: usize,
    /// `wDayCareMan`, `wDayCareLady`.
    pub day_care: [usize; 2],
    /// `wBreedMon1Nickname`, `wBreedMon2Nickname`: nickname, original
    /// trainer and a boxed Pokémon.
    pub breed_mon: [usize; 2],

    /// Crystal's `wPlayerGender`; bit 0 = female.
    pub player_gender: Option<usize>,
    /// Crystal's `sGSBallFlag` and its backup.
    pub gs_ball: Option<[usize; 2]>,
}

/// Gold and Silver.
pub static GOLD_SILVER: Layout = Layout {
    game_data_end: 0x2D69,
    checksum: 0x2D69,
    current_box: 0x2D6C,
    hall_of_fame: 0x321A,
    backup: &[
        BackupPiece {
            main: 0x2009,
            backup: 0x15C7,
            len: 0x226,
        },
        BackupPiece {
            main: 0x222F,
            backup: 0x3D96,
            len: 0x1AA,
        },
        BackupPiece {
            main: 0x23D9,
            backup: 0x0C6B,
            len: 0x47D,
        },
        BackupPiece {
            main: 0x2856,
            backup: 0x7E39,
            len: 0x34,
        },
        BackupPiece {
            main: 0x288A,
            backup: 0x10E8,
            len: 0x4DF,
        },
    ],
    backup_options: 0x7E30,
    backup_check_1: 0x7E38,
    backup_checksum: 0x7E6D,
    game_time: 0x2052,
    object_follow: 0x205C,
    object_structs: 0x2065,
    cmd_queue: 0x226D,
    map_objects: 0x22AD,
    status_flags: 0x23D9,
    money: 0x23DB,
    moms_money: 0x23DE,
    coins: 0x23E2,
    badges: 0x23E4,
    tms_hms: 0x23E6,
    num_items: 0x241F,
    num_key_items: 0x2449,
    num_balls: 0x2464,
    num_pc_items: 0x247E,
    pokegear_flags: 0x24E4,
    player_state: 0x24EA,
    hall_of_fame_count: 0x24EB,
    event_flags: 0x261F,
    cur_box: 0x2724,
    box_names: 0x2727,
    visited_spawns: 0x2856,
    warp_number: 0x2867,
    map_group: 0x2868,
    party_count: 0x288A,
    party_mons: 0x2892,
    party_ots: 0x29B2,
    party_nicks: 0x29F4,
    dex_caught: 0x2A4C,
    dex_seen: 0x2A6C,
    unown_dex: 0x2A8C,
    unlocked_unowns: 0x2AA6,
    first_unown_seen: 0x2AA7,
    day_care: [0x2AA8, 0x2ADF],
    breed_mon: [0x2AA9, 0x2AE2],
    player_gender: None,
    gs_ball: None,
};

/// Crystal.
pub static CRYSTAL: Layout = Layout {
    game_data_end: 0x2B83,
    checksum: 0x2D0D,
    current_box: 0x2D10,
    hall_of_fame: 0x32C0,
    backup: &[BackupPiece {
        main: 0x2009,
        backup: 0x1209,
        len: 0xB7A,
    }],
    backup_options: 0x1200,
    backup_check_1: 0x1208,
    backup_checksum: 0x1F0D,
    game_time: 0x2051,
    object_follow: 0x205B,
    object_structs: 0x2064,
    cmd_queue: 0x226C,
    map_objects: 0x22AC,
    status_flags: 0x23DA,
    money: 0x23DC,
    moms_money: 0x23DF,
    coins: 0x23E3,
    badges: 0x23E5,
    tms_hms: 0x23E7,
    num_items: 0x2420,
    num_key_items: 0x244A,
    num_balls: 0x2465,
    num_pc_items: 0x247F,
    pokegear_flags: 0x24E5,
    player_state: 0x24EB,
    hall_of_fame_count: 0x24EC,
    event_flags: 0x2600,
    cur_box: 0x2700,
    box_names: 0x2703,
    visited_spawns: 0x2833,
    warp_number: 0x2842,
    map_group: 0x2843,
    party_count: 0x2865,
    party_mons: 0x286D,
    party_ots: 0x298D,
    party_nicks: 0x29CF,
    dex_caught: 0x2A27,
    dex_seen: 0x2A47,
    unown_dex: 0x2A67,
    unlocked_unowns: 0x2A81,
    first_unown_seen: 0x2A82,
    day_care: [0x2A83, 0x2ABA],
    breed_mon: [0x2A84, 0x2ABD],
    player_gender: Some(0x3E3D),
    gs_ball: Some([0x3E3C, 0x3E44]),
};
