#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate a user-installable desktop entry that starts the local wrapper."""

from pathlib import Path

root = Path(__file__).resolve().parents[1]
prefix = root / "local"
app_id = "it.lornova.ImageViewer"
filename = app_id + ".desktop"
source = prefix / "share/applications" / filename
icon = prefix / "share/icons/hicolor/scalable/apps" / (app_id + ".svg")
if not icon.is_file():
    raise SystemExit(f"Missing application icon: {icon}")

# Escape desktop entry strings first, then quote Exec for the field-code parser.
wrapper = str(root / "run").replace("%", "%%")
for char in ('\\', '"', '$', '`'):
    wrapper = wrapper.replace(char, '\\' + char)
wrapper = wrapper.replace('\\', '\\\\')
entries = {
    "Exec": f'"{wrapper}" %U',
    "Icon": str(icon).replace('\\', '\\\\'),
    "DBusActivatable": "false",
}

with (prefix / filename).open("w", encoding="utf-8") as output:
    for line in source.read_text(encoding="utf-8").splitlines():
        key = line.partition("=")[0]
        if key in entries:
            line = f"{key}={entries[key]}"
        print(line, file=output)
