#!/usr/bin/env python3
"""
PaceSpirit (芯灵) Placeholder Character Pack Generator
Pure Python stdlib (zlib + struct + json + os) - no Pillow required.

Generates:
  - packs/spirit_default/ (manifest.json + 16/24/32 base & props PNGs)
  - packs/spirit_alt/     (manifest.json + 16/24/32 base & props PNGs)
  - app/assets/fallback_icon.png (32x32)
"""

import json
import os
import struct
import zlib
from typing import Dict, List, Tuple

RGBA = Tuple[int, int, int, int]
TRANSPARENT: RGBA = (0, 0, 0, 0)

SIZES = [16, 24, 32]

# Base character silhouette masks on a full 16x16 grid (offset_x=0, offset_y=0):
# - spirit_default occupies x:1..14, y:1..15 (14x15, centered horizontally)
# - spirit_alt     occupies x:1..14, y:0..15 (14x16, cat ears reaching y=0)
# Using 'O' = outline, 'B' = body fill, 'H' = highlight, 'S' = shadow, '.' = transparent
SILHOUETTE_DEFAULT = [
    "................",
    ".......OO.......",
    "......OBBO......",
    ".....OBHHBO.....",
    "....OBHHHHBO....",
    "...OBHBBBBHBO...",
    "..OBBBBBBBBBBBO.",
    ".OBBBBBBBBBBBBO.",
    ".OBBBBBBBBBBBBO.",
    ".OBBBBBBBBBBBBO.",
    ".OBBBBBBBBBBBBO.",
    ".OBBBBBBBBBBBBO.",
    ".OBSSSSSSSSSSBO.",
    "..OSSSSSSSSSSO..",
    "...OSSSSSSSSO...",
    "....OOOOOOOO....",
]

SILHOUETTE_ALT = [
    "..OO........OO..",
    ".OBBO......OBBO.",
    ".OBBBOOOOOOBBBO.",
    ".OBHHHHHHHHHHBO.",
    ".OBHBBBBBBBBHBO.",
    ".OBBBBBBBBBBBBO.",
    ".OBBBBBBBBBBBBO.",
    ".OBBBBBBBBBBBBO.",
    ".OBBBBBBBBBBBBO.",
    ".OBBBBBBBBBBBBO.",
    ".OBBBBBBBBBBBBO.",
    "..OBSSSSSSSSBO..",
    "..OSSSSSSSSSSO..",
    "...OSSSSSSSSO...",
    "....OSSSSSSO....",
    ".....OOOOOO.....",
]

PALETTES: Dict[str, Dict[str, Dict[str, RGBA]]] = {
    "spirit_default": {
        "normal": {
            "O": (20, 24, 40, 255),
            "B": (44, 218, 210, 255),
            "H": (176, 255, 250, 255),
            "S": (24, 158, 168, 255),
            "E": (16, 20, 38, 255),       # eye
            "G": (255, 255, 255, 255),    # eye glint
            "M": (20, 26, 48, 255),       # mouth
            "C": (255, 118, 156, 255),    # cheek blush
            "A": (255, 224, 88, 255),     # active accent
        },
        "hot": {
            "O": (44, 14, 18, 255),
            "B": (255, 86, 56, 255),
            "H": (255, 184, 112, 255),
            "S": (204, 38, 42, 255),
            "E": (44, 12, 18, 255),
            "G": (255, 244, 204, 255),
            "M": (56, 12, 20, 255),
            "C": (255, 42, 68, 255),
            "A": (255, 226, 96, 255),
        },
        "fan": {
            "O": (16, 30, 48, 255),
            "B": (92, 212, 255, 255),
            "H": (208, 248, 255, 255),
            "S": (46, 154, 218, 255),
            "E": (16, 28, 46, 255),
            "G": (255, 255, 255, 255),
            "M": (20, 38, 66, 255),
            "C": (150, 246, 255, 255),
            "A": (180, 255, 232, 255),
        },
    },
    "spirit_alt": {
        "normal": {
            "O": (26, 12, 46, 255),
            "B": (158, 82, 242, 255),
            "H": (232, 196, 255, 255),
            "S": (110, 44, 190, 255),
            "E": (0, 250, 220, 255),      # glowing bright cyan cat eyes
            "G": (255, 255, 255, 255),
            "M": (26, 14, 44, 255),
            "C": (255, 116, 196, 255),
            "A": (0, 250, 220, 255),
        },
        "hot": {
            "O": (48, 12, 24, 255),
            "B": (255, 78, 92, 255),
            "H": (255, 174, 146, 255),
            "S": (196, 34, 62, 255),
            "E": (46, 12, 24, 255),       # high-contrast dark X_X eyes on warm red body
            "G": (255, 244, 208, 255),
            "M": (54, 12, 24, 255),
            "C": (255, 40, 84, 255),
            "A": (255, 224, 96, 255),
        },
        "fan": {
            "O": (16, 28, 46, 255),
            "B": (110, 204, 255, 255),
            "H": (212, 248, 255, 255),
            "S": (56, 140, 212, 255),
            "E": (16, 32, 54, 255),
            "G": (255, 255, 255, 255),
            "M": (20, 36, 58, 255),
            "C": (158, 244, 255, 255),
            "A": (196, 255, 246, 255),
        },
    },
}


def make_canvas(width: int, height: int) -> List[List[RGBA]]:
    return [[TRANSPARENT for _ in range(width)] for _ in range(height)]


def set_px(canvas: List[List[RGBA]], x: int, y: int, color: RGBA) -> None:
    if 0 <= y < len(canvas) and 0 <= x < len(canvas[0]):
        canvas[y][x] = color


def draw_silhouette(
    canvas: List[List[RGBA]],
    silhouette: List[str],
    palette: Dict[str, RGBA],
) -> None:
    assert len(silhouette) == 16 and all(len(r) == 16 for r in silhouette)
    for y, row in enumerate(silhouette):
        for x, ch in enumerate(row):
            if ch != ".":
                set_px(canvas, x, y, palette[ch])


def draw_expression(
    canvas: List[List[RGBA]],
    state: str,
    frame_idx: int,
    palette: Dict[str, RGBA],
) -> None:
    """Draws eyes, cheeks, and mouth strictly within the shared interior face region."""
    e = palette["E"]
    g = palette["G"]
    m = palette["M"]
    c = palette["C"]
    a = palette["A"]
    h = palette["H"]

    # Shared interior across both silhouettes: y=6 (x=3..12), y=7..12 (x=2..13).
    # Eyes stay in y=6..8 and mouth stays in x=6..8, y=10..11 so even a 7x7 bottom-right
    # badge (x:9..15, y:9..15) leaves both eyes and the mouth clearly readable.
    if state == "idle":
        if frame_idx == 0:
            # Big calm eyes with crisp white glint
            for x in (4, 5, 10, 11):
                set_px(canvas, x, 7, e)
                set_px(canvas, x, 8, e)
            set_px(canvas, 4, 7, g)
            set_px(canvas, 10, 7, g)
            set_px(canvas, 3, 9, c)
            set_px(canvas, 12, 9, c)
            set_px(canvas, 7, 10, m)
            set_px(canvas, 8, 10, m)
        else:
            # Gentle blink
            for x in (3, 4, 5, 10, 11, 12):
                set_px(canvas, x, 8, e)
            set_px(canvas, 3, 9, c)
            set_px(canvas, 12, 9, c)
            set_px(canvas, 7, 10, m)
            set_px(canvas, 8, 10, m)

    elif state == "busy":
        # Focused / working expression with crisp 1px rhythmic beat across 4 frames
        if frame_idx in (0, 1):
            # Focused eyes with 1px horizontal pupil/glint beat
            for x in (4, 5, 10, 11):
                set_px(canvas, x, 7, e)
                set_px(canvas, x, 8, e)
            glint_offset = 1 if frame_idx == 0 else 0
            set_px(canvas, 4 + glint_offset, 7, g)
            set_px(canvas, 10 + glint_offset, 7, g)
            mouth_xs = (6, 7, 8) if frame_idx == 0 else (7, 8)
            for x in mouth_xs:
                set_px(canvas, x, 10, m)
        elif frame_idx == 2:
            # Determined > < eyes
            set_px(canvas, 4, 6, e)
            set_px(canvas, 5, 7, e)
            set_px(canvas, 4, 8, e)
            set_px(canvas, 11, 6, e)
            set_px(canvas, 10, 7, e)
            set_px(canvas, 11, 8, e)
            for x in (6, 7, 8):
                set_px(canvas, x, 10, m)
        else:
            # Tightened brow beat before loop wraps
            for x in (4, 5, 10, 11):
                set_px(canvas, x, 8, e)
            set_px(canvas, 4, 7, g)
            set_px(canvas, 11, 7, g)
            set_px(canvas, 7, 10, m)
            set_px(canvas, 8, 10, m)

        # 1px rhythmic forehead indicator pulse
        pip_x = 7 + (frame_idx % 2)
        set_px(canvas, pip_x, 5, a)

    elif state == "hot":
        # Warm red/orange-red tone + bold X_X / >_< squinted eyes. NO sweat drops!
        if frame_idx == 0:
            # Bold 3x3 'X' eyes
            for x, y in (
                (3, 6), (5, 6), (4, 7), (3, 8), (5, 8),
                (10, 6), (12, 6), (11, 7), (10, 8), (12, 8),
            ):
                set_px(canvas, x, y, e)
            set_px(canvas, 7, 10, m)
            set_px(canvas, 8, 10, m)
            set_px(canvas, 7, 11, a)
            set_px(canvas, 8, 11, a)
        else:
            # Tight > < squinted eyes + wider panting mouth
            for x, y in (
                (3, 6), (4, 7), (5, 7), (3, 8),
                (12, 6), (10, 7), (11, 7), (12, 8),
            ):
                set_px(canvas, x, y, e)
            for x in (6, 7, 8):
                set_px(canvas, x, 10, m)
            set_px(canvas, 7, 11, a)
            set_px(canvas, 8, 11, a)

        set_px(canvas, 3, 9, c)
        set_px(canvas, 12, 9, c)

    elif state == "fan":
        # Breezy ^ ^ eyes + puffed cheeks + whistling 'o' mouth + cool light-blue highlights
        for x, y in (
            (3, 7), (4, 6), (5, 7),
            (10, 7), (11, 6), (12, 7),
        ):
            set_px(canvas, x, y, e)

        # Puffed rosy cheeks
        set_px(canvas, 2, 9, c)
        set_px(canvas, 3, 9, c)
        set_px(canvas, 12, 9, c)
        set_px(canvas, 13, 9, c)

        # Compact whistling 'o' mouth + cool light-blue breeze sparkle
        set_px(canvas, 7, 10, m)
        set_px(canvas, 8, 10, m)
        if frame_idx == 0:
            set_px(canvas, 7, 11, g)
            set_px(canvas, 6, 4, g)
            set_px(canvas, 9, 4, g)
        else:
            set_px(canvas, 8, 11, g)
            set_px(canvas, 5, 4, g)
            set_px(canvas, 10, 4, g)


def get_pack_body_bounds(pack_id: str) -> Dict[str, int]:
    if pack_id == "spirit_default":
        return {"x_min": 1, "x_max": 14, "y_min": 1, "y_max": 15}
    return {"x_min": 1, "x_max": 14, "y_min": 0, "y_max": 15}


def render_base_frame_16(pack_id: str, state: str, frame_idx: int) -> List[List[RGBA]]:
    canvas = make_canvas(16, 16)
    silhouette = SILHOUETTE_DEFAULT if pack_id == "spirit_default" else SILHOUETTE_ALT
    palette_group = "hot" if state == "hot" else ("fan" if state == "fan" else "normal")
    palette = PALETTES[pack_id][palette_group]

    draw_silhouette(canvas, silhouette, palette)
    draw_expression(canvas, state, frame_idx, palette)

    bounds = get_pack_body_bounds(pack_id)
    min_x, max_x = 16, -1
    min_y, max_y = 16, -1
    for y in range(16):
        for x in range(16):
            r, g, b, a = canvas[y][x]
            if a > 0:
                assert bounds["x_min"] <= x <= bounds["x_max"], (
                    f"Base pixel x out of bounds at ({x}, {y}) for {pack_id}/{state}_{frame_idx}"
                )
                assert bounds["y_min"] <= y <= bounds["y_max"], (
                    f"Base pixel y out of bounds at ({x}, {y}) for {pack_id}/{state}_{frame_idx}"
                )
                if state == "hot":
                    # Guard against sweat drops / cool blue pixels on hot frames
                    assert b <= r, (
                        f"Unexpected cool/blue pixel ({r},{g},{b}) in hot frame at ({x}, {y})"
                    )
                min_x = min(min_x, x)
                max_x = max(max_x, x)
                min_y = min(min_y, y)
                max_y = max(max_y, y)

    assert min_x == bounds["x_min"] and max_x == bounds["x_max"], (
        f"Body width not centered/filled for {pack_id}/{state}_{frame_idx}: x={min_x}..{max_x}"
    )
    assert min_y == bounds["y_min"] and max_y == bounds["y_max"], (
        f"Body height not filled for {pack_id}/{state}_{frame_idx}: y={min_y}..{max_y}"
    )
    return canvas


def draw_pattern_in_safe_area_16(
    pattern: List[str],
    color_map: Dict[str, RGBA],
    offset_x: int,
    offset_y: int,
    prop_file_key: str,
) -> List[List[RGBA]]:
    """Draws a prop pattern inside the oversized handheld prop zone (x:4..15, y:3..15)."""
    height = len(pattern)
    width = len(pattern[0]) if height > 0 else 0
    assert height > 0 and width > 0 and all(len(r) == width for r in pattern)

    canvas = make_canvas(16, 16)
    opaque_count = 0
    for dy, row in enumerate(pattern):
        for dx, ch in enumerate(row):
            if ch != ".":
                set_px(canvas, offset_x + dx, offset_y + dy, color_map[ch])
                opaque_count += 1

    assert opaque_count > 0, f"Prop {prop_file_key} rendered empty"

    # Assert strict global handheld prop safe zone: x in 4..15, y in 3..15
    for y in range(16):
        for x in range(16):
            if canvas[y][x][3] > 0:
                assert 4 <= x <= 15 and 3 <= y <= 15, (
                    f"Prop {prop_file_key} pixel out of safe area at ({x}, {y})"
                )
    return canvas


def render_prop_frame_16(prop_file_key: str) -> List[List[RGBA]]:
    outline = (16, 18, 28, 255)
    white = (255, 255, 255, 255)
    fan_blue = (38, 160, 255, 255)
    fan_yellow = (255, 222, 48, 255)
    temp_red = (255, 48, 48, 255)
    temp_highlight = (255, 196, 196, 255)
    pcb_green = (36, 198, 84, 255)
    dram_dark = (34, 38, 48, 255)
    gold = (255, 206, 28, 255)

    if prop_file_key == "prop_fan_01":
        # Large '+' upright pinwheel (10x10 at x:6..15, y:6..15)
        pattern = [
            "...OOOO...",
            "...OWBO...",
            "...OWBO...",
            "OOOOWBOOOO",
            "OBBBYYWWWO",
            "OWWWYYBBBO",
            "OOOOBWOOOO",
            "...OBWO...",
            "...OBWO...",
            "...OOOO...",
        ]
        return draw_pattern_in_safe_area_16(
            pattern,
            {"O": outline, "B": fan_blue, "W": white, "Y": fan_yellow},
            offset_x=6,
            offset_y=6,
            prop_file_key=prop_file_key,
        )

    if prop_file_key == "prop_fan_02":
        # Large 'X' 45-deg rotated pinwheel (10x10 at x:6..15, y:6..15)
        pattern = [
            ".OO....OO.",
            "OWBO..OWWO",
            "OWWBOOWBWO",
            ".OWBBWWBO.",
            "..OWYYBO..",
            "..OBYYWO..",
            ".OBWWBBWO.",
            "OWBWOOBWWO",
            "OWWO..OBWO",
            ".OO....OO.",
        ]
        return draw_pattern_in_safe_area_16(
            pattern,
            {"O": outline, "B": fan_blue, "W": white, "Y": fan_yellow},
            offset_x=6,
            offset_y=6,
            prop_file_key=prop_file_key,
        )

    if prop_file_key == "prop_temp_01":
        # Large vertical thermometer (7x13 at x:9..15, y:3..15)
        pattern = [
            "..OOO..",
            ".OWWWO.",
            ".OWRWO.",
            ".OWRWO.",
            ".OWRWO.",
            ".OWRWO.",
            ".OWRWO.",
            "OORRROO",
            "ORRRRRO",
            "ORHRRRO",
            "ORRRRRO",
            ".ORRRO.",
            "..OOO..",
        ]
        return draw_pattern_in_safe_area_16(
            pattern,
            {"O": outline, "W": white, "R": temp_red, "H": temp_highlight},
            offset_x=9,
            offset_y=3,
            prop_file_key=prop_file_key,
        )

    if prop_file_key == "prop_mem_01":
        # Large horizontal RAM stick (12x8 at x:4..15, y:8..15)
        pattern = [
            "OOOOOOOOOOOO",
            "OGGGGGGGGGGO",
            "OGCCGCCGCCGO",
            "OGCCGCCGCCGO",
            "OGGGGGGGGGGO",
            "OYYYYOOYYYYO",
            "OYOYO..OYOYO",
            ".O.O....O.O.",
        ]
        return draw_pattern_in_safe_area_16(
            pattern,
            {"O": outline, "G": pcb_green, "C": dram_dark, "Y": gold},
            offset_x=4,
            offset_y=8,
            prop_file_key=prop_file_key,
        )

    raise ValueError(f"Unknown prop_file_key: {prop_file_key}")


def scale_canvas_nearest(src: List[List[RGBA]], target_size: int) -> List[List[RGBA]]:
    src_size = len(src)
    if target_size == src_size:
        return [row[:] for row in src]
    dst = make_canvas(target_size, target_size)
    for y in range(target_size):
        sy = (y * src_size) // target_size
        for x in range(target_size):
            sx = (x * src_size) // target_size
            dst[y][x] = src[sy][sx]
    return dst


def encode_rgba_png(canvas: List[List[RGBA]]) -> bytes:
    height = len(canvas)
    width = len(canvas[0])

    raw_rows = bytearray()
    for row in canvas:
        raw_rows.append(0)  # filter type 0 (None)
        for r, g, b, a in row:
            raw_rows.extend((r, g, b, a))

    def make_chunk(chunk_type: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(chunk_type + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + chunk_type + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw_rows), level=9)
    return (
        b"\x89PNG\r\n\x1a\n"
        + make_chunk(b"IHDR", ihdr)
        + make_chunk(b"IDAT", idat)
        + make_chunk(b"IEND", b"")
    )


def write_png(path: str, canvas: List[List[RGBA]]) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    data = encode_rgba_png(canvas)
    with open(path, "wb") as f:
        f.write(data)


def generate_pack(root_dir: str, pack_id: str, pack_name: str) -> List[str]:
    pack_dir = os.path.join(root_dir, "packs", pack_id)
    os.makedirs(pack_dir, exist_ok=True)

    state_frame_counts = {
        "idle": 2,
        "busy": 4,
        "hot": 2,
        "fan": 2,
    }
    prop_specs = {
        "none": [],
        "fan": ["prop_fan_01.png", "prop_fan_02.png"],
        "temp": ["prop_temp_01.png"],
        "mem": ["prop_mem_01.png"],
    }

    manifest = {
        "schema_version": 1,
        "id": pack_id,
        "name": pack_name,
        "sizes": SIZES,
        "layout": {
            "base_reference_16": get_pack_body_bounds(pack_id),
            "prop_safe_area_16": {"x_min": 4, "x_max": 15, "y_min": 3, "y_max": 15},
        },
        "states": {
            "idle": {
                "default_fps": 2.0,
                "frames": [f"idle_{i + 1:02d}.png" for i in range(state_frame_counts["idle"])],
            },
            "busy": {
                "default_fps": 3.0,
                "frames": [f"busy_{i + 1:02d}.png" for i in range(state_frame_counts["busy"])],
            },
            "hot": {
                "default_fps": 2.0,
                "frames": [f"hot_{i + 1:02d}.png" for i in range(state_frame_counts["hot"])],
            },
            "fan": {
                "default_fps": 4.0,
                "frames": [f"fan_{i + 1:02d}.png" for i in range(state_frame_counts["fan"])],
            },
        },
        "props": {
            key: {"frames": files} for key, files in prop_specs.items()
        },
    }

    manifest_path = os.path.join(pack_dir, "manifest.json")
    with open(manifest_path, "w", encoding="utf-8") as f:
        json.dump(manifest, f, ensure_ascii=False, indent=2)
        f.write("\n")

    generated_files = [manifest_path]

    # Pre-render 16x16 masters and verify all states share the exact same silhouette mask
    base_masters: Dict[str, List[List[List[RGBA]]]] = {}
    reference_mask: List[Tuple[int, int]] | None = None
    for state, count in state_frame_counts.items():
        frames = [render_base_frame_16(pack_id, state, idx) for idx in range(count)]
        for idx, frame in enumerate(frames):
            mask = [
                (x, y)
                for y in range(16)
                for x in range(16)
                if frame[y][x][3] > 0
            ]
            if reference_mask is None:
                reference_mask = mask
            else:
                assert mask == reference_mask, (
                    f"Silhouette mask mismatch in {pack_id}/{state}_{idx}"
                )
        base_masters[state] = frames

    prop_masters: Dict[str, List[List[RGBA]]] = {}
    for prop_files in prop_specs.values():
        for fname in prop_files:
            key = os.path.splitext(fname)[0]
            prop_masters[fname] = render_prop_frame_16(key)

    for size in SIZES:
        base_dir = os.path.join(pack_dir, str(size), "base")
        props_dir = os.path.join(pack_dir, str(size), "props")
        os.makedirs(base_dir, exist_ok=True)
        os.makedirs(props_dir, exist_ok=True)

        for state, frames_16 in base_masters.items():
            for idx, frame_16 in enumerate(frames_16):
                scaled = scale_canvas_nearest(frame_16, size)
                out_path = os.path.join(base_dir, f"{state}_{idx + 1:02d}.png")
                write_png(out_path, scaled)
                generated_files.append(out_path)

        for fname, prop_16 in prop_masters.items():
            scaled = scale_canvas_nearest(prop_16, size)
            out_path = os.path.join(props_dir, fname)
            write_png(out_path, scaled)
            generated_files.append(out_path)

    return generated_files


def verify_png(path: str) -> Tuple[int, int]:
    with open(path, "rb") as f:
        data = f.read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", f"Invalid PNG header: {path}"
    ihdr_len = struct.unpack(">I", data[8:12])[0]
    assert data[12:16] == b"IHDR" and ihdr_len == 13, f"Invalid IHDR: {path}"
    w, h, bit_depth, color_type = struct.unpack(">IIBB", data[16:26])
    assert bit_depth == 8 and color_type == 6, f"Expected 8-bit RGBA: {path}"
    return w, h


def main() -> None:
    script_dir = os.path.dirname(os.path.abspath(__file__))
    root_dir = os.path.dirname(script_dir)

    all_files: List[str] = []
    all_files.extend(generate_pack(root_dir, "spirit_default", "PaceSpirit Default (芯灵·默认)"))
    all_files.extend(generate_pack(root_dir, "spirit_alt", "PaceSpirit Cat-Ear Alt (芯灵·青紫猫耳)"))

    # Generate app/assets/fallback_icon.png (32x32) centered from spirit_default idle_01
    fallback_16 = render_base_frame_16("spirit_default", "idle", 0)
    fallback_32 = scale_canvas_nearest(fallback_16, 32)
    fallback_path = os.path.join(root_dir, "app", "assets", "fallback_icon.png")
    write_png(fallback_path, fallback_32)
    all_files.append(fallback_path)

    # Verify all outputs are non-empty and valid
    png_count = 0
    json_count = 0
    for path in all_files:
        assert os.path.isfile(path) and os.path.getsize(path) > 0, f"Missing or empty: {path}"
        if path.endswith(".png"):
            w, h = verify_png(path)
            assert w == h and w in (16, 24, 32), f"Unexpected PNG dimensions {w}x{h}: {path}"
            png_count += 1
        elif path.endswith(".json"):
            with open(path, "r", encoding="utf-8") as f:
                parsed = json.load(f)
            assert parsed.get("schema_version") == 1
            json_count += 1

    print(
        f"Generated and verified {len(all_files)} files "
        f"({json_count} manifest.json, {png_count} RGBA PNGs)."
    )


if __name__ == "__main__":
    main()
