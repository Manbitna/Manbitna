#!/usr/bin/env python3
"""Generates fictional synthetic sheet-reading fixtures and ground-truth JSON (060 T009).

Uses Python 3 stdlib only (no Pillow). Produces 8-bit grayscale PNGs (color_type=0) matching
specs/060-sheet-photo-reading/contracts/layout_v1.json and contracts/omr-algorithm.md.
All data is fictional.
"""
import json
import math
import pathlib
import struct
import zlib

HERE = pathlib.Path(__file__).resolve().parent
LAYOUT_PATH = HERE.parents[2] / "specs" / "060-sheet-photo-reading" / "contracts" / "layout_v1.json"
LAYOUT = json.loads(LAYOUT_PATH.read_text())

PX_PER_MM = LAYOUT["canonical_px_per_mm"]  # 4
ATT = LAYOUT["sheets"]["attendance"]
PAGE_W = int(round(ATT["page_width_mm"] * PX_PER_MM))   # 840
PAGE_H = int(round(ATT["page_height_mm"] * PX_PER_MM))  # 1188
TBL = ATT["table"]
DESK_LUMA = 90
PAPER_LUMA = 242


def mm(v: float) -> float:
    return v * PX_PER_MM


def save_png_gray(path: pathlib.Path, w: int, h: int, buf: bytearray) -> None:
    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    raw = bytearray()
    for y in range(h):
        raw.append(0)
        start = y * w
        raw.extend(buf[start : start + w])
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 0, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 6)) + chunk(b"IEND", b"")
    path.write_bytes(png)


class Canvas:
    def __init__(self, w: int, h: int, bg: int) -> None:
        self.w = w
        self.h = h
        self.buf = bytearray([bg] * (w * h))

    def fill_rect(self, x0: float, y0: float, x1: float, y1: float, val: int) -> None:
        ix0 = max(0, int(round(x0)))
        iy0 = max(0, int(round(y0)))
        ix1 = min(self.w, int(round(x1)))
        iy1 = min(self.h, int(round(y1)))
        row = bytes([val] * max(0, ix1 - ix0))
        if not row:
            return
        for y in range(iy0, iy1):
            off = y * self.w + ix0
            self.buf[off : off + len(row)] = row

    def draw_line(self, x0: float, y0: float, x1: float, y1: float, thickness: float, val: int) -> None:
        dist = max(abs(x1 - x0), abs(y1 - y0))
        steps = max(1, int(math.ceil(dist * 2.0)))
        rad = thickness / 2.0
        for i in range(steps + 1):
            t = i / steps
            x = x0 + (x1 - x0) * t
            y = y0 + (y1 - y0) * t
            ix0 = max(0, int(math.floor(x - rad)))
            iy0 = max(0, int(math.floor(y - rad)))
            ix1 = min(self.w - 1, int(math.ceil(x + rad)))
            iy1 = min(self.h - 1, int(math.ceil(y + rad)))
            for py in range(iy0, iy1 + 1):
                for px in range(ix0, ix1 + 1):
                    if (px - x) ** 2 + (py - y) ** 2 <= rad * rad:
                        idx = py * self.w + px
                        if val < self.buf[idx]:
                            self.buf[idx] = val

    def draw_circle_ring(self, cx: float, cy: float, r: float, stroke: float, val: int) -> None:
        r_in = max(0.0, r - stroke / 2.0)
        r_out = r + stroke / 2.0
        ix0 = max(0, int(math.floor(cx - r_out)))
        iy0 = max(0, int(math.floor(cy - r_out)))
        ix1 = min(self.w - 1, int(math.ceil(cx + r_out)))
        iy1 = min(self.h - 1, int(math.ceil(cy + r_out)))
        for py in range(iy0, iy1 + 1):
            dy2 = (py - cy) ** 2
            for px in range(ix0, ix1 + 1):
                d = math.sqrt((px - cx) ** 2 + dy2)
                if r_in <= d <= r_out:
                    idx = py * self.w + px
                    if val < self.buf[idx]:
                        self.buf[idx] = val

    def draw_cross(self, cx: float, cy: float, r: float, faint: bool = False) -> None:
        if faint:
            # Targets fill ratio ~0.12 (centered inside 0.06..0.18) at both integer and fractional centers.
            span = r * 0.36
            self.draw_line(cx - span, cy - span, cx + span, cy + span, 1.8, 145)
        else:
            span = r * 0.62
            self.draw_line(cx - span, cy - span, cx + span, cy + span, 2.8, 32)
            self.draw_line(cx - span, cy + span, cx + span, cy - span, 2.8, 32)

    def draw_underline(self, cx: float, cy: float, r: float) -> None:
        uy = cy + 1.30 * r
        self.draw_line(cx - 0.80 * r, uy, cx + 0.80 * r, uy, 2.4, 30)


def circle_center(day_idx: int, sub_idx: int, row_idx: int, day_count: int) -> tuple[float, float]:
    day_w = TBL["day_area_width_mm"] / day_count
    sub_w = day_w / 3.0
    cx_mm = TBL["day_area_right_mm"] - day_idx * day_w - (sub_idx + 0.5) * sub_w
    cy_mm = TBL["top_mm"] + TBL["header_height_mm"] + (row_idx + 0.5) * TBL["row_height_mm"]
    return mm(cx_mm), mm(cy_mm)


def taken_center(day_idx: int, day_count: int) -> tuple[float, float]:
    day_w = TBL["day_area_width_mm"] / day_count
    cx_mm = TBL["day_area_right_mm"] - (day_idx + 0.5) * day_w
    cy_mm = TBL["top_mm"] + TBL["header_height_mm"] + (TBL["rows_per_page"] + 0.5) * TBL["row_height_mm"]
    return mm(cx_mm), mm(cy_mm)


def draw_qr_pattern(c: Canvas, ox: float, oy: float, size: float) -> None:
    cells = 21
    cs = size / cells
    c.fill_rect(ox, oy, ox + size, oy + size, 250)
    # Three finder patterns + deterministic filler modules.
    def finder(cx: int, cy: int) -> None:
        c.fill_rect(ox + cx * cs, oy + cy * cs, ox + (cx + 7) * cs, oy + (cy + 7) * cs, 20)
        c.fill_rect(ox + (cx + 1) * cs, oy + (cy + 1) * cs, ox + (cx + 6) * cs, oy + (cy + 6) * cs, 250)
        c.fill_rect(ox + (cx + 2) * cs, oy + (cy + 2) * cs, ox + (cx + 5) * cs, oy + (cy + 5) * cs, 20)

    finder(0, 0)
    finder(cells - 7, 0)
    finder(0, cells - 7)
    for y in range(cells):
        for x in range(cells):
            if (x < 8 and y < 8) or (x >= cells - 8 and y < 8) or (x < 8 and y >= cells - 8):
                continue
            if ((x * 7 + y * 13 + x * y) % 3) == 0:
                c.fill_rect(ox + x * cs, oy + y * cs, ox + (x + 1) * cs, oy + (y + 1) * cs, 20)


def render_attendance_sheet(
    day_count: int,
    pupil_count: int,
    marks: dict[tuple[int, int], list[tuple[str, bool, bool]]],
    taken: dict[int, bool],
    fold_rows: tuple[int, ...] = (),
) -> tuple[Canvas, list[list[float]]]:
    """Render an upright attendance sheet on a 840x1188 paper canvas.

    `marks[(row, day)]` = list of `(subcol, faint, underlined)` where subcol in absent/late/excused.
    Returns `(canvas, qr_corners)` in paper pixel coordinates.
    """
    c = Canvas(PAGE_W, PAGE_H, PAPER_LUMA)
    cm = LAYOUT["corner_marks"]
    inset = mm(cm["inset_mm"])
    sq = mm(cm["size_mm"])
    # 4 black corner marks.
    c.fill_rect(inset, inset, inset + sq, inset + sq, 10)
    c.fill_rect(PAGE_W - inset - sq, inset, PAGE_W - inset, inset + sq, 10)
    c.fill_rect(PAGE_W - inset - sq, PAGE_H - inset - sq, PAGE_W - inset, PAGE_H - inset, 10)
    c.fill_rect(inset, PAGE_H - inset - sq, inset + sq, PAGE_H - inset, 10)

    # QR code in top-left corner (RTL .meta end side).
    qx0, qy0, qs = mm(13.0), mm(11.0), mm(22.0)
    draw_qr_pattern(c, qx0, qy0, qs)
    qr_corners = [[qx0, qy0], [qx0 + qs, qy0], [qx0 + qs, qy0 + qs], [qx0, qy0 + qs]]

    # Subtle header rule matching doc.css.
    c.fill_rect(mm(13.0), mm(37.0), mm(197.0), mm(38.2), 60)

    # Table grid.
    tx0, tx1 = mm(TBL["left_mm"]), mm(TBL["right_mm"])
    ty0 = mm(TBL["top_mm"])
    hh = mm(TBL["header_height_mm"])
    rh = mm(TBL["row_height_mm"])
    rows_total = TBL["rows_per_page"] + 1  # 20 pupils + taken row
    ty1 = ty0 + hh + rows_total * rh
    r = mm(TBL["circle_diameter_mm"] / 2.0)

    # Outer & horizontal borders (2 px integer thickness so borders never round to zero).
    c.fill_rect(tx0, ty0, tx1, ty0 + 2, 70)
    c.fill_rect(tx0, ty0 + hh, tx1, ty0 + hh + 2, 70)
    for row in range(1, rows_total + 1):
        y = int(round(ty0 + hh + row * rh))
        c.fill_rect(tx0, y, tx1, y + 2, 110)

    # Vertical borders (RTL: number on far right, then name, then day area).
    num_left = mm(TBL["right_mm"] - TBL["fixed_columns_from_right_mm"]["number"])
    name_left = mm(TBL["day_area_right_mm"])
    for vx in (tx0, tx1, num_left, name_left):
        ix = int(round(vx))
        c.fill_rect(ix, ty0, ix + 2, ty1, 80)

    day_w = mm(TBL["day_area_width_mm"] / day_count)
    for d in range(day_count):
        dx_right = name_left - d * day_w
        ix = int(round(dx_right - day_w))
        c.fill_rect(ix, ty0, ix + 2, ty1, 90)
        for s in (1, 2):
            sx = int(round(dx_right - s * (day_w / 3.0)))
            c.fill_rect(sx, ty0 + hh / 2.0, sx + 1, ty0 + hh + TBL["rows_per_page"] * rh, 140)

    # Printed circles and marks.
    sub_names = TBL["subcolumns_rtl"]
    for row in range(TBL["rows_per_page"]):
        if row >= pupil_count:
            continue
        for d in range(day_count):
            for si in range(3):
                cx, cy = circle_center(d, si, row, day_count)
                c.draw_circle_ring(cx, cy, r, 1.5, 30)
            for sub_name, faint, underlined in marks.get((row, d), []):
                si = sub_names.index(sub_name)
                cx, cy = circle_center(d, si, row, day_count)
                c.draw_cross(cx, cy, r, faint=faint)
                if underlined:
                    c.draw_underline(cx, cy, r)

    # Taken row.
    for d in range(day_count):
        cx, cy = taken_center(d, day_count)
        c.draw_circle_ring(cx, cy, r, 1.5, 30)
        if taken.get(d, False):
            c.draw_cross(cx, cy, r, faint=False)

    # Fold / occlusion wipe over specified rows (leaving the previous row's bottom border intact).
    for row in fold_rows:
        y0 = int(round(ty0 + hh + row * rh)) + 2
        y1 = int(round(ty0 + hh + (row + 1) * rh)) + 2
        c.fill_rect(tx0, y0, tx1, y1, PAPER_LUMA)

    return c, qr_corners


def place_on_desk(paper: Canvas, qr_corners: list[list[float]], margin_x: int = 80, margin_y: int = 86) -> tuple[Canvas, list[list[float]]]:
    desk = Canvas(paper.w + 2 * margin_x, paper.h + 2 * margin_y, DESK_LUMA)
    for y in range(paper.h):
        off_s = y * paper.w
        off_d = (y + margin_y) * desk.w + margin_x
        desk.buf[off_d : off_d + paper.w] = paper.buf[off_s : off_s + paper.w]
    return desk, [[x + margin_x, y + margin_y] for x, y in qr_corners]


def rotate_90_cw(c: Canvas, qr: list[list[float]]) -> tuple[Canvas, list[list[float]]]:
    out = Canvas(c.h, c.w, DESK_LUMA)
    for y in range(c.h):
        for x in range(c.w):
            nx = c.h - 1 - y
            ny = x
            out.buf[ny * out.w + nx] = c.buf[y * c.w + x]
    return out, [[c.h - 1 - y, x] for x, y in qr]


def rotate_180(c: Canvas, qr: list[list[float]]) -> tuple[Canvas, list[list[float]]]:
    out = Canvas(c.w, c.h, DESK_LUMA)
    total = c.w * c.h
    for i in range(total):
        out.buf[total - 1 - i] = c.buf[i]
    return out, [[c.w - 1 - x, c.h - 1 - y] for x, y in qr]


def solve_linear(a: list[list[float]], b: list[float]) -> list[float]:
    n = len(b)
    m = [row[:] + [b[i]] for i, row in enumerate(a)]
    for col in range(n):
        piv = max(range(col, n), key=lambda r: abs(m[r][col]))
        m[col], m[piv] = m[piv], m[col]
        d = m[col][col]
        for j in range(col, n + 1):
            m[col][j] /= d
        for r in range(n):
            if r != col:
                f = m[r][col]
                for j in range(col, n + 1):
                    m[r][j] -= f * m[col][j]
    return [m[i][n] for i in range(n)]


def homography(src: list[tuple[float, float]], dst: list[tuple[float, float]]) -> list[float]:
    a: list[list[float]] = []
    b: list[float] = []
    for (x, y), (u, v) in zip(src, dst):
        a.append([x, y, 1, 0, 0, 0, -u * x, -u * y])
        b.append(u)
        a.append([0, 0, 0, x, y, 1, -v * x, -v * y])
        b.append(v)
    return solve_linear(a, b) + [1.0]


def apply_h(h: list[float], x: float, y: float) -> tuple[float, float]:
    d = h[6] * x + h[7] * y + h[8]
    return (h[0] * x + h[1] * y + h[2]) / d, (h[3] * x + h[4] * y + h[5]) / d


def perspective_tilt(src_canvas: Canvas, qr: list[list[float]]) -> tuple[Canvas, list[list[float]]]:
    w, h = src_canvas.w, src_canvas.h
    src_pts = [(0.0, 0.0), (w - 1.0, 0.0), (w - 1.0, h - 1.0), (0.0, h - 1.0)]
    dst_pts = [(75.0, 95.0), (w - 115.0, 50.0), (w - 40.0, h - 85.0), (110.0, h - 45.0)]
    h_fwd = homography(src_pts, dst_pts)
    h_inv = homography(dst_pts, src_pts)
    out = Canvas(w, h, DESK_LUMA)
    for dy in range(h):
        for dx in range(w):
            sx, sy = apply_h(h_inv, dx, dy)
            if 0.0 <= sx < w - 1 and 0.0 <= sy < h - 1:
                ix, iy = int(sx), int(sy)
                fx, fy = sx - ix, sy - iy
                p00 = src_canvas.buf[iy * w + ix]
                p10 = src_canvas.buf[iy * w + ix + 1]
                p01 = src_canvas.buf[(iy + 1) * w + ix]
                p11 = src_canvas.buf[(iy + 1) * w + ix + 1]
                v = (p00 * (1 - fx) + p10 * fx) * (1 - fy) + (p01 * (1 - fx) + p11 * fx) * fy
                out.buf[dy * w + dx] = int(round(v))
    return out, [list(apply_h(h_fwd, x, y)) for x, y in qr]


def box_blur(src: Canvas, radius: int = 4) -> Canvas:
    # Separable integral-image blur (2*radius+1 box).
    w, h = src.w, src.h
    tmp = bytearray(w * h)
    k = 2 * radius + 1
    for y in range(h):
        row = y * w
        acc = src.buf[row] * radius
        for i in range(radius + 1):
            acc += src.buf[row + min(w - 1, i)]
        for x in range(w):
            tmp[row + x] = acc // k
            add_x = min(w - 1, x + radius + 1)
            sub_x = max(0, x - radius)
            acc += src.buf[row + add_x] - src.buf[row + sub_x]
    out = Canvas(w, h, DESK_LUMA)
    for x in range(w):
        acc = tmp[x] * radius
        for i in range(radius + 1):
            acc += tmp[min(h - 1, i) * w + x]
        for y in range(h):
            out.buf[y * w + x] = acc // k
            add_y = min(h - 1, y + radius + 1)
            sub_y = max(0, y - radius)
            acc += tmp[add_y * w + x] - tmp[sub_y * w + x]
    return out


def scale_down(src: Canvas, scale: float) -> Canvas:
    nw, nh = max(1, int(round(src.w * scale))), max(1, int(round(src.h * scale)))
    out = Canvas(nw, nh, DESK_LUMA)
    for y in range(nh):
        sy = min(src.h - 1, int(y / scale))
        for x in range(nw):
            sx = min(src.w - 1, int(x / scale))
            out.buf[y * nw + x] = src.buf[sy * src.w + sx]
    return out


def build_expected_answers(
    day_count: int,
    pupil_count: int,
    marks: dict[tuple[int, int], list[tuple[str, bool, bool]]],
    taken: dict[int, bool],
    fold_rows: tuple[int, ...] = (),
) -> tuple[list[dict], dict[str, bool], bool]:
    answers = []
    doubtful = 0
    total = pupil_count * day_count
    for row in range(pupil_count):
        for d in range(day_count):
            if row in fold_rows:
                answers.append({"row": row, "day": d, "status": "unread", "doubt_reason": "unread", "proposed_value": None})
                doubtful += 1
                continue
            entries = marks.get((row, d), [])
            marked = [s for s, faint, _ in entries if not faint]
            faint_cnt = sum(1 for _, faint, _ in entries if faint)
            underlined = [s for s, faint, ul in entries if not faint and ul]
            if len(marked) == 0 and faint_cnt == 0:
                answers.append({"row": row, "day": d, "status": "clear", "doubt_reason": None, "proposed_value": "present"})
            elif len(marked) == 1 and faint_cnt == 0:
                answers.append({"row": row, "day": d, "status": "clear", "doubt_reason": None, "proposed_value": marked[0]})
            elif len(marked) >= 2 and len(underlined) == 1:
                answers.append({"row": row, "day": d, "status": "doubtful", "doubt_reason": "multiple_underlined", "proposed_value": underlined[0]})
                doubtful += 1
            elif len(marked) >= 2:
                answers.append({"row": row, "day": d, "status": "doubtful", "doubt_reason": "multiple", "proposed_value": None})
                doubtful += 1
            else:
                answers.append({"row": row, "day": d, "status": "doubtful", "doubt_reason": "faint", "proposed_value": None})
                doubtful += 1
    taken_map = {str(d): bool(taken.get(d, False)) for d in range(day_count)}
    return answers, taken_map, (doubtful * 4 > total)


def write_fixture(name: str, canvas: Canvas, qr_corners: list[list[float]], meta: dict) -> dict:
    png_name = f"{name}.png"
    exp_name = f"{name}.expected.json"
    save_png_gray(HERE / png_name, canvas.w, canvas.h, canvas.buf)
    payload = {
        "name": name,
        "image": png_name,
        "width": canvas.w,
        "height": canvas.h,
        "kind": "attendance",
        "layout": 1,
        "qr_corners": [[round(x, 2), round(y, 2)] for x, y in qr_corners],
        **meta,
    }
    (HERE / exp_name).write_text(json.dumps(payload, indent=2) + "\n")
    return {"name": name, "image": png_name, "expected": exp_name}


def main() -> None:
    manifest = []

    clean_marks: dict[tuple[int, int], list[tuple[str, bool, bool]]] = {
        (2, 0): [("absent", False, False)],
        (5, 0): [("late", False, False)],
        (9, 0): [("excused", False, False)],
    }
    clean_taken = {0: True, 1: False, 2: False, 3: False, 4: False}
    clean_paper, clean_qr = render_attendance_sheet(5, 16, clean_marks, clean_taken)
    clean_desk, clean_desk_qr = place_on_desk(clean_paper, clean_qr)
    ans, tmap, cutoff = build_expected_answers(5, 16, clean_marks, clean_taken)
    clean_meta = {"day_count": 5, "pupil_count": 16, "page": 1, "expected_error": None, "exceeds_doubt_cutoff": cutoff, "taken": tmap, "answers": ans}

    manifest.append(write_fixture("attendance_clean", clean_desk, clean_desk_qr, clean_meta))

    r90, qr90 = rotate_90_cw(clean_desk, clean_desk_qr)
    manifest.append(write_fixture("attendance_rotated_90", r90, qr90, clean_meta))

    r180, qr180 = rotate_180(clean_desk, clean_desk_qr)
    manifest.append(write_fixture("attendance_upside_down", r180, qr180, clean_meta))

    tilted, qr_t = perspective_tilt(clean_desk, clean_desk_qr)
    manifest.append(write_fixture("attendance_tilted", tilted, qr_t, clean_meta))

    for name, marks, fold_rows, pupil_count, page in [
        ("attendance_faint", {(3, 0): [("absent", True, False)]}, (), 16, 1),
        ("attendance_double", {(4, 0): [("absent", False, False), ("late", False, False)]}, (), 16, 1),
        ("attendance_underlined", {(4, 0): [("absent", False, False), ("late", False, True)]}, (), 16, 1),
        ("attendance_folded", {(11, 0): [("absent", False, False)]}, (4, 5, 6), 16, 1),
        (
            "attendance_mostly_doubtful",
            {
                (0, 0): [("absent", True, False)],
                (1, 0): [("late", True, False)],
                (2, 0): [("absent", False, False), ("late", False, False)],
                (3, 0): [("excused", True, False)],
                (4, 0): [("absent", False, False), ("excused", False, False)],
                (5, 0): [("late", True, False)],
            },
            (),
            16,
            1,
        ),
        ("attendance_page2", {(1, 0): [("absent", False, False)], (7, 0): [("absent", False, False)], (12, 0): [("excused", False, False)]}, (), 15, 2),
    ]:
        t = {0: True, 1: False, 2: False, 3: False, 4: False}
        dc = 1 if name == "attendance_mostly_doubtful" else 5
        p, qr = render_attendance_sheet(dc, pupil_count, marks, {d: (d == 0) for d in range(dc)}, fold_rows=fold_rows)
        desk, dqr = place_on_desk(p, qr)
        ans, tmap, cutoff = build_expected_answers(dc, pupil_count, marks, {d: (d == 0) for d in range(dc)}, fold_rows=fold_rows)
        manifest.append(
            write_fixture(
                name,
                desk,
                dqr,
                {"day_count": dc, "pupil_count": pupil_count, "page": page, "expected_error": None, "exceeds_doubt_cutoff": cutoff, "taken": tmap, "answers": ans},
            )
        )

    # Error frames.
    dark = Canvas(clean_desk.w, clean_desk.h, 18)
    for i, v in enumerate(clean_desk.buf):
        dark.buf[i] = max(0, int(v * 0.14))
    manifest.append(write_fixture("frame_too_dark", dark, clean_desk_qr, {"day_count": 5, "pupil_count": 16, "expected_error": "too_dark"}))

    blurry = box_blur(box_blur(clean_desk, radius=8), radius=8)
    manifest.append(write_fixture("frame_blurry", blurry, clean_desk_qr, {"day_count": 5, "pupil_count": 16, "expected_error": "blurry"}))

    mini = scale_down(clean_paper, 0.55)
    two = Canvas(mini.w * 2 + 120, mini.h + 120, DESK_LUMA)
    for offset_x in (40, mini.w + 80):
        for y in range(mini.h):
            off_d = (y + 60) * two.w + offset_x
            two.buf[off_d : off_d + mini.w] = mini.buf[y * mini.w : (y + 1) * mini.w]
    two_qr = [[40 + x * 0.55, 60 + y * 0.55] for x, y in clean_qr]
    manifest.append(write_fixture("frame_two_sheets", two, two_qr, {"day_count": 5, "pupil_count": 16, "expected_error": "two_sheets"}))

    (HERE / "manifest.json").write_text(json.dumps({"version": 1, "fixtures": manifest}, indent=2) + "\n")
    print(f"Generated {len(manifest)} attendance fixtures in {HERE}")

    memo_manifest = generate_memo_fixtures()
    (HERE / "memo_manifest.json").write_text(json.dumps({"version": 1, "fixtures": memo_manifest}, indent=2) + "\n")
    print(f"Generated {len(memo_manifest)} recitation/start fixtures in {HERE}")

    extras_manifest = generate_extras_fixtures()
    (HERE / "extras_manifest.json").write_text(json.dumps({"version": 1, "fixtures": extras_manifest}, indent=2) + "\n")
    print(f"Generated {len(extras_manifest)} exercises/term/availability fixtures in {HERE}")


def render_landscape_grid(sheet_key: str, pupil_count: int, marks: dict[tuple[int, str], list[tuple[str, bool, bool]]], ink_cells: list[tuple[int, str]]) -> tuple[Canvas, list[list[float]]]:
    spec = LAYOUT["sheets"][sheet_key]
    pw = int(round(spec["page_width_mm"] * PX_PER_MM))   # 1188
    ph = int(round(spec["page_height_mm"] * PX_PER_MM))  # 840
    tbl = spec["table"]
    c = Canvas(pw, ph, PAPER_LUMA)

    # 4 black corner marks (5 mm square, 5 mm inset).
    cm = LAYOUT["corner_marks"]
    cm_s = mm(cm["size_mm"])
    cm_i = mm(cm["inset_mm"])
    for x, y in [(cm_i, cm_i), (pw - cm_i - cm_s, cm_i), (pw - cm_i - cm_s, ph - cm_i - cm_s), (cm_i, ph - cm_i - cm_s)]:
        c.fill_rect(x, y, x + cm_s, y + cm_s, 10)

    # Top-left RTL QR placeholder.
    qr_x0, qr_y0, qr_s = mm(13), mm(11), mm(22)
    c.fill_rect(qr_x0, qr_y0, qr_x0 + qr_s, qr_y0 + qr_s, 30)
    c.fill_rect(qr_x0 + 8, qr_y0 + 8, qr_x0 + qr_s - 8, qr_y0 + qr_s - 8, PAPER_LUMA)
    c.fill_rect(qr_x0 + 18, qr_y0 + 18, qr_x0 + qr_s - 18, qr_y0 + qr_s - 18, 25)
    qr_corners = [[qr_x0, qr_y0], [qr_x0 + qr_s, qr_y0], [qr_x0 + qr_s, qr_y0 + qr_s], [qr_x0, qr_y0 + qr_s]]

    # Outer table borders and column dividers.
    left = mm(tbl["left_mm"])
    right = mm(tbl["right_mm"])
    top = mm(tbl["top_mm"])
    head_h = mm(tbl["header_height_mm"])
    row_h = mm(tbl["row_height_mm"])
    rows_total = tbl["rows_per_page"]
    bottom = top + head_h + rows_total * row_h

    c.fill_rect(left, top, right, top + 2, 70)
    c.fill_rect(left, top + head_h, right, top + head_h + 2, 70)
    c.fill_rect(left, bottom, right, bottom + 2, 70)
    for r in range(rows_total + 1):
        ry = top + head_h + r * row_h
        c.fill_rect(left, ry, right, ry + 1, 140)

    cols = tbl["columns_rtl"]
    col_rects: dict[str, tuple[float, float]] = {}
    cursor = right
    for col in cols:
        w_px = mm(col["width_mm"])
        col_rects[col["key"]] = (cursor - w_px, cursor)
        c.fill_rect(cursor - 1, top, cursor + 1, bottom, 140)
        cursor -= w_px
    c.fill_rect(left, top, left + 2, bottom, 70)
    c.fill_rect(right - 2, top, right, bottom, 70)

    # Circles and marks.
    rad = mm(tbl["circle_diameter_mm"] / 2.0)
    for r in range(pupil_count):
        cy = top + head_h + (r + 0.5) * row_h
        for col in cols:
            if col["kind"] != "circle":
                continue
            x0, x1 = col_rects[col["key"]]
            cx = (x0 + x1) * 0.5
            c.draw_circle_ring(cx, cy, rad, 1.8, 35)
            for mk_key, faint, underlined in marks.get((r, col["group"]), []):
                if mk_key == col["key"]:
                    c.draw_cross(cx, cy, rad, faint=faint)
                    if underlined:
                        c.draw_underline(cx, cy, rad)

    # Simulated handwriting strokes inside handwriting cells.
    for r, col_key in ink_cells:
        if col_key not in col_rects:
            continue
        x0, x1 = col_rects[col_key]
        y0 = top + head_h + r * row_h
        y1 = y0 + row_h
        mid_y = (y0 + y1) * 0.5
        span_x0 = x0 + 8
        span_x1 = x1 - 8
        if span_x1 > span_x0 + 4:
            c.draw_line(span_x0, mid_y + 2, span_x1, mid_y - 3, 2.4, 30)
            c.draw_line(span_x0 + 6, mid_y - 4, span_x1 - 4, mid_y + 4, 2.2, 35)

    # Optional bottom handwriting box (exercises new_exercises area).
    bhb = tbl.get("bottom_handwriting_box")
    if bhb is not None and any(col_key == bhb["key"] for _, col_key in ink_cells):
        bx0 = mm(bhb["left_mm"])
        by0 = mm(bhb["top_mm"])
        bx1 = bx0 + mm(bhb["width_mm"])
        by1 = by0 + mm(bhb["height_mm"])
        c.fill_rect(bx0, by0, bx1, by0 + 1, 140)
        c.fill_rect(bx0, by1 - 1, bx1, by1, 140)
        for row_i in range(3):
            y_mid = by0 + (row_i + 0.5) * (by1 - by0) / 3.0
            c.draw_line(bx0 + 30, y_mid + 2, bx0 + 260, y_mid - 3, 2.5, 30)
            c.draw_line(bx0 + 60, y_mid - 4, bx0 + 310, y_mid + 3, 2.2, 35)

    return c, qr_corners


def expected_memo_groups(sheet_key: str, pupil_count: int, marks: dict[tuple[int, str], list[tuple[str, bool, bool]]]) -> list[dict]:
    cols = LAYOUT["sheets"][sheet_key]["table"]["columns_rtl"]
    groups: list[str] = []
    for col in cols:
        if col["kind"] == "circle" and col["group"] not in groups:
            groups.append(col["group"])
    val_map = {
        "owed_all": "all", "owed_half": "half",
        "new_mastered": "mastered", "new_memorized": "memorized", "new_revision": "revision",
        "review_mastered": "mastered", "review_memorized": "memorized", "review_revision": "revision",
        "next_5": "5", "next_10": "10", "next_20": "20",
        "unit_surah": "surah", "unit_verses": "verses", "unit_page": "page",
        "unit_eighth": "eighth", "unit_quarter": "quarter", "unit_half": "half", "unit_hizb": "hizb",
    }
    out = []
    for r in range(pupil_count):
        for g in groups:
            chosen = marks.get((r, g), [])
            marked = [(k, ul) for k, f, ul in chosen if not f]
            faint = [k for k, f, _ in chosen if f]
            if not marked and not faint:
                status, reason, prop = "clear", None, ""
            elif len(marked) == 1 and not faint:
                status, reason, prop = "clear", None, val_map.get(marked[0][0], "1")
            elif len(marked) >= 2:
                ul = [k for k, is_ul in marked if is_ul]
                if len(ul) == 1:
                    status, reason, prop = "doubtful", "multiple_underlined", val_map[ul[0]]
                else:
                    status, reason, prop = "doubtful", "multiple", None
            else:
                status, reason, prop = "doubtful", "faint", None
            out.append({"row": r, "field": g, "status": status, "doubt_reason": reason, "proposed_value": prop})
    return out


def generate_memo_fixtures() -> list[dict]:
    items = []
    specs = [
        (
            "recitation_clean",
            "recitation",
            6,
            {
                (0, "owed"): [("owed_all", False, False)],
                (0, "new_grade"): [("new_mastered", False, False)],
                (0, "review_grade"): [("review_memorized", False, False)],
                (0, "next_repeat"): [("next_10", False, False)],
                (1, "owed"): [("owed_half", False, False)],
                (1, "new_grade"): [("new_revision", False, False)],
                (1, "next_repeat"): [("next_20", False, False)],
                (2, "new_grade"): [("new_memorized", False, False)],
                (2, "next_repeat"): [("next_5", False, False)],
            },
            [(2, "other_passage")],
        ),
        (
            "recitation_doubtful",
            "recitation",
            6,
            {
                (0, "new_grade"): [("new_mastered", True, False)],
                (1, "review_grade"): [("review_mastered", False, False), ("review_memorized", False, False)],
                (2, "next_repeat"): [("next_5", False, False), ("next_10", False, True)],
                (3, "owed"): [("owed_all", False, False)],
            },
            [(0, "other_passage")],
        ),
        (
            "start_clean",
            "start",
            8,
            {
                (0, "unit"): [("unit_surah", False, False)],
                (1, "unit"): [("unit_verses", False, False)],
                (2, "unit"): [("unit_page", False, False)],
                (3, "unit"): [("unit_eighth", False, False)],
                (4, "unit"): [("unit_quarter", False, False)],
                (5, "unit"): [("unit_half", False, False)],
                (6, "unit"): [("unit_hizb", False, False)],
            },
            [(1, "unit_size"), (0, "start_surah"), (0, "start_verse"), (1, "start_surah")],
        ),
    ]
    for name, kind, pupil_count, marks, ink_cells in specs:
        paper, qr = render_landscape_grid(kind, pupil_count, marks, ink_cells)
        desk, dqr = place_on_desk(paper, qr)
        ans = expected_memo_groups(kind, pupil_count, marks)
        handwriting_keys = [f"{r}:{k}" for r, k in ink_cells]
        items.append(
            write_fixture(
                name,
                desk,
                dqr,
                {
                    "kind": kind,
                    "pupil_count": pupil_count,
                    "page": 1,
                    "answers": ans,
                    "handwriting_keys": handwriting_keys,
                },
            )
        )
    return items


def generate_extras_fixtures() -> list[dict]:
    items = []
    specs = [
        (
            "exercises_clean",
            "exercises",
            6,
            {
                (0, "ex_0"): [("ex_0", False, False)],
                (0, "ex_2"): [("ex_2", False, False)],
                (1, "ex_1"): [("ex_1", False, False)],
                (2, "ex_0"): [("ex_0", True, False)],
                (3, "ex_4"): [("ex_4", False, False)],
            },
            [(-1, "new_exercises")],
            ["sheet:new_exercises"],
        ),
        (
            "term_clean",
            "term",
            4,
            {
                (0, "ch_0"): [("ch_0", False, False)],
                (0, "ch_3"): [("ch_3", False, False)],
                (0, "ch_6"): [("ch_6", False, False)],
                (1, "ch_1"): [("ch_1", False, False)],
                (1, "back_note"): [("back_note", False, False)],
                (2, "ch_4"): [("ch_4", False, False)],
                (2, "ch_7"): [("ch_7", False, False)],
                (3, "ch_2"): [("ch_2", False, False)],
            },
            [(0, "goal_new"), (2, "goal_review")],
            ["0:goal_new", "2:goal_review"],
        ),
        (
            "availability_clean",
            "availability",
            7,
            {
                (0, "h_08"): [("h_08", False, False)],
                (0, "h_09"): [("h_09", False, False)],
                (1, "h_14"): [("h_14", False, False)],
                (1, "h_15"): [("h_15", False, False)],
                (2, "h_10"): [("h_10", True, False)],
                (4, "h_18"): [("h_18", False, False)],
                (4, "h_19"): [("h_19", False, False)],
            },
            [],
            [],
        ),
    ]
    for name, kind, pupil_count, marks, ink_cells, hw_keys in specs:
        paper, qr = render_landscape_grid(kind, pupil_count, marks, ink_cells)
        desk, dqr = place_on_desk(paper, qr)
        ans = expected_memo_groups(kind, pupil_count, marks)
        items.append(
            write_fixture(
                name,
                desk,
                dqr,
                {
                    "kind": kind,
                    "pupil_count": pupil_count,
                    "page": 1,
                    "answers": ans,
                    "handwriting_keys": hw_keys,
                },
            )
        )
    return items


if __name__ == "__main__":
    main()
