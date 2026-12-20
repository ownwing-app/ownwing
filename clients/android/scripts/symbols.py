#!/usr/bin/env python3
"""Generate clients/android/app/src/main/java/app/ownwing/ui/symbols/Symbols.kt from Material Symbols (Rounded).

Add an icon: put its Material Symbols name (snake_case, https://fonts.google.com/icons) in NAMES,
and in FILL too when a filled twin is used (a selected navigation item, a toggled state, a solid
status mark); then run `python3 clients/android/scripts/symbols.py`. `Sym.FolderOpen` is the outline
(weight 400, grade 0, optical size 24), `Sym.FolderOpenFill` the filled one. List a glyph in
AUTO_MIRROR when it points along the reading direction (it flips in right-to-left).

The SVGs come from google/material-design-icons at the pinned commit (Apache 2.0, licence in
app/src/main/assets/licenses/material-symbols-APACHE-2.0.txt) and are cached in
~/.cache/ownwing-agent/symbols (or $OWNWING_SYMBOLS_CACHE). Only the stdlib is used.
"""
import os
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

SHA = "10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7"
BASE = f"https://raw.githubusercontent.com/google/material-design-icons/{SHA}/symbols/web"

NAMES = [
    "account_circle", "add", "add_circle", "add_photo_alternate", "alarm", "apps", "archive",
    "arrow_back", "arrow_downward", "arrow_drop_down", "arrow_forward", "arrow_upward",
    "attach_file", "audio_file", "auto_awesome", "backup", "bar_chart", "battery_5_bar",
    "battery_charging_full", "battery_saver", "bolt", "book", "bookmark", "calendar_month",
    "calendar_today", "calendar_view_month", "call", "camera", "chat_bubble", "check", "check_box",
    "check_circle", "checklist", "chevron_left", "chevron_right", "cleaning_services", "close",
    "cloud", "cloud_done", "cloud_sync", "cloud_upload", "code", "content_copy", "contrast",
    "create_new_folder", "credit_card", "crop", "dark_mode", "delete", "delete_forever",
    "delete_sweep", "description", "devices", "directions_car", "dns", "document_scanner",
    "download", "draft", "drag_handle", "draw", "drive_file_move", "drive_file_rename_outline",
    "eco", "edit", "edit_note", "error", "event", "event_available", "expand_less", "expand_more",
    "favorite", "file_download", "filter_list", "fingerprint", "fit_screen", "fitness_center",
    "flag", "flight", "flip", "folder", "folder_open", "folder_zip", "format_bold", "format_color_text",
    "format_indent_decrease", "format_indent_increase", "format_italic", "format_list_bulleted",
    "format_list_numbered", "format_quote", "format_strikethrough", "format_underlined",
    "grid_view", "group", "groups", "help", "history", "home", "horizontal_rule", "image",
    "swap_vert", "inbox", "info", "inventory_2", "key", "keyboard_arrow_left",
    "keyboard_arrow_right", "language", "light_mode", "lightbulb", "link", "link_off", "list",
    "local_cafe", "local_fire_department", "location_on", "lock", "lock_open", "logout", "mail",
    "map", "medication", "memory", "menu", "menu_book", "mic", "more_horiz", "more_vert",
    "motion_photos_on", "move_to_inbox", "my_location", "movie", "music_note", "notes", "notifications",
    "open_in_new", "palette", "password", "pause", "payments", "person", "person_add",
    "pets", "phone_android", "photo_album", "photo_camera", "photo_library", "picture_as_pdf",
    "pie_chart", "play_arrow", "power_settings_new", "print", "public", "push_pin",
    "radio_button_unchecked", "redeem", "redo", "refresh", "remove", "repeat", "restaurant",
    "settings_backup_restore", "rotate_left", "rotate_right", "schedule", "search", "search_off", "security",
    "sell", "send", "settings", "share", "shield", "shopping_bag", "shopping_cart", "show_chart",
    "signal_cellular_alt", "slideshow", "smart_toy", "sort", "star", "sticky_note_2", "stop",
    "storage", "sunny", "sync", "table_chart", "task_alt", "terminal", "text_fields", "timer",
    "title", "today", "tune", "undo", "upload", "upload_file", "video_file", "videocam",
    "view_agenda", "view_day", "view_kanban", "view_list", "view_week", "visibility",
    "visibility_off", "vpn_key", "warning", "water_drop", "wifi",
    "add_a_photo", "priority_high", "cake", "work", "event_repeat", "label", "subject",
    "skip_next", "replay", "open_in_full", "graphic_eq", "track_changes", "hourglass_empty",
    "barcode_scanner", "scale", "flashlight_on", "flashlight_off",
]

FILL = [
    "flag",
    "check_circle", "delete", "favorite", "folder", "groups", "history", "home", "more_horiz",
    "movie", "group", "photo_library", "push_pin", "star", "sticky_note_2",
    "bookmark", "notifications", "calendar_month", "calendar_today", "person", "image", "description", "settings",
    "mail", "chat_bubble", "bar_chart", "today", "shopping_cart", "grid_view", "lock", "map",
    "cloud", "schedule", "pie_chart", "list", "search", "view_kanban",
    # the contract's glyphs that are filled on every platform (icons.json: an SF Symbol `….fill`; the web's Material glyph
    # is the filled one): the playback controls and the solid add
    "add_circle", "pause", "play_arrow", "stop", "skip_next",
]

AUTO_MIRROR = [
    "arrow_back", "arrow_forward", "chat_bubble", "draft", "drive_file_move",
    "format_indent_decrease", "format_indent_increase", "format_list_bulleted", "help",
    "keyboard_arrow_left", "keyboard_arrow_right", "list", "logout", "menu_book", "open_in_new",
    "redo", "rotate_left", "rotate_right", "send", "show_chart", "sort", "sticky_note_2", "undo",
    "view_list",
]

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "app/src/main/java/app/ownwing/ui/symbols/Symbols.kt"
CACHE = Path(os.environ.get("OWNWING_SYMBOLS_CACHE", Path.home() / ".cache/ownwing-agent/symbols"))

HEADER = """// GENERATED by clients/android/scripts/symbols.py: do not edit, regenerate with `python3 clients/android/scripts/symbols.py`.
// Material Symbols Rounded (weight 400, grade 0, optical size 24), Apache License 2.0, google/material-design-icons @ {sha}.
@file:Suppress("ktlint", "unused")

package app.ownwing.ui.symbols

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.dp

/** The app's glyphs: `Sym.Folder` is the outline, `Sym.FolderFill` the filled twin (selected, toggled, solid status). */
object Sym {{
{body}
}}

private fun symbol(autoMirror: Boolean, vararg paths: String): ImageVector =
    ImageVector.Builder(defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 960f, viewportHeight = 960f, autoMirror = autoMirror)
        .addGroup(translationY = 960f)
        .apply {{ for (d in paths) addPath(PathParser().parsePathString(d).toNodes(), fill = SolidColor(Color.Black)) }}
        .build()

/** The few glyphs the set draws on a 24 x 24 grid. */
private fun symbol24(autoMirror: Boolean, vararg paths: String): ImageVector =
    ImageVector.Builder(defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 24f, viewportHeight = 24f, autoMirror = autoMirror)
        .apply {{ for (d in paths) addPath(PathParser().parsePathString(d).toNodes(), fill = SolidColor(Color.Black)) }}
        .build()
"""


def fetch(name: str, filled: bool) -> str:
    file = f"{name}_fill1_24px.svg" if filled else f"{name}_24px.svg"
    cached = CACHE / SHA / file
    if cached.exists():
        return cached.read_text()
    url = f"{BASE}/{name}/materialsymbolsrounded/{file}"
    try:
        with urllib.request.urlopen(url, timeout=30) as r:
            svg = r.read().decode()
    except urllib.error.HTTPError as e:
        sys.exit(f"{url}: HTTP {e.code}: no Material Symbol called '{name}' (names differ from Material Icons: search https://fonts.google.com/icons)")
    cached.parent.mkdir(parents=True, exist_ok=True)
    cached.write_text(svg)
    return svg


def paths(svg: str) -> tuple[bool, list[str]]:
    """(the usual 0 -960 960 960 viewBox, the path data); a few SVGs in the set are drawn on 24 x 24."""
    if 'viewBox="0 -960 960 960"' in svg:
        usual = True
    elif 'viewBox=' not in svg and 'width="24"' in svg:
        usual = False
    else:
        sys.exit("unexpected SVG viewBox")
    return usual, re.findall(r'<path[^>]* d="([^"]+)"', svg)


def pascal(name: str) -> str:
    return "".join(p[:1].upper() + p[1:] for p in name.split("_"))


def entry(name: str, filled: bool) -> str:
    usual, ds = paths(fetch(name, filled))
    if not ds:
        sys.exit(f"{name}: no path")
    mirror = "true" if name in AUTO_MIRROR else "false"
    args = ", ".join('"%s"' % d for d in ds)
    return f"    val {pascal(name)}{'Fill' if filled else ''}: ImageVector by lazy {{ {'symbol' if usual else 'symbol24'}({mirror}, {args}) }}"


def main() -> None:
    unknown = [n for n in FILL + AUTO_MIRROR if n not in NAMES]
    if unknown:
        sys.exit(f"in FILL or AUTO_MIRROR but not in NAMES: {unknown}")
    if len(set(NAMES)) != len(NAMES):
        sys.exit("duplicate in NAMES")
    lines = []
    for n in sorted(NAMES):
        lines.append(entry(n, False))
        if n in FILL:
            lines.append(entry(n, True))
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(HEADER.format(sha=SHA, body="\n".join(lines)))
    print(f"{OUT}: {len(NAMES)} symbols, {len(FILL)} with a filled twin")


if __name__ == "__main__":
    main()
