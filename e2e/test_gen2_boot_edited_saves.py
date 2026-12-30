"""Boot every Gen 2 save the editor produced in a real Gold, Silver or
Crystal under PyBoy, CONTINUE, and verify the game loaded exactly what the
fixture generator wrote.

Do not put `wGameTimeFrames` in `expected_wram`, nor `wGameTimeSeconds` unless
the save's frame count is low: in Gold and Silver the "play time is running"
flag (`wGameTimerPaused`) is part of the save, so the clock already advances
about 12 frames while the game is still busy loading.

Driven by fixtures-gen2/fixtures.json. Without that manifest the whole
module is skipped, so the Gen 1 suite runs on its own.
"""

import json
import shutil

import pytest

import gb2
from conftest import E2E_DIR

FIXTURES_DIR = E2E_DIR / "fixtures-gen2"
MANIFEST_PATH = FIXTURES_DIR / "fixtures.json"

if not MANIFEST_PATH.is_file():
    pytest.skip(
        f"no Gen 2 fixtures: {MANIFEST_PATH} does not exist (generate it with xtask)",
        allow_module_level=True,
    )

FIXTURES = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))["fixtures"]
#: One fixture per game, for the checks that are about the harness itself.
ONE_PER_GAME = list({entry["game"]: entry for entry in reversed(FIXTURES)}.values())


@pytest.fixture
def boot(tmp_path):
    """Returns a function that starts `entry`'s game with its save; `edit`
    may modify the save bytes and gets the game's symbols."""
    games = []

    def start(entry, edit=None):
        try:
            rom, sym = gb2.rom_path(entry["game"]), gb2.sym_path(entry["game"])
        except FileNotFoundError as error:
            pytest.fail(str(error), pytrace=False)
        rom_copy, sav_copy = tmp_path / rom.name, tmp_path / entry["file"]
        shutil.copy(rom, rom_copy)
        data = bytearray((FIXTURES_DIR / entry["file"]).read_bytes())
        assert len(data) >= gb2.SRAM_SIZE, f"{entry['file']} is too short"
        if edit is not None:
            edit(data, gb2.parse_sym(sym))
        sav_copy.write_bytes(data)
        games.append(gb2.Gen2Game(rom_copy, sav_copy, sym))
        return games[-1]

    yield start
    for game in games:
        game.close()


@pytest.mark.parametrize("entry", FIXTURES, ids=lambda e: e["file"])
def test_boot_fixture(entry, boot, artifacts_dir):
    name = entry["file"]
    game = boot(entry)
    try:
        game.continue_game()
    except gb2.BootTimeout:
        game.screenshot(artifacts_dir / f"{name}.boot-failed.png")
        raise

    problems = wram_mismatches(game, entry["expected_wram"])
    if game.used_backup:
        problems.insert(0, "main checksum is wrong, the game loaded the backup copy")
    if problems:
        pytest.fail(
            f"{name}: game accepted the save but something is wrong:\n  "
            + "\n  ".join(problems)
        )

    game.run_frames(600)
    if not game.is_alive():
        game.screenshot(artifacts_dir / f"{name}.overworld-dead.png")
        pytest.fail(f"{name}: overworld engine died after CONTINUE")


@pytest.mark.parametrize("entry", ONE_PER_GAME, ids=lambda e: e["game"])
def test_corrupt_save_is_rejected(entry, boot):
    """The harness must notice a refused save: break both checksums."""

    def corrupt(data, symbols):
        for label in ("sChecksum", "sBackupChecksum"):
            bank, addr = symbols[label]
            data[bank * 0x2000 + addr - 0xA000] ^= 0xFF

    with pytest.raises(gb2.SaveRejected, match="checksums are both wrong"):
        boot(entry, corrupt).continue_game()


def wram_mismatches(game, expected_wram):
    """Compare every {label, offset, bytes} expectation with WRAM as it was
    right after the save had been loaded."""
    problems = []
    for item in expected_wram:
        want = bytes.fromhex(item["bytes"])
        got = game.read_loaded(item["label"], item["offset"], len(want))
        if got != want:
            problems.append(
                f"{item['label']}+{item['offset']}: "
                f"expected {want.hex()}, got {got.hex()}"
            )
    return problems
