#!/usr/bin/env python3
"""Makes the film of Draken again, from Draken as it is in this checkout.

  tools/pictures/film.py

Draken's own renderer draws it, as it draws the pictures of the README: nothing of the screen is in it, no window opens,
and the programs that run in it are made up. The film is target/film/draken.mp4, for the release; the short one of the
README is docs/pictures/film.gif. Both are replaced only when both could be made.
"""

import shutil
import subprocess
import sys

from draw import HERE, PICTURES, PLACE, ROOT, lay_out, run

FILM = ROOT / "target" / "film"
MOST_GIF_BYTES = 8_000_000


def main():
    making = FILM / "making"
    shutil.rmtree(making, ignore_errors=True)
    making.mkdir(parents=True)
    lay_out()
    print("The programs are built. The first time takes some minutes.", flush=True)
    build = PLACE / "build"
    run("cargo", "build", "--release", "--offline", "--target-dir", str(build), cwd=PLACE)
    encoder = making / "encode"
    run("swiftc", "-O", str(HERE / "encode.swift"), "-o", str(encoder))
    print("The film is drawn.", flush=True)
    film, short = making / "draken.mp4", making / "film.gif"
    draws = subprocess.Popen([build / "release" / "pictures", "film"], stdout=subprocess.PIPE)
    encodes = subprocess.run([encoder, film, short], stdin=draws.stdout)
    draws.stdout.close()
    if draws.wait() or encodes.returncode:
        sys.exit(f"film: not made; the drawing ended with {draws.returncode}, the encoder with {encodes.returncode}")
    if short.stat().st_size > MOST_GIF_BYTES:
        sys.exit(f"film: {short} has {short.stat().st_size} bytes, and {MOST_GIF_BYTES} are allowed")
    shutil.move(film, FILM / "draken.mp4")
    shutil.move(short, PICTURES / "film.gif")
    shutil.rmtree(making)
    for path in (FILM / "draken.mp4", PICTURES / "film.gif"):
        print(f"{path.relative_to(ROOT)}  {path.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
