//! `cargo xtask make-gen2-fixtures`: edited Gold/Silver/Crystal saves for
//! the PyBoy suite, with the WRAM each game must hold after CONTINUE.

use std::fmt::Write as _;
use std::path::Path;

use pksave::gen2::data::MOVES;
use pksave::gen2::items::{Item, ItemList, NUM_TM_HM};
use pksave::gen2::mon::{Gender, Mon};
use pksave::gen2::offsets;
use pksave::gen2::save::{SaveFile, Version};
use pksave::gen2::world::{Position, FLY_POINTS};
use pksave::SaveGame;

fn move_id(name: &str) -> u8 {
    let id = MOVES.iter().position(|m| m.name == name);
    id.unwrap_or_else(|| panic!("no move {name}")) as u8
}

fn mon(species: u8, level: u8, moves: &[&str]) -> Mon {
    let mut mon = Mon::new(species, level, "KAY", 4242);
    for (i, name) in moves.iter().enumerate() {
        mon.set_move(i, move_id(name));
    }
    mon
}

/// Trainer, items, badges, Pokédex and events all edited.
fn trainer(save: &mut SaveFile) {
    save.set_player_name("KAY").expect("fits");
    save.set_player_id(4242);
    save.set_money(999_999);
    save.set_coins(9_999);
    for i in 0..16 {
        save.set_badge(i, true);
    }
    for dex in 1..=251 {
        save.set_dex_caught(dex, true);
    }
    save.set_has_pokedex(true);
    let items = [Item { id: 0x12, qty: 99 }, Item { id: 0x20, qty: 50 }];
    save.set_items(ItemList::Items, &items).expect("fits");
    save.set_items(ItemList::Balls, &[Item { id: 1, qty: 99 }])
        .expect("fits");
    save.set_items(ItemList::KeyItems, &[Item { id: 7, qty: 1 }])
        .expect("fits");
    for n in 0..NUM_TM_HM {
        save.set_tm_hm_count(n, 1);
    }
    save.set_player_female(true);
    save.set_event(100, true);
    for point in &FLY_POINTS {
        save.set_can_fly_to(point, true);
    }
}

/// A party with everything Gen 2 brought, and a Pokémon to withdraw.
fn pokemon(save: &mut SaveFile) {
    let mut gyarados = mon(130, 50, &["SURF", "HYPER BEAM", "BITE", "THUNDER"]);
    gyarados.set_shiny(true);
    gyarados.set_item(0x92); // LEFTOVERS
    gyarados.set_pp_ups(0, 3);
    let mut espeon = mon(196, 100, &["PSYCHIC", "MORNING SUN"]);
    espeon.set_gender(Gender::Female);
    espeon.set_happiness(255);
    let mut egg = mon(175, 5, &["GROWL"]);
    egg.set_egg(true);
    for m in [gyarados, espeon, egg] {
        save.add_to_party(&m).expect("room");
    }
    let current = save.current_box();
    save.add_to_box(current, &mon(249, 50, &["AEROBLAST"]))
        .expect("room");
    save.add_to_box(13, &mon(251, 30, &["RECOVER"]))
        .expect("room");
    save.add_to_day_care(0, &mon(25, 20, &["THUNDERSHOCK"]))
        .expect("free");
}

/// Standing in another town than the save started in.
fn warped(save: &mut SaveFile, town: &str) {
    pokemon(save);
    let point = FLY_POINTS.iter().find(|p| p.name == town).expect("town");
    let map = save.maps().iter().find(|m| m.name == point.map);
    let map = map.expect("map");
    save.warp_to(Position {
        group: map.group,
        number: map.number,
        x: point.x,
        y: point.y,
    });
}

/// Every label whose bytes the game must load as written.
fn expectations(save: &SaveFile, bytes: &[u8]) -> String {
    let l = save.layout();
    let fields = [
        ("wPlayerID", offsets::PLAYER_ID, 2),
        ("wPlayerName", offsets::PLAYER_NAME, offsets::NAME_LEN),
        ("wMoney", l.money, 3),
        ("wCoins", l.coins, 2),
        ("wJohtoBadges", l.badges, 2),
        ("wTMsHMs", l.tms_hms, NUM_TM_HM),
        ("wNumItems", l.num_items, 42),
        ("wNumKeyItems", l.num_key_items, 27),
        ("wNumBalls", l.num_balls, 26),
        ("wEventFlags", l.event_flags, 256),
        ("wMapGroup", l.map_group, 4),
        // Party, Pokédex and Day-Care are one block.
        (
            "wPartyCount",
            l.party_count,
            l.breed_mon[1] + 22 + offsets::BOX_MON_SIZE - l.party_count,
        ),
    ];
    let mut out = String::new();
    for (i, (label, at, len)) in fields.into_iter().enumerate() {
        let hex: String = bytes[at..at + len]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let comma = if i == 0 { "" } else { "," };
        let _ = write!(
            out,
            "{comma}\n      {{\"label\": \"{label}\", \"offset\": 0, \"bytes\": \"{hex}\"}}"
        );
    }
    out
}

/// One way to edit a save.
type Edit = fn(&mut SaveFile);

/// Write the saves and their manifest.
pub fn run(out: &Path) {
    std::fs::create_dir_all(out).expect("create the output directory");
    let games = [
        ("gold", Version::GoldSilver),
        ("silver", Version::GoldSilver),
        ("crystal", Version::Crystal),
    ];
    let edits: [(&str, Edit); 5] = [
        ("blank", |_| {}),
        ("trainer", trainer),
        ("pokemon", pokemon),
        ("goldenrod", |save| warped(save, "Goldenrod City")),
        ("celadon", |save| warped(save, "Celadon City")),
    ];
    let mut entries = Vec::new();
    for (game, version) in games {
        for (name, edit) in edits {
            let mut save = SaveFile::new_empty(version);
            edit(&mut save);
            let bytes = save.to_bytes();
            let file = format!("{game}-{name}.sav");
            std::fs::write(out.join(&file), &bytes).expect("write the save");
            entries.push(format!(
                "    {{\"file\": \"{file}\", \"game\": \"{game}\", \"expected_wram\": [{}]}}",
                expectations(&save, &bytes)
            ));
        }
    }
    let manifest = format!("{{\"fixtures\": [\n{}\n]}}\n", entries.join(",\n"));
    std::fs::write(out.join("fixtures.json"), manifest).expect("write the manifest");
    println!("wrote {} saves to {}", entries.len(), out.display());
}
