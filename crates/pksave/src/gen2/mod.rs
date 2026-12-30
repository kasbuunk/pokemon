//! Generation 2 (Gold/Silver/Crystal) battery saves.
//!
//! Gold and Silver share one layout, Crystal has another; every offset
//! lives in [`offsets::Layout`]. Unlike Gen 1 the editing API is by
//! value: [`SaveFile::mon`](save::SaveFile::mon) copies a Pokémon out as
//! a [`mon::Mon`] and [`SaveFile::set_mon`](save::SaveFile::set_mon)
//! writes it back verbatim apart from what was changed.

mod blank;
pub mod data;
pub mod hof;
pub mod items;
pub mod mon;
pub mod offsets;
pub mod save;
pub mod storage;
pub mod text;
pub mod trainer;
pub mod validate;
pub mod world;
