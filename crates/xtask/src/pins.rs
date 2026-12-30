//! Pinned versions of external verification inputs. CI reads these values;
//! bumping them is a deliberate PR that re-runs table generation and e2e.

/// pret/pokered commit the data tables and offsets are generated from.
/// A build of this commit reproduces retail Pokémon Red byte-for-byte.
pub const POKERED_SHA: &str = "1e96034092686d006e863cace09e87273051a3d8";

/// SHA-1 of the ROM that commit builds (must match pokered's roms.sha1).
pub const POKERED_ROM_SHA1: &str = "ea9bcae617fdf159b045185467ae58b2e4a48b9a";

/// RGBDS release used to assemble it.
pub const RGBDS_VERSION: &str = "1.0.1";

/// pret/pokegold commit for the Gold and Silver tables and offsets.
pub const POKEGOLD_SHA: &str = "d82abcc4064b6b6718eb6f6cd9b837217815adc3";

/// SHA-1 of the Gold ROM that commit builds (retail).
pub const POKEGOLD_ROM_SHA1: &str = "d8b8a3600a465308c9953dfa04f0081c05bdcb94";

/// SHA-1 of the Silver ROM that commit builds (retail).
pub const POKESILVER_ROM_SHA1: &str = "49b163f7e57702bc939d642a18f591de55d92dae";

/// pret/pokecrystal commit for the Crystal tables and offsets.
pub const POKECRYSTAL_SHA: &str = "cd787f948bdf0d9b3ecf63912e98511fe5c96d66";

/// SHA-1 of the Crystal ROM that commit builds (retail).
pub const POKECRYSTAL_ROM_SHA1: &str = "f4cd194bdee0d04ca4eac29e09b8e4e9d818c133";
