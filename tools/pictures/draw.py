#!/usr/bin/env python3
"""Draws the pictures of the README again, from Draken as it is in this checkout.

  tools/pictures/draw.py

Nothing of the screen is in them: Draken's own renderer draws a made-up session, the .txt files beside this one. The
pictures in docs/pictures are replaced only when all of them could be drawn.
"""

import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
PLACE = ROOT / "target" / "pictures"
PICTURES = ROOT / "docs" / "pictures"
NAMES = ("splits", "save", "see-through", "menu", "settings", "drum")
WIDE = "1600"


def run(*command, cwd=ROOT):
    done = subprocess.run(command, cwd=cwd, capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"draw: {command[0]} {command[1]} failed\n{done.stderr[-6000:]}")


def manifest():
    """The program needs what the tests need, in the versions Draken has."""
    lines = (ROOT / "Cargo.toml").read_text(encoding="utf-8").splitlines()
    needs = [line for line in lines if re.match(r"(pollster|toml|wgpu|uuid|cosmic-text) = ", line)]
    return "\n".join(['[package]', 'name = "pictures"', 'version = "0.0.0"', 'edition = "2024"', '', '[dependencies]',
                      f'draken = {{ path = "{ROOT}" }}', *dict.fromkeys(needs), '', '[profile.dev]', 'opt-level = 1', '',
                      '[profile.dev.package."*"]', 'opt-level = 2', '', '[workspace]', ''])


def lay_out():
    """The program of the pictures and of the film stands in target/pictures, ready to be built."""
    (PLACE / "src").mkdir(parents=True, exist_ok=True)
    (PLACE / "Cargo.toml").write_text(manifest(), encoding="utf-8")
    shutil.copy(ROOT / "Cargo.lock", PLACE / "Cargo.lock")
    shutil.copy(ROOT / "rust-toolchain.toml", PLACE / "rust-toolchain.toml")
    for source in [HERE / "main.rs", *HERE.glob("*.txt")]:
        shutil.copy(source, PLACE / "src" / source.name)


def main():
    drawn = PLACE / "drawn"
    shutil.rmtree(drawn, ignore_errors=True)
    drawn.mkdir(parents=True)
    lay_out()
    print("The program is built. The first time takes a minute.", flush=True)
    run("cargo", "run", "--offline", "--target-dir", str(PLACE / "build"), "--", str(drawn), cwd=PLACE)
    for name in NAMES:
        run("sips", "-s", "format", "png", "-Z", WIDE, f"{drawn / name}.bmp", "--out", f"{drawn / name}.png")
    for name in NAMES:
        shutil.copy(f"{drawn / name}.png", PICTURES / f"{name}.png")
        print(f"docs/pictures/{name}.png")


if __name__ == "__main__":
    main()
