//! The Gen 1 memory map as the hex view colors it.

use pksave::gen1::offsets;

use crate::screens::hex::Region;

/// What Gen 1 keeps in each kind of region.
pub fn region_name(region: Region) -> &'static str {
    match region {
        Region::Bank0 => "bank 0 (HoF, unchecksummed)",
        Region::MainData => "main data (checksummed)",
        Region::Party => "party",
        Region::CurrentBox => "current box (working copy)",
        Region::Checksum => "checksum bytes",
        Region::BoxBank => "box banks 2-3",
        Region::Other => "tail / padding",
    }
}

/// Region of a file offset. Most specific wins (party and the current
/// box live inside the main checksummed region).
pub fn region_of(offset: usize) -> Region {
    let in_ = |start: usize, len: usize| (start..start + len).contains(&offset);
    if offset == offsets::MAIN_CHECKSUM
        || in_(offsets::BANK2_ALL_BOXES_CHECKSUM, 7)
        || in_(offsets::BANK3_ALL_BOXES_CHECKSUM, 7)
    {
        Region::Checksum
    } else if in_(offsets::PARTY, offsets::PARTY_LEN) {
        Region::Party
    } else if in_(offsets::CURRENT_BOX, offsets::BOX_LEN) {
        Region::CurrentBox
    } else if (offsets::CHECKSUM_REGION_START..=offsets::CHECKSUM_REGION_END).contains(&offset) {
        Region::MainData
    } else if offset < offsets::BANK_SIZE {
        Region::Bank0
    } else if in_(offsets::BANK2_BOXES, offsets::BANK_SIZE * 2) && offset < offsets::SRAM_SIZE {
        Region::BoxBank
    } else {
        Region::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_are_classified() {
        assert_eq!(region_of(0x0000), Region::Bank0);
        assert_eq!(region_of(offsets::HALL_OF_FAME), Region::Bank0);
        assert_eq!(region_of(offsets::PLAYER_NAME), Region::MainData);
        assert_eq!(region_of(offsets::PARTY), Region::Party);
        assert_eq!(region_of(offsets::CURRENT_BOX), Region::CurrentBox);
        assert_eq!(region_of(offsets::MAIN_CHECKSUM), Region::Checksum);
        assert_eq!(
            region_of(offsets::BANK2_ALL_BOXES_CHECKSUM),
            Region::Checksum
        );
        assert_eq!(
            region_of(offsets::BANK2_ALL_BOXES_CHECKSUM + 6),
            Region::Checksum
        );
        assert_eq!(
            region_of(offsets::BANK3_ALL_BOXES_CHECKSUM + 6),
            Region::Checksum
        );
        assert_eq!(region_of(offsets::BANK2_BOXES), Region::BoxBank);
        assert_eq!(region_of(offsets::BANK3_BOXES), Region::BoxBank);
        assert_eq!(region_of(offsets::SRAM_SIZE), Region::Other);
        // The gap between the main region and bank 2.
        assert_eq!(region_of(0x3600), Region::Other);
    }
}
