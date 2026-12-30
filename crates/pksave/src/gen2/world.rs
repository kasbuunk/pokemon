//! Position, places to fly to, event flags and Crystal's GS Ball.

use super::data::generated::{events_crystal, events_gold, maps_crystal, maps_gold};
use super::data::MapInfo;
use super::save::{SaveFile, Version};

/// Number of event flags.
pub const NUM_EVENTS: usize = 2048;
/// `GS_BALL_AVAILABLE`.
const GS_BALL_AVAILABLE: u8 = 0x0B;

/// Bytes per entry of `wObjectStructs` and `wMapObjects`.
const OBJECT_STRUCT_LEN: usize = 0x28;
const NUM_OBJECT_STRUCTS: usize = 13;
const MAP_OBJECT_LEN: usize = 0x10;
const NUM_MAP_OBJECTS: usize = 16;
/// `wCmdQueue`: four entries of six bytes.
const CMD_QUEUE_LEN: usize = 24;

/// A place the player can fly to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlyPoint {
    /// Display name.
    pub name: &'static str,
    /// Its bit in `wVisitedSpawns`.
    pub spawn: usize,
    /// Map it is on, by constant name.
    pub map: &'static str,
    /// Where one lands.
    pub x: u8,
    /// Where one lands.
    pub y: u8,
}

const fn fly(name: &'static str, spawn: usize, map: &'static str, x: u8, y: u8) -> FlyPoint {
    FlyPoint {
        name,
        spawn,
        map,
        x,
        y,
    }
}

/// All fly points, Johto first, from `data/maps/flypoints.asm` and
/// `spawn_points.asm`.
pub const FLY_POINTS: [FlyPoint; 24] = [
    fly("New Bark Town", 14, "NEW_BARK_TOWN", 13, 6),
    fly("Cherrygrove City", 15, "CHERRYGROVE_CITY", 29, 4),
    fly("Violet City", 16, "VIOLET_CITY", 31, 26),
    fly("Azalea Town", 18, "AZALEA_TOWN", 15, 10),
    fly("Goldenrod City", 20, "GOLDENROD_CITY", 15, 28),
    fly("Ecruteak City", 22, "ECRUTEAK_CITY", 23, 28),
    fly("Olivine City", 21, "OLIVINE_CITY", 13, 22),
    fly("Cianwood City", 19, "CIANWOOD_CITY", 23, 44),
    fly("Mahogany Town", 23, "MAHOGANY_TOWN", 15, 14),
    fly("Lake of Rage", 24, "LAKE_OF_RAGE", 21, 29),
    fly("Blackthorn City", 25, "BLACKTHORN_CITY", 21, 30),
    fly("Mt. Silver", 26, "SILVER_CAVE_OUTSIDE", 23, 20),
    fly("Pallet Town", 2, "PALLET_TOWN", 5, 6),
    fly("Viridian City", 3, "VIRIDIAN_CITY", 23, 26),
    fly("Pewter City", 4, "PEWTER_CITY", 13, 26),
    fly("Cerulean City", 5, "CERULEAN_CITY", 19, 22),
    fly("Vermilion City", 7, "VERMILION_CITY", 9, 6),
    fly("Rock Tunnel", 6, "ROUTE_10_NORTH", 11, 2),
    fly("Lavender Town", 8, "LAVENDER_TOWN", 5, 6),
    fly("Celadon City", 10, "CELADON_CITY", 29, 10),
    fly("Saffron City", 9, "SAFFRON_CITY", 9, 30),
    fly("Fuchsia City", 11, "FUCHSIA_CITY", 19, 28),
    fly("Cinnabar Island", 12, "CINNABAR_ISLAND", 11, 12),
    fly("Indigo Plateau", 13, "ROUTE_23", 9, 6),
];

/// Where the player stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// Map group.
    pub group: u8,
    /// Map number in the group.
    pub number: u8,
    /// Steps from the left edge.
    pub x: u8,
    /// Steps from the top edge.
    pub y: u8,
}

impl SaveFile {
    /// Every map of this version.
    pub fn maps(&self) -> &'static [MapInfo] {
        match self.version() {
            Version::GoldSilver => maps_gold::MAPS,
            Version::Crystal => maps_crystal::MAPS,
        }
    }

    /// Look up a map.
    pub fn map_info(&self, group: u8, number: u8) -> Option<&'static MapInfo> {
        self.maps()
            .iter()
            .find(|m| m.group == group && m.number == number)
    }

    /// Where the player stands.
    pub fn position(&self) -> Position {
        let [group, number, y, x] = self.array_at(self.layout().map_group);
        Position {
            group,
            number,
            x,
            y,
        }
    }

    /// Put the player somewhere else, on foot.
    ///
    /// On CONTINUE the game takes the people on the map from the save,
    /// not from the ROM. Those of the old map would be standing around in
    /// the new one, so they are removed: the map is empty until the
    /// player leaves it and comes back.
    pub fn warp_to(&mut self, to: Position) {
        let layout = self.layout();
        self.put(layout.map_group, &[to.group, to.number, to.y, to.x]);
        // The player's own object counts from four steps off the map.
        let (x, y) = (to.x.wrapping_add(4), to.y.wrapping_add(4));
        let player = layout.object_structs;
        // MapX, MapY, LastMapX, LastMapY, InitX, InitY.
        self.put(player + 0x10, &[x, y, x, y, x, y]);
        self.put(layout.map_objects + 2, &[y, x]);
        self.put(
            player + OBJECT_STRUCT_LEN,
            &[0; OBJECT_STRUCT_LEN * (NUM_OBJECT_STRUCTS - 1)],
        );
        for i in 1..NUM_MAP_OBJECTS {
            let mut empty = [0; MAP_OBJECT_LEN];
            // `ClearObjectStructs` marks an object without a struct.
            empty[0] = 0xFF;
            self.put(layout.map_objects + i * MAP_OBJECT_LEN, &empty);
        }
        self.put(layout.object_follow, &[0xFF, 0xFF]);
        self.put(layout.cmd_queue, &[0; CMD_QUEUE_LEN]);
        self.put(layout.player_state, &[0]);
    }

    /// Whether the player can fly to `point`.
    pub fn can_fly_to(&self, point: &FlyPoint) -> bool {
        self.bit_at(self.layout().visited_spawns, point.spawn)
    }

    /// Add or remove a place to fly to.
    pub fn set_can_fly_to(&mut self, point: &FlyPoint, value: bool) {
        self.put_bit(self.layout().visited_spawns, point.spawn, value);
    }

    /// Names of the event flags by number, `""` where there is none.
    pub fn event_names(&self) -> &'static [&'static str; NUM_EVENTS] {
        match self.version() {
            Version::GoldSilver => &events_gold::EVENT_FLAG_NAMES,
            Version::Crystal => &events_crystal::EVENT_FLAG_NAMES,
        }
    }

    /// Whether event `i` happened.
    pub fn event(&self, i: usize) -> bool {
        i < NUM_EVENTS && self.bit_at(self.layout().event_flags, i)
    }

    /// Set or clear event `i`.
    pub fn set_event(&mut self, i: usize, value: bool) {
        if i < NUM_EVENTS {
            self.put_bit(self.layout().event_flags, i, value);
        }
    }

    /// Whether the GS Ball waits at the Goldenrod Pokémon Center, which
    /// starts the Celebi event; `None` in Gold and Silver. Only a mobile
    /// phone service in Japan could set this.
    pub fn gs_ball_available(&self) -> Option<bool> {
        let [main, _] = self.layout().gs_ball?;
        Some(self.u8_at(main) == GS_BALL_AVAILABLE)
    }

    /// Make the GS Ball available, or not. Does nothing in Gold and
    /// Silver.
    pub fn set_gs_ball_available(&mut self, value: bool) {
        let byte = if value { GS_BALL_AVAILABLE } else { 0 };
        for at in self.layout().gs_ball.into_iter().flatten() {
            self.put(at, &[byte]);
        }
    }
}
