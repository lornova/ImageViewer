# SPDX-License-Identifier: GPL-3.0-or-later
"""Check the installed identity and verify that an AVIF is actually rendered."""

import os
from pathlib import Path
import subprocess
import tempfile
import time

from PIL import ImageGrab

APP_ID = "it.lornova.ImageViewer"
ROOT = Path(__file__).resolve().parents[1]
SHARE = ROOT / "local/share"
FIXTURE = ROOT / "tests/fixtures/three-colors.avif"


def check_pixels():
    screen = ImageGrab.grab(xdisplay=os.environ["DISPLAY"]).convert("RGB")
    # Sample the entire screen so different window positions, themes and scale
    # factors cannot turn a successful decode into a false failure.
    colors = screen.resize((160, 112)).getcolors(160 * 112)
    for expected in [(14, 131, 150), (221, 125, 18), (204, 35, 84)]:
        matches = sum(
            count for count, rgb in colors
            if max(abs(x - y) for x, y in zip(expected, rgb)) <= 10
        )
        if matches < 100:
            return False
    return True


def check_install():
    desktop = (SHARE / "applications" / f"{APP_ID}.desktop").read_text()
    service = (SHARE / "dbus-1/services" / f"{APP_ID}.service").read_text()
    if "image/avif;" not in desktop or f"Name={APP_ID}\n" not in service:
        raise RuntimeError("Unexpected desktop entry or D-Bus service")
    keys = subprocess.check_output(
        ["gsettings", "--schemadir", SHARE / "glib-2.0/schemas", "list-keys", APP_ID],
        text=True,
    )
    if "show-properties" not in keys:
        raise RuntimeError("Missing ImageViewer settings schema")


def test_viewer():
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(os.environ, XDG_CONFIG_HOME=tmp, XDG_CACHE_HOME=tmp,
                   XDG_DATA_HOME=tmp, GSETTINGS_BACKEND="memory", GDK_BACKEND="x11",
                   GTK_A11Y="none", GIO_USE_VFS="local", GSK_RENDERER="cairo")
        viewer = subprocess.Popen([ROOT / "run", FIXTURE], env=env)
        try:
            deadline = time.monotonic() + 40
            while time.monotonic() < deadline:
                if viewer.poll() is not None:
                    raise RuntimeError(f"ImageViewer exited with {viewer.returncode}")
                if check_pixels():
                    print("ImageViewer rendered the three AVIF test colors.")
                    return
                time.sleep(0.35)
            raise RuntimeError("Timed out waiting for the AVIF test colors")
        finally:
            viewer.terminate()
            try:
                viewer.wait(timeout=5)
            except subprocess.TimeoutExpired:
                viewer.kill()
                viewer.wait()


if __name__ == "__main__":
    check_install()
    test_viewer()
