"""PyBoy helpers for the Gen 2 suite: boot Gold/Silver/Crystal with an
injected `.sav`, CONTINUE into the overworld, read banked WRAM by label.

The Gen 1 counterpart is gb.py; RAM injection works the same way (see its
module docstring: the 32 KiB `.sav` is the raw MBC3 RAM dump). What differs:

- WRAM is banked on the CGB, so every access to $D000-$DFFF (and to SRAM)
  goes through the bank the .sym file gives for the label.
- The cartridge has a clock. PyBoy keeps it outside the RAM dump, so a fresh
  emulator starts at day 0, 00:00:00, running, and the games accept that.
  They only ask to reset the clock when `sRTCStatusFlags` in the save (or a
  halted/overflowed clock at boot) says so; `continue_game` answers that.
- A save is judged twice. At power-on `TryLoadSaveData` only looks at the two
  check values, which decides whether CONTINUE is offered at all. The
  checksum is verified later, by `TryLoadSaveFile`, once CONTINUE is chosen;
  if the main copy fails the backup copy is loaded silently instead.

Labels and flow: pokegold / pokecrystal engine/menus/{intro_menu,save}.asm.
"""

import os
from pathlib import Path

from pyboy import PyBoy

from gb import BootTimeout, parse_sym

GAMES = ("gold", "silver", "crystal")

SRAM_SIZE = 0x8000

#: (group, number) of PLAYERS_HOUSE_2F, the bedroom (constants/map_constants.asm).
PLAYERS_HOUSE_2F = (24, 7)

#: StartMenu.Items index of SAVE (engine/menus/start_menu.asm).
STARTMENUITEM_SAVE = 4


class SaveRejected(BootTimeout):
    """The game refused the save: CONTINUE is not offered, or choosing it
    ended in "The save file is corrupted!"."""


def rom_path(game):
    return _env_path(f"POKE{game.upper()}_ROM")


def sym_path(game):
    return _env_path(f"POKE{game.upper()}_SYM")


def _env_path(name):
    value = os.environ.get(name)
    if not value:
        raise FileNotFoundError(f"{name} is not set")
    path = Path(value)
    if not path.is_file():
        raise FileNotFoundError(f"{name} points to a missing file: {path}")
    return path


class Gen2Game:
    """A running Gold, Silver or Crystal with a symbol table.

    `save=None` boots a cartridge with blank RAM (for a NEW GAME). `rom`
    should be a copy in a scratch directory, as PyBoy looks for files next
    to it.
    """

    def __init__(self, rom, save, symbols_file):
        self.symbols = parse_sym(symbols_file)
        self._hooks = {}
        self._snapshot = None
        ram = open(save, "rb") if save is not None else None
        try:
            # sound_emulated: the engine waits on its own audio state (see gb.py).
            self.pyboy = PyBoy(
                str(rom),
                window="null",
                cgb=True,
                sound_emulated=True,
                sound_volume=0,
                ram_file=ram,
            )
        finally:
            if ram is not None:
                ram.close()
        self.pyboy.set_emulation_speed(0)
        self.map_loops = self.hook("HandleMap")

    def close(self):
        # save=False: never write RAM back next to the ROM.
        self.pyboy.stop(save=False)

    # -- memory ----------------------------------------------------------

    def _resolve(self, label, offset):
        bank, addr = self.symbols[label]
        return bank, addr + offset

    def _read_at(self, bank, start, length):
        mem = self.pyboy.memory
        if 0xD000 <= start < 0xE000 or 0xA000 <= start < 0xC000:
            # Byte by byte: PyBoy rejects a slice that ends exactly at the end
            # of a bank.
            return bytes(mem[bank, addr] for addr in range(start, start + length))
        return bytes(mem[start : start + length])

    def read(self, label, offset=0, length=1):
        """Current memory at symbol `label` + `offset`, in the label's bank."""
        bank, start = self._resolve(label, offset)
        return self._read_at(bank, start, length)

    def write(self, label, data, offset=0):
        """Write `data` at symbol `label` + `offset`, in the label's bank."""
        bank, start = self._resolve(label, offset)
        banked = 0xD000 <= start < 0xE000 or 0xA000 <= start < 0xC000
        for i, byte in enumerate(data):
            if banked:
                self.pyboy.memory[bank, start + i] = byte
            else:
                self.pyboy.memory[start + i] = byte

    def read_loaded(self, label, offset=0, length=1):
        """Like `read`, but from the snapshot taken at the instant the save
        had been loaded, before the engine changed anything (it moves the
        roaming Pokémon, updates the clock, runs the map setup, ...)."""
        if self._snapshot is None:
            raise RuntimeError("no save has been loaded yet")
        bank, start = self._resolve(label, offset)
        if 0xC000 <= start < 0xD000:
            bank = 0
        region = self._snapshot.get((bank, start & 0xF000))
        if region is None:
            raise KeyError(f"{label} (${start:04x}) is outside WRAM")
        at = start & 0x0FFF
        if at + length > len(region):
            raise ValueError(f"{label}+{offset}: {length} bytes cross a WRAM bank")
        return region[at : at + length]

    def _take_snapshot(self, _):
        snap = {(0, 0xC000): self._read_at(0, 0xC000, 0x1000)}
        for bank in range(1, 8):
            snap[bank, 0xD000] = self._read_at(bank, 0xD000, 0x1000)
        self._snapshot = snap

    def dump_sram(self):
        """The 32 KiB cartridge RAM, i.e. a `.sav` without any RTC footer."""
        data = b"".join(self._read_at(b, 0xA000, 0x2000) for b in range(4))
        assert len(data) == SRAM_SIZE
        return data

    # -- running ---------------------------------------------------------

    def hook(self, label):
        """Hook a ROM symbol; returns the list that gets a `True` appended
        each time execution reaches it (one shared list per label)."""
        if label not in self._hooks:
            fired = []
            self.on(label, lambda _: fired.append(True))
            self._hooks[label] = fired
        return self._hooks[label]

    def on(self, label, callback):
        """Call `callback(None)` each time execution reaches a ROM symbol.
        A label takes either `on` or `hook`, once."""
        bank, addr = self.symbols[label]
        self.pyboy.hook_register(bank, addr, callback, None)

    def run_frames(self, n):
        for _ in range(n):
            self.pyboy.tick(1, False)

    def wait_until(self, done, what, press=None, every=24, frame_budget=3000):
        """Tick until `done()`; optionally tap `press` every `every` frames.
        `press` may be a callable returning a button name or None."""
        for frame in range(frame_budget):
            if done():
                return
            if press is not None and frame % every == 0:
                button = press() if callable(press) else press
                if button:
                    self.pyboy.button(button, 6)
            self.pyboy.tick(1, False)
        raise BootTimeout(f"timed out after {frame_budget} frames waiting for {what}")

    def screenshot(self, path):
        """Render one frame and save a PNG (for failure artifacts)."""
        Path(path).parent.mkdir(parents=True, exist_ok=True)
        self.pyboy.tick(1, True)
        self.pyboy.screen.image.save(str(path))

    def is_alive(self, frames=240):
        """Run `frames` frames and require the LCD on, the overworld loop
        still iterating, and the play-time clock advancing. The loop check
        matters because the clock ticks in the VBlank interrupt, which can
        outlive a hung main loop. A clock at its 999:59 cap is exempt."""
        before = self.read("wGameTimeHours", 0, 5)  # hours (2), min, sec, frames
        loops = len(self.map_loops)
        self.run_frames(frames)
        ticking = self.read("wGameTimeHours", 0, 5) != before
        capped = self.read("wGameTimeCap")[0] & 1 != 0
        lcd_on = self.pyboy.memory[0xFF40] & 0x80 != 0
        return lcd_on and len(self.map_loops) > loops and (ticking or capped)

    # -- booting ---------------------------------------------------------

    def boot_to_main_menu(self):
        """Skip the intro and title screen with START."""
        menu = self.hook("MainMenuJoypadLoop")
        self.wait_until(lambda: menu, "the main menu", press="start", frame_budget=6000)

    def continue_game(self):
        """Boot, choose CONTINUE and stop once the overworld loop runs.

        Raises SaveRejected if the game refuses the save. Afterwards
        `clock_prompted` tells whether the game asked to reset its clock, and
        `used_backup` whether the main copy's checksum was wrong, so that the
        game silently loaded the backup copy.
        """
        self.on("DisplaySaveInfoOnContinue", self._take_snapshot)
        backup = self.hook("TryLoadSaveFile.backup")
        corrupt = self.hook("TryLoadSaveFile.corrupt")
        finished = self.hook("FinishContinueFunction")
        clock = self.hook("RestartClock")
        entered = self.hook("EnterMap")

        self.boot_to_main_menu()
        if self.read("wSaveFileExists")[0] == 0:
            raise SaveRejected(
                "the main menu does not offer CONTINUE: the save's check values are wrong"
            )
        # CONTINUE is the default item. A selects it, confirms the save-info
        # box and, if the clock prompt appears, accepts the time shown.
        self.wait_until(
            lambda: corrupt or finished, "CONTINUE to load the save", press="a"
        )
        if corrupt:
            raise SaveRejected(
                "CONTINUE failed: the main and backup checksums are both wrong"
            )
        if self._snapshot is None:
            raise BootTimeout("a NEW GAME was started instead of loading the save")
        self.clock_prompted = bool(clock)
        self.used_backup = bool(backup)
        self.wait_until(lambda: entered and self.map_loops, "the overworld")

    # -- playing ---------------------------------------------------------

    def map_id(self):
        return tuple(self.read("wMapGroup", 0, 2))

    def player_pos(self):
        """(x, y) of the player in map tiles."""
        return self.read("wXCoord")[0], self.read("wYCoord")[0]

    def walk_to(self, x, y, stop=None, frame_budget=3000):
        """Walk in a straight line to tile (x, y) by coordinate feedback.
        A step blocked by a wandering NPC is retried. `stop` ends the walk
        early, e.g. when a warp took the player to another map."""
        for _ in range(frame_budget // 24):
            cx, cy = self.player_pos()
            if (cx, cy) == (x, y) or (stop is not None and stop()):
                return
            if cx != x:
                direction = "left" if x < cx else "right"
            else:
                direction = "up" if y < cy else "down"
            self.pyboy.button(direction, 10)
            self.run_frames(24)
        raise BootTimeout(f"could not walk to ({x}, {y}): stuck at {self.player_pos()}")

    def new_game_to_bedroom(self):
        """NEW GAME as the boy with the first preset name, up to standing in
        the bedroom with control. Needs a cartridge without a save."""
        naming = self.hook("ShowPlayerNamingChoices")
        self.boot_to_main_menu()
        # A accepts every default: NEW GAME, BOY (Crystal), 10:00, Oak's text.
        self.wait_until(lambda: naming, "the name menu", press="a", frame_budget=20000)
        # The first item is NEW NAME (a keyboard); the presets are below it.
        # Let the menu open first: the cursor variable is stale until then.
        self.run_frames(60)
        self.wait_until(
            lambda: self.read("wMenuCursorY")[0] == 2, "the preset name", press="down"
        )
        self.wait_until(
            lambda: self.map_loops, "the bedroom", press="a", frame_budget=20000
        )
        self.run_frames(60)
        assert self.map_id() == PLAYERS_HOUSE_2F, f"unexpected map {self.map_id()}"
        # Control means the player can actually walk.
        start = self.player_pos()
        self.wait_until(
            lambda: self.player_pos() != start, "the player to walk", press="down"
        )
        self.run_frames(30)

    def save_from_start_menu(self):
        """START, SAVE, YES; returns once the overworld runs again."""
        opened = self.hook("StartMenu.GetInput")
        chosen = self.hook("StartMenu_Save")
        saved = self.hook("StartMenu_Save.saved")
        done = [len(opened), len(chosen), len(saved)]
        self.wait_until(
            lambda: len(opened) > done[0], "the START menu", press="start", every=40
        )
        self.run_frames(20)
        self.wait_until(
            lambda: self.read("wMenuSelection")[0] == STARTMENUITEM_SAVE,
            "the cursor on SAVE",
            press="down",
        )
        self.wait_until(lambda: len(chosen) > done[1], "the SAVE screen", press="a")
        self.wait_until(lambda: len(saved) > done[2], "the save to finish", press="a")
        loops = len(self.map_loops)
        self.wait_until(lambda: len(self.map_loops) > loops, "the overworld")
