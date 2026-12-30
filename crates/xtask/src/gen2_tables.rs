//! `cargo xtask gen2-tables --pokegold <dir> --pokecrystal <dir>`:
//! regenerate the static data tables in
//! `crates/pksave/src/gen2/data/generated/` from the two Gen 2
//! disassemblies, with the strict text parsing of [`crate::gen_tables`].
//!
//! Gold/Silver and Crystal share species, moves, types and items (the
//! generator checks this where it matters); their maps and event flags
//! differ and get a table each.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::charmap::Charmap;
use crate::gen_tables::{
    emit_str_array, emit_str_array_decl, parse_growth_constants, parse_li_list, parse_num, quoted,
    scan_consts, write_generated, AsmFile,
};
use crate::pins;

const NUM_POKEMON: usize = 251;
const NUM_MOVES: usize = 251;
/// Item id of TM01, right after the regular items.
const TM01: usize = 0xBF;

pub fn run(gold: &Path, crystal: &Path) {
    for (dir, file) in [(gold, "roms.sha1"), (crystal, "roms.sha1")] {
        assert!(
            dir.join(file).is_file(),
            "{} does not look like a pret checkout",
            dir.display()
        );
    }
    let out_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pksave/src/gen2/data/generated");
    fs::create_dir_all(&out_dir).unwrap_or_else(|e| panic!("create {}: {e}", out_dir.display()));

    let gold_src = format!("pret/pokegold @ {}", pins::POKEGOLD_SHA);
    let crystal_src = format!("pret/pokecrystal @ {}", pins::POKECRYSTAL_SHA);
    let charmap = Charmap::load(&crystal.join("constants/charmap.asm"));

    let species = gen_species(crystal, &charmap);
    assert_eq!(
        species,
        gen_species(gold, &charmap),
        "species tables differ between Gold and Crystal"
    );
    let moves = gen_moves(crystal, &charmap);
    assert_eq!(
        moves,
        gen_moves(gold, &charmap),
        "move tables differ between Gold and Crystal"
    );
    write_generated(&out_dir, "species.rs", &crystal_src, species);
    write_generated(&out_dir, "moves.rs", &crystal_src, moves);
    write_generated(
        &out_dir,
        "items.rs",
        &crystal_src,
        gen_items(crystal, &charmap),
    );
    write_generated(&out_dir, "types.rs", &crystal_src, gen_types(crystal));
    write_generated(
        &out_dir,
        "landmarks.rs",
        &crystal_src,
        gen_landmarks(crystal),
    );
    for (dir, source, game) in [
        (gold, &gold_src, "gold"),
        (crystal, &crystal_src, "crystal"),
    ] {
        write_generated(
            &out_dir,
            &format!("events_{game}.rs"),
            source,
            gen_events(dir),
        );
        write_generated(&out_dir, &format!("maps_{game}.rs"), source, gen_maps(dir));
    }
    println!("generated tables in {}", out_dir.display());
}

/// `POKé` instead of the `#` control character that prints it.
fn spell_out(name: &str) -> String {
    name.replace('#', "POKé")
}

/// `N percent (± N)?`, where the game's `percent` is `* 255 / 100`.
fn percent(expr: &str, ctx: &str) -> u8 {
    let (number, rest) = expr
        .split_once("percent")
        .unwrap_or_else(|| panic!("{ctx}: expected a percentage, got {expr:?}"));
    let base = parse_num(number, ctx) * 255 / 100;
    let rest = rest.trim();
    let value = match rest.split_at_checked(1) {
        None => base,
        Some(("+", n)) => base + parse_num(n, ctx),
        Some(("-", n)) => base - parse_num(n, ctx),
        Some(_) => panic!("{ctx}: unexpected {rest:?}"),
    };
    u8::try_from(value).unwrap_or_else(|_| panic!("{ctx}: {value} is not a byte"))
}

fn gender_ratio(dir: &Path, name: &str) -> u8 {
    let file = AsmFile::load(dir, "constants/pokemon_data_constants.asm");
    for (lineno, code) in file.code_lines() {
        let mut words = code.splitn(4, char::is_whitespace);
        if (words.next(), words.next()) != (Some("DEF"), Some(name)) {
            continue;
        }
        let ctx = file.ctx(lineno);
        let (_, value) = code
            .split_once("EQU")
            .unwrap_or_else(|| panic!("{ctx}: expected EQU"));
        return match value.trim() {
            "-1" => 0xFF,
            value => percent(value, &ctx),
        };
    }
    panic!("unknown gender ratio {name}");
}

fn type_consts(dir: &Path) -> Vec<(i64, String)> {
    let file = AsmFile::load(dir, "constants/type_constants.asm");
    scan_consts(&file, &|l| l.starts_with("DEF TYPES_END")).items
}

fn lookup(values: &[(i64, String)], name: &str, ctx: &str) -> u8 {
    let value = values
        .iter()
        .find(|(_, n)| n == name)
        .unwrap_or_else(|| panic!("{ctx}: unknown constant {name:?}"))
        .0;
    u8::try_from(value).unwrap_or_else(|_| panic!("{ctx}: {name} is not a byte"))
}

fn gen_species(dir: &Path, charmap: &Charmap) -> String {
    let consts_file = AsmFile::load(dir, "constants/pokemon_constants.asm");
    let consts = scan_consts(&consts_file, &|l| l.starts_with("DEF NUM_POKEMON")).items;
    assert_eq!(consts.len(), NUM_POKEMON, "NUM_POKEMON changed");
    let types = type_consts(dir);
    let growth = parse_growth_constants(dir);

    let names_file = AsmFile::load(dir, "data/pokemon/names.asm");
    let names: Vec<String> = names_file
        .code_lines()
        .filter_map(|(lineno, code)| {
            let ctx = names_file.ctx(lineno);
            code.strip_prefix("dname ")
                .map(|rest| charmap.normalize(&quoted(rest, &ctx), &ctx))
        })
        .take(NUM_POKEMON)
        .collect();
    assert_eq!(names.len(), NUM_POKEMON, "PokemonNames length changed");

    let list = AsmFile::load(dir, "data/pokemon/base_stats.asm");
    let files: Vec<String> = list
        .code_lines()
        .filter_map(|(lineno, code)| {
            code.strip_prefix("INCLUDE ")
                .map(|rest| quoted(rest, &list.ctx(lineno)))
        })
        .collect();
    assert_eq!(files.len(), NUM_POKEMON, "base_stats.asm include count");

    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(
        w,
        "//! Species tables. A Gen 2 species id is its National Dex number.\n\n\
         use crate::gen2::data::BaseStats;\n\n\
         /// English species names by species id (1-251); `[0]` unused."
    );
    let mut all_names = vec![String::new()];
    all_names.extend(names.iter().cloned());
    emit_str_array(w, "SPECIES_NAMES", &all_names);
    let _ = writeln!(
        w,
        "\n/// Base stats by species id (1-251); `[0]` unused (all zero).\n\
         pub static BASE_STATS: [BaseStats; {}] = [\n    BaseStats::NONE,",
        NUM_POKEMON + 1
    );
    for (i, rel) in files.iter().enumerate() {
        let file = AsmFile::load(dir, rel);
        // The `db`/`dn` lines are positional, as commented in the files.
        let rows: Vec<(String, Vec<String>)> = file
            .code_lines()
            .filter_map(|(lineno, code)| {
                let rest = code.strip_prefix("db ").or(code.strip_prefix("dn "))?;
                let fields = rest.split(',').map(|f| f.trim().to_string()).collect();
                Some((file.ctx(lineno), fields))
            })
            .collect();
        assert_eq!(rows.len(), 12, "{rel}: expected 12 db/dn lines");
        assert_eq!(rows[0].1[0], consts[i].1, "{rel}: out of species order");
        let num = |row: usize, field: usize| -> u8 {
            let (ctx, fields) = &rows[row];
            u8::try_from(parse_num(&fields[field], ctx))
                .unwrap_or_else(|_| panic!("{ctx}: not a byte"))
        };
        assert_eq!(rows[1].1.len(), 6, "{}: expected 6 stats", rows[1].0);
        let _ = writeln!(
            w,
            "    // {} {}\n    BaseStats {{ hp: {}, attack: {}, defense: {}, speed: {}, \
             sp_attack: {}, sp_defense: {}, type1: {}, type2: {}, catch_rate: {}, \
             gender_ratio: {}, hatch_cycles: {}, growth_rate: {} }},",
            i + 1,
            names[i],
            num(1, 0),
            num(1, 1),
            num(1, 2),
            num(1, 3),
            num(1, 4),
            num(1, 5),
            lookup(&types, &rows[2].1[0], &rows[2].0),
            lookup(&types, &rows[2].1[1], &rows[2].0),
            num(3, 0),
            gender_ratio(dir, &rows[6].1[0]),
            num(8, 0),
            growth[&rows[10].1[0]],
        );
    }
    let _ = writeln!(w, "];");
    out
}

fn gen_moves(dir: &Path, charmap: &Charmap) -> String {
    let types = type_consts(dir);
    let names = parse_li_list(&AsmFile::load(dir, "data/moves/names.asm"), charmap);
    assert_eq!(names.len(), NUM_MOVES, "MoveNames length changed");
    let file = AsmFile::load(dir, "data/moves/moves.asm");
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(
        w,
        "//! Move table indexed by move id (0 = none, 1-251 real moves).\n\n\
         use crate::gen2::data::MoveInfo;\n\n\
         /// Moves by id.\n\
         pub static MOVES: [MoveInfo; {}] = [\n    \
         MoveInfo {{ name: \"\", power: 0, type_: 0, pp: 0 }},",
        NUM_MOVES + 1
    );
    let mut count = 0;
    for (lineno, code) in file.code_lines() {
        let Some(rest) = code.strip_prefix("move ") else {
            continue;
        };
        let ctx = file.ctx(lineno);
        let fields: Vec<&str> = rest.split(',').map(str::trim).collect();
        assert_eq!(fields.len(), 7, "{ctx}: expected 7 move fields");
        let _ = writeln!(
            w,
            "    MoveInfo {{ name: {:?}, power: {}, type_: {}, pp: {} }},",
            names[count],
            parse_num(fields[2], &ctx),
            lookup(&types, fields[3], &ctx),
            parse_num(fields[5], &ctx),
        );
        count += 1;
    }
    assert_eq!(count, NUM_MOVES, "Moves table length changed");
    let _ = writeln!(w, "];");
    out
}

fn gen_types(dir: &Path) -> String {
    let types = type_consts(dir);
    let mut names = vec![String::new(); 28];
    for (id, name) in &types {
        // BIRD is a leftover no species or move uses.
        if name != "BIRD" {
            names[*id as usize] = match name.as_str() {
                "CURSE_TYPE" => "???".to_string(),
                name => name.trim_end_matches("_TYPE").to_string(),
            };
        }
    }
    let mut out = String::from(
        "//! Type names indexed by Gen 2 type id.\n\n\
         /// Type names by id (`\"\"` for unused ids). `???` is Curse's own type.\n",
    );
    emit_str_array(&mut out, "TYPE_NAMES", &names);
    out
}

fn gen_items(dir: &Path, charmap: &Charmap) -> String {
    // Regular items up to NUM_ITEMS; `ITEM_xx` constants are unused ids.
    let file = AsmFile::load(dir, "constants/item_constants.asm");
    let consts = scan_consts(&file, &|l| l.starts_with("DEF NUM_ITEMS")).items;
    assert_eq!(consts.len(), TM01, "NUM_ITEMS changed");
    let raw_names = parse_li_list(&AsmFile::load(dir, "data/items/names.asm"), charmap);
    let mut names = vec![String::new(); 256];
    for (id, constant) in consts.iter().skip(1) {
        if !constant.starts_with("ITEM_") {
            names[*id as usize] = spell_out(&raw_names[*id as usize - 1]);
        }
    }

    // TMs and HMs, with the move they teach.
    let move_consts = scan_consts(&AsmFile::load(dir, "constants/move_constants.asm"), &|l| {
        l.starts_with("DEF NUM_ATTACKS")
    })
    .items;
    let move_names = parse_li_list(&AsmFile::load(dir, "data/moves/names.asm"), charmap);
    let (mut id, mut tm, mut hm) = (TM01, 0, 0);
    let mut tm_hm_items = Vec::new();
    for (lineno, code) in file.code_lines() {
        let ctx = file.ctx(lineno);
        let mut words = code.split_whitespace();
        let (kind, name) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
        let label = match kind {
            "add_tm" => {
                tm += 1;
                format!("TM{tm:02}")
            }
            "add_hm" => {
                hm += 1;
                format!("HM{hm:02}")
            }
            // Unused ids between the TMs.
            "const" if tm > 0 && hm == 0 && name.starts_with("ITEM_") => {
                id += 1;
                continue;
            }
            _ => continue,
        };
        let teaches = usize::from(lookup(&move_consts, name, &ctx));
        names[id] = format!("{label} {}", move_names[teaches - 1]);
        tm_hm_items.push(id as u8);
        id += 1;
    }
    assert_eq!((tm, hm), (50, 7), "TM/HM count changed");

    // Pocket of every item, from the last-but-two field of its attributes.
    let attributes = AsmFile::load(dir, "data/items/attributes.asm");
    let mut pockets = vec!["None"; 256];
    let mut id = 0;
    for (lineno, code) in attributes.code_lines() {
        let Some(rest) = code.strip_prefix("item_attribute ") else {
            continue;
        };
        id += 1;
        let ctx = attributes.ctx(lineno);
        if id >= 256 || names[id].is_empty() {
            continue;
        }
        pockets[id] = match rest.split(',').nth(4).map(str::trim) {
            Some("ITEM") => "Items",
            Some("KEY_ITEM") => "KeyItems",
            Some("BALL") => "Balls",
            Some("TM_HM") => "TmHm",
            other => panic!("{ctx}: unexpected pocket {other:?}"),
        };
    }

    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(
        w,
        "//! Item tables indexed by item id. Names are Crystal's; Gold and\n\
         //! Silver lack CLEAR BELL, GS BALL, BLUE CARD and EGG TICKET.\n\n\
         use crate::gen2::data::Pocket;\n\n\
         /// Item names by id (`\"\"` for unused ids)."
    );
    emit_str_array(w, "ITEM_NAMES", &names);
    let _ = writeln!(
        w,
        "\n/// The bag pocket of each item.\npub const ITEM_POCKETS: [Pocket; 256] = ["
    );
    for pocket in pockets {
        let _ = writeln!(w, "    Pocket::{pocket},");
    }
    let _ = writeln!(
        w,
        "];\n\n/// Item ids of TM01-TM50 and HM01-HM07, in the order of the TM/HM pocket.\n\
         pub const TM_HM_ITEMS: [u8; {}] = {tm_hm_items:?};",
        tm_hm_items.len()
    );
    out
}

fn gen_landmarks(dir: &Path) -> String {
    let file = AsmFile::load(dir, "constants/landmark_constants.asm");
    let scan = scan_consts(&file, &|l| l.starts_with("DEF NUM_LANDMARKS"));
    let mut names = vec![String::new(); scan.final_value as usize];
    for (id, name) in &scan.items {
        names[*id as usize] = name.trim_start_matches("LANDMARK_").to_string();
    }
    let mut out = String::from(
        "//! Landmark names, for where a Pokémon was caught (Crystal only).\n\n\
         /// Landmark constants by id.\n",
    );
    emit_str_array(&mut out, "LANDMARK_NAMES", &names);
    out
}

fn gen_events(dir: &Path) -> String {
    let file = AsmFile::load(dir, "constants/event_flags.asm");
    let scan = scan_consts(&file, &|l| l.starts_with("DEF NUM_EVENTS"));
    assert_eq!(scan.final_value, 2048, "NUM_EVENTS changed");
    let mut names = vec![String::new(); scan.final_value as usize];
    for (bit, name) in &scan.items {
        assert!(name.starts_with("EVENT_"), "unexpected event {name}");
        names[*bit as usize] = name.clone();
    }
    let mut out = String::from(
        "//! Event flag names indexed by `wEventFlags` bit number.\n\n\
         /// `EVENT_*` names by bit number (`\"\"` for unnamed bits).\n",
    );
    emit_str_array_decl(&mut out, "static", "EVENT_FLAG_NAMES", &names);
    out
}

fn gen_maps(dir: &Path) -> String {
    let file = AsmFile::load(dir, "constants/map_constants.asm");
    let mut out = String::from(
        "//! Every map, by map group and number.\n\n\
         use crate::gen2::data::MapInfo;\n\n\
         /// Maps in id order.\npub static MAPS: &[MapInfo] = &[\n",
    );
    let (mut group, mut number, mut total) = (0, 0, 0);
    for (lineno, code) in file.code_lines() {
        if code.starts_with("newgroup ") {
            group += 1;
            number = 0;
        } else if let Some(rest) = code.strip_prefix("map_const ") {
            let ctx = file.ctx(lineno);
            let fields: Vec<&str> = rest.split(',').map(str::trim).collect();
            number += 1;
            total += 1;
            let _ = writeln!(
                out,
                "    MapInfo {{ group: {group}, number: {number}, name: {:?}, width: {}, height: {} }},",
                fields[0],
                parse_num(fields[1], &ctx),
                parse_num(fields[2], &ctx),
            );
        }
    }
    assert_eq!(group, 26, "map group count changed");
    assert!(total > 300, "suspiciously few maps ({total})");
    out.push_str("];\n");
    out
}
