"""Play the game: withdraw the first Pokémon of the current box through
BILL's PC and check that the engine derives its level from experience.

The level byte of the boxed Pokémon is overwritten with a wrong value first,
so a level merely copied from the box would show. Any fixture works that
starts in the bedroom, with one to five Pokémon in the party and at least one
in the current box; without such a fixture the test is skipped.

The bedroom PC has no BILL's PC, so the staircase is redirected to the
Cherrygrove Pokémon Center by changing the pending warp.
"""

import itertools

import pytest

import gb2
from test_gen2_boot_edited_saves import FIXTURES, boot  # noqa: F401 (fixture)

CHERRYGROVE_POKECENTER_1F = (26, 5)
WRONG_LEVEL = 1

#: Offsets in box_struct / party_struct (macros/ram.asm).
MON_EXP = 8
MON_LEVEL = 31
PARTYMON_STRUCT_LENGTH = 48


@pytest.mark.parametrize("entry", FIXTURES, ids=lambda e: e["file"])
def test_withdrawal_level_comes_from_experience(entry, boot, artifacts_dir):  # noqa: F811
    game = boot(entry)
    game.continue_game()
    party = game.read("wPartyCount")[0]
    if game.map_id() != gb2.PLAYERS_HOUSE_2F or not 1 <= party <= 5:
        pytest.skip("needs a save in the bedroom with 1 to 5 party Pokémon")
    if game.read("sBoxCount")[0] == 0:
        pytest.skip("the current box is empty")

    species = game.read("sBoxMon1Species")[0]
    exp = int.from_bytes(game.read("sBoxMon1Exp", 0, 3), "big")
    expected = level_from_exp(game, species, exp)
    assert expected != WRONG_LEVEL, "the boxed Pokémon must be above level 1"
    game.write("sBoxMon1Level", [WRONG_LEVEL])

    try:
        go_to_pokecenter_pc(game)
        withdraw_first(game)
    except gb2.BootTimeout:
        game.screenshot(artifacts_dir / f"{entry['file']}.withdrawal.png")
        raise

    mon = game.read("wPartyMon1", party * PARTYMON_STRUCT_LENGTH, PARTYMON_STRUCT_LENGTH)
    assert game.read("wPartyCount")[0] == party + 1
    assert mon[0] == species
    assert int.from_bytes(mon[MON_EXP : MON_EXP + 3], "big") == exp
    assert mon[MON_LEVEL] == expected


def level_from_exp(game, species, exp):
    """The level for `exp`, using the ROM's own growth-rate table:
    a/b*n^3 + c*n^2 + d*n - e, with c in sign-magnitude form."""

    def rom(label, offset, length=1):
        bank, addr = game.symbols[label]
        start = addr + offset
        return bytes(game.pyboy.memory[bank, a] for a in range(start, start + length))

    # BaseData entries are 32 bytes; the growth rate is byte 22.
    growth = rom("BaseData", (species - 1) * 32 + 22)[0]
    ratio, c, d, e = rom("GrowthRates", growth * 4, 4)
    a, b = ratio >> 4, ratio & 0xF
    c = -(c & 0x7F) if c & 0x80 else c
    level = 1
    while level < 100:
        n = level + 1
        if a * n**3 // b + c * n**2 + d * n - e > exp:
            break
        level = n
    return level


def go_to_pokecenter_pc(game):
    def redirect(_):
        # wNextWarp, wNextMapGroup, wNextMapNumber
        game.write("wNextWarp", [1, *CHERRYGROVE_POKECENTER_1F])

    def arrived():
        return game.map_id() == CHERRYGROVE_POKECENTER_1F

    game.on("EnterMapWarp", redirect)
    # Around the table, along the free row, then up the staircase.
    game.walk_to(game.player_pos()[0], 2)
    game.walk_to(7, 2)
    game.walk_to(7, 0, stop=arrived)
    game.wait_until(arrived, "the Pokémon Center")
    game.run_frames(90)
    game.walk_to(3, 4)
    game.walk_to(9, 4)
    game.walk_to(9, 2)


def withdraw_first(game):
    """Face the PC, then A all the way: turn on, BILL's PC, WITHDRAW, the
    first Pokémon, WITHDRAW. Each is the default choice."""
    opened = game.hook("PokemonCenterPC")
    presses = itertools.cycle(("up", "a"))
    game.wait_until(lambda: opened, "the PC", press=lambda: next(presses))
    party = game.read("wPartyCount")[0]
    game.wait_until(
        lambda: game.read("wPartyCount")[0] > party, "the withdrawal", press="a"
    )
    # The count goes up first; the menu runs again once all is written.
    listed = game.hook("_WithdrawPKMN.Joypad")
    seen = len(listed)
    game.wait_until(lambda: len(listed) > seen, "the box list")
