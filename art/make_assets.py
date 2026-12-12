#!/usr/bin/env python3
"""Writes Clanker Naval's starter sprites as clanker `.sprites` text.

Every sprite is rows of palette keys. The big ones (ships, decks) are drawn by the
functions below, with each size deciding for itself what detail it keeps; the
smallest ships and the effects are drawn by hand as literal rows.

    python3 make_assets.py OUT_DIR
"""

import math
import sys
from pathlib import Path


# --------------------------------------------------------------------------- grid

class Grid:
    def __init__(self, w, h, fill="."):
        self.w, self.h = w, h
        self.px = [[fill] * w for _ in range(h)]

    def get(self, x, y):
        if 0 <= x < self.w and 0 <= y < self.h:
            return self.px[y][x]
        return "."

    def set(self, x, y, k):
        x, y = int(round(x)), int(round(y))
        if 0 <= x < self.w and 0 <= y < self.h:
            self.px[y][x] = k

    def rect(self, x0, y0, x1, y1, k):
        """Inclusive integer rectangle."""
        for y in range(int(y0), int(y1) + 1):
            for x in range(int(x0), int(x1) + 1):
                self.set(x, y, k)

    def line(self, x0, y0, x1, y1, k):
        x0, y0, x1, y1 = (int(round(v)) for v in (x0, y0, x1, y1))
        dx, dy = abs(x1 - x0), -abs(y1 - y0)
        sx, sy = (1 if x0 < x1 else -1), (1 if y0 < y1 else -1)
        err = dx + dy
        while True:
            self.set(x0, y0, k)
            if x0 == x1 and y0 == y1:
                return
            e2 = 2 * err
            if e2 >= dy:
                err += dy
                x0 += sx
            if e2 <= dx:
                err += dx
                y0 += sy

    def poly(self, pts, k, only=None):
        """Scanline fill of a polygon, pixel centers inside."""
        ys = [p[1] for p in pts]
        for y in range(max(0, int(min(ys))), min(self.h, int(max(ys)) + 2)):
            cy = y + 0.5
            xs = []
            n = len(pts)
            for i in range(n):
                (ax, ay), (bx, by) = pts[i], pts[(i + 1) % n]
                if (ay <= cy < by) or (by <= cy < ay):
                    xs.append(ax + (cy - ay) * (bx - ax) / (by - ay))
            xs.sort()
            for a, b in zip(xs[0::2], xs[1::2]):
                for x in range(int(math.ceil(a - 0.5)), int(math.floor(b - 0.5)) + 1):
                    if only is None or self.get(x, y) in only:
                        self.set(x, y, k)

    def ellipse(self, cx, cy, rx, ry, k, only=None):
        for y in range(int(cy - ry) - 1, int(cy + ry) + 2):
            for x in range(int(cx - rx) - 1, int(cx + rx) + 2):
                ddx = (x + 0.5 - cx) / max(rx, 0.01)
                ddy = (y + 0.5 - cy) / max(ry, 0.01)
                if ddx * ddx + ddy * ddy <= 1.0:
                    if only is None or self.get(x, y) in only:
                        self.set(x, y, k)

    def replace(self, frm, to, region=None):
        for y in range(self.h):
            for x in range(self.w):
                if self.px[y][x] == frm and (region is None or region(x, y)):
                    self.px[y][x] = to

    def rows(self):
        return ["".join(r) for r in self.px]

    def trim(self, keep_origin):
        """Crops transparent margins, returning the new origin."""
        ox, oy = keep_origin
        used = [(x, y) for y in range(self.h) for x in range(self.w) if self.px[y][x] != "."]
        x0 = min(p[0] for p in used)
        x1 = max(p[0] for p in used)
        y0 = min(p[1] for p in used)
        y1 = max(p[1] for p in used)
        self.px = [row[x0:x1 + 1] for row in self.px[y0:y1 + 1]]
        self.w, self.h = x1 - x0 + 1, y1 - y0 + 1
        return ox - x0, oy - y0


def parse(text):
    """Literal rows, as written in this file, into a Grid."""
    rows = [r for r in text.strip("\n").split("\n")]
    rows = [r.strip() for r in rows]
    w = max(len(r) for r in rows)
    g = Grid(w, len(rows))
    for y, r in enumerate(rows):
        for x, ch in enumerate(r.ljust(w, ".")):
            g.px[y][x] = ch
    return g


# --------------------------------------------------------------------------- output

class Sheet:
    def __init__(self, heading):
        self.out = [heading.rstrip() + "\n"]

    def sprite(self, name, frames, origin=None, shade=False, outline=False,
               rotsprite=None, comment=None):
        w = max(f.w for f in frames)
        h = max(f.h for f in frames)
        for f in frames:
            assert f.w == w and f.h == h, (name, f.w, f.h, w, h)
        lines = []
        if comment:
            for c in comment.strip().split("\n"):
                lines.append("# " + c.strip())
        lines.append(f"sprite {name}")
        if origin is not None:
            lines.append(f"origin {int(origin[0])} {int(origin[1])}")
        if rotsprite:
            lines.append(f"rotsprite {rotsprite}")
        if shade:
            lines.append("shade topleft")
        if outline:
            lines.append("outline ramp k")
        for i, f in enumerate(frames):
            if i:
                lines.append("")
            lines.extend(f.rows())
        self.out.append("\n".join(lines) + "\n")

    def write(self, path):
        Path(path).write_text("\n".join(self.out))


# --------------------------------------------------------------------------- side-view ship

LIVERY = {
    # hull, band, port lid, upper works, rail, ensign field, ensign mark, sails
    "player": dict(hull="a", hull_dark="k", band="s", band_dark="r", lid="a",
                   upper="a", rail="h", flag="y", flag_mark="w", sail="j",
                   sail_dark="i", sail_light="l"),
    "enemy": dict(hull="g", hull_dark="f", band="n", band_dark="m", lid="m",
                  upper="f", rail="h", flag="n", flag_mark="q", sail="j",
                  sail_dark="i", sail_light="l"),
}


# The layers a ship broadside is drawn in, so the game can leave out a mast that
# has gone by the board: her hull (with the bowsprit and the ensign) and each mast
# with its yards, sails, tops and the rigging that holds it up. The jibs go with
# the foremast, whose stay they are bent to.
PARTS = ("hull", "fore", "main", "mizzen")
MAST_PARTS = ("fore", "main", "mizzen")


def side_ship(L, livery_name, part=None):
    """A two-decked, three-masted warship seen broadside, bow to the right.

    L is the hull's length at the waterline in pixels. The drawing decides its
    detail from L, so a far ship is a simpler drawing, not a shrunk one.
    `part` draws one of PARTS alone, None the whole ship.
    Returns (grid, origin) with the origin on the waterline under the mainmast.
    """

    def want(p):
        return part is None or part == p

    lv = LIVERY[livery_name]
    left = max(2, round(0.07 * L))
    right = max(3, round(0.34 * L))
    top = round(0.86 * L) + 3
    below = max(1, round(0.025 * L))
    W = left + L + right
    H = top + below + 1
    g = Grid(W, H)
    wl = top  # the waterline row

    def X(u):  # u from 0 at the stern to 100 at the stem
        return left + u * L / 100.0

    def Y(a):  # a: height above the waterline in hull lengths
        return wl - a * L

    big = L >= 180
    mid = L >= 100
    small = L >= 56
    tiny = L >= 40

    # ---- hull: sheer rising aft to the quarterdeck and a little at the bow
    def sheer(u):
        base = 0.150
        aft = 0.055 * max(0.0, (40 - u) / 40.0) ** 1.4
        fore = 0.025 * max(0.0, (u - 78) / 22.0) ** 2
        return base + aft + fore

    pts = []
    for i in range(0, 101, 2):
        u = i
        pts.append((X(u), Y(sheer(u))))
    # stem: curves forward and down to the waterline
    pts.append((X(101.5), Y(sheer(100) - 0.02)))
    pts.append((X(101.0), Y(0.08)))
    pts.append((X(98.5), Y(0.0)))
    pts.append((X(96), wl + below + 1))
    pts.append((X(6), wl + below + 1))
    pts.append((X(3), Y(0.0)))
    # stern: the counter and transom rake aft as they rise
    pts.append((X(1.0), Y(0.10)))
    pts.append((X(-1.5), Y(sheer(0) - 0.01)))
    g.poly(pts, lv["hull"])

    hull_keys = {lv["hull"]}

    def in_hull(x, y):
        return g.get(x, y) in hull_keys

    # darker below the lower wale: the hull curves away from the light
    dark_from = Y(0.035)
    for y in range(int(dark_from), H):
        for x in range(W):
            if g.get(x, y) == lv["hull"]:
                g.set(x, y, lv["hull_dark"])
    hull_keys.add(lv["hull_dark"])

    # ---- the two gun decks: bands, and ports on them
    port = max(1, round(0.032 * L))
    decks = [0.058, 0.112]  # center height of each row of ports
    port_us = [33, 50, 67]
    if True:  # every drawn size keeps its bands: they carry the livery to the horizon
        for a in (decks if tiny else decks[1:]):
            band_h = max(1, round(0.026 * L)) if mid else 1
            y0 = round(Y(a) - band_h / 2.0)
            for y in range(y0, y0 + band_h):
                for x in range(W):
                    if g.get(x, y) in hull_keys:
                        g.set(x, y, lv["band"])
            if big:  # a dark line under each band: the wale's shadow
                for x in range(W):
                    if g.get(x, y0 + band_h) in hull_keys:
                        g.set(x, y0 + band_h, lv["hull_dark"])
        if L >= 40:
            for a in decks:
                for u in port_us:
                    cx, cy = X(u), Y(a)
                    if port >= 3:
                        x0 = round(cx - port / 2.0)
                        y0 = round(cy - port / 2.0)
                        g.rect(x0, y0, x0 + port - 1, y0 + port - 1, "k")
                        # the muzzle in the port, lit at its top left
                        r = max(1, port // 3)
                        mx, my = x0 + port // 2, y0 + port // 2
                        g.rect(mx - r + 1, my - r + 1, mx + r - 1, my + r - 1, "b")
                        if r >= 2:
                            g.set(mx - r + 1, my - r + 1, "c")
                            g.set(mx, my, "a")
                        # the lid, hinged open above the port
                        if mid:
                            lid_h = max(1, port // 3)
                            g.rect(x0, y0 - lid_h - 1, x0 + port - 1, y0 - 2, lv["lid"])
                            g.rect(x0, y0 - 1, x0 + port - 1, y0 - 1, "k")
                    elif port == 2 or L >= 56:
                        x0 = round(cx - 1)
                        y0 = round(cy - 1)
                        g.rect(x0, y0, x0 + 1, y0 + 1, "k")
                    else:
                        g.set(cx, cy, "k")

    # ---- planking: only where there is room for it
    if big:
        step = max(4, round(0.022 * L))
        for a10 in range(0, 200):
            y = round(wl - 2 - a10 * step)
            if y < 0:
                break
            for x in range(W):
                if g.get(x, y) in (lv["hull"],) and g.get(x - 1, y) != ".":
                    # broken lines: plank butts every so often
                    if (x // max(12, L // 10) + a10) % 5 != 0:
                        g.set(x, y, lv["hull_dark"])

    # ---- the rail along the top of the hull, lit from above
    if small:
        for i in range(W * 2):
            u = (i / 2.0 - left) * 100.0 / L
            if -1 <= u <= 101:
                x = round(X(u))
                for y in range(H):
                    if g.get(x, y) != ".":
                        g.set(x, y, lv["rail"])
                        if mid:
                            g.set(x, y + 1, lv["rail"] if big else lv["upper"])
                        break

    # ---- stern gallery: lit windows, and a quarter badge
    if L >= 80:
        wh = max(1, round(0.018 * L))
        rows_ = 2 if big else 1
        for r in range(rows_):
            y = round(Y(0.165 - r * 0.04))
            for u in (1.5, 4.5, 7.5) if mid else (3.0,):
                x = round(X(u))
                ww = max(1, round(0.012 * L))
                g.rect(x, y, x + ww - 1, y + wh - 1, "q")
                if mid:
                    g.set(x, y, "w")
        if mid:  # gilt along the taffrail
            for u10 in range(-10, 90):
                u = u10 / 10.0
                x = round(X(u))
                for y in range(H):
                    if g.get(x, y) != ".":
                        g.set(x, y + (3 if big else 2), "s")
                        break

    # ---- figurehead and the cutwater's gilding
    if mid:
        fx, fy = X(101.2), Y(sheer(100) - 0.03)
        g.ellipse(fx, fy, max(1.5, 0.012 * L), max(2, 0.02 * L), "s")
        g.set(fx - 0.3 * max(1.5, 0.012 * L), fy - 0.5 * max(2, 0.02 * L), "q")

    # A mast alone: the hull drawn above only placed it, so clear it away.
    if not want("hull"):
        g.px = [["."] * W for _ in range(H)]

    # ---- masts, tops, yards and sails
    masts = [  # u, height above waterline (hull lengths), square sails?
        (80, 0.73, True),   # fore
        (52, 0.80, True),   # main
        (20, 0.60, False),  # mizzen: a spanker and a small topsail
    ]
    names = dict(zip((80, 52, 20), MAST_PARTS))
    mw = max(1, round(0.011 * L))

    def mast_x(u):
        return round(X(u))

    def draw_square_sail(mx, y_top, y_bot, half_top, half_bot, belly):
        """A square sail braced toward us: a trapezoid with a bellied foot."""
        pts = [(mx - half_top, y_top), (mx + half_top + 1, y_top),
               (mx + half_bot + 1, y_bot), (mx - half_bot, y_bot)]
        g.poly(pts, lv["sail"])
        # the foot bellies down in the middle
        if belly >= 1:
            for x in range(int(mx - half_bot), int(mx + half_bot) + 1):
                t = (x - mx) / max(1.0, half_bot)
                d = round(belly * (1 - t * t))
                for y in range(int(y_bot), int(y_bot) + d):
                    g.set(x, y, lv["sail"])
        if tiny:
            # lit along the top and left; in shadow along the right and foot
            yt, yb = int(round(y_top)), int(round(y_bot))
            for x in range(int(mx - half_top), int(mx + half_top) + 1):
                g.set(x, yt, lv["sail_light"])
            for y in range(yt, yb + int(belly) + 1):
                row = [x for x in range(W) if g.get(x, y) == lv["sail"]
                       and abs(x - mx) <= half_bot + 1]
                if row:
                    g.set(row[0], y, lv["sail_light"])
                    if small:
                        g.set(row[-1], y, lv["sail_dark"])
            if small:
                for x in range(int(mx - half_bot), int(mx + half_bot) + 1):
                    for y in range(int(y_bot) + int(belly) + 2, int(y_top), -1):
                        if g.get(x, y) == lv["sail"]:
                            g.set(x, y, lv["sail_dark"])
                            break
            if mid:  # seams, and the shadow the bunt casts
                seams = 4 if big else 3
                for s in range(1, seams):
                    sx = round(mx - half_top + s * (2 * half_top + 1) / seams)
                    for y in range(int(y_top) + 2, int(y_bot) + 1):
                        if g.get(sx, y) == lv["sail"]:
                            g.set(sx, y, lv["sail_dark"] if big else lv["sail"])
                cx = round(mx + half_bot * 0.50)
                y_mid = int(y_top + 0.35 * (y_bot - y_top))
                for y in range(y_mid, int(y_bot) + int(belly)):
                    for x in range(cx, cx + max(1, round(half_bot * 0.12))):
                        if g.get(x, y) == lv["sail"]:
                            g.set(x, y, lv["sail_dark"])
        # the yard above it
        g.line(mx - half_top - (1 if small else 0), y_top - 1,
               mx + half_top + (1 if small else 0), y_top - 1, "f" if small else "e")

    deck_y = {u: Y(sheer(u)) for u in (20, 52, 80)}
    for u, hgt, square in masts:
        if not want(names[u]):
            continue
        mx = mast_x(u)
        y0 = Y(hgt)
        y1 = deck_y[u]
        # sails first, so the mast reads in front of the canvas
        span = y1 - y0
        if square:
            spread = 0.152 if u == 52 else 0.136
            levels = [  # top, bottom, as fractions of the span from the top
                (0.70, 0.95),  # course
                (0.38, 0.66),  # topsail
                (0.16, 0.35),  # topgallant
            ]
            if L >= 136:
                levels.append((0.04, 0.14))  # royal
            for i, (ft, fb) in enumerate(levels):
                yt = y0 + ft * span
                yb = y0 + fb * span
                half_b = spread * L * (1.0 - 0.22 * i)
                half_t = half_b * 0.86
                belly = 0.08 * (yb - yt) if tiny else 0
                if not tiny:
                    belly = 0
                draw_square_sail(mx, yt, yb, half_t, half_b, belly)
        else:
            # mizzen topsail
            yt, yb = y0 + 0.30 * span, y0 + 0.55 * span
            draw_square_sail(mx, yt, yb, 0.06 * L, 0.075 * L, 0.06 * (yb - yt) if tiny else 0)
            # spanker: a gaff sail from the mast aft to the boom
            gaff_y = y0 + 0.60 * span
            boom_y = y1 - 0.03 * L
            gaff_end = (X(u - 17), gaff_y - 0.03 * L)
            boom_end = (X(u - 26), boom_y)
            pts = [(mx, gaff_y), gaff_end, boom_end, (mx, boom_y)]
            g.poly(pts, lv["sail"])
            if small:
                g.line(mx, gaff_y, gaff_end[0], gaff_end[1], "f")
                g.line(mx, boom_y, boom_end[0], boom_end[1], "f")
                g.line(gaff_end[0], gaff_end[1], boom_end[0], boom_end[1], lv["sail_dark"])
                for y in range(int(gaff_y), int(boom_y)):
                    xs = [x for x in range(W) if g.get(x, y) == lv["sail"]]
                    if xs:
                        g.set(xs[0], y, lv["sail_light"])
        # the mast itself, in front of its sails
        g.rect(mx - mw // 2, y0, mx - mw // 2 + mw - 1, y1, "f")
        if mw >= 2:
            g.line(mx - mw // 2, y0, mx - mw // 2, y1, "g")
        # tops and crosstrees
        if small:
            for ft in ((0.62 if square else 0.55), (0.30 if square else 0.28)):
                yt = round(y0 + ft * span)
                hw = max(1, round(0.025 * L))
                g.rect(mx - hw, yt, mx + hw, yt + max(0, round(0.006 * L)), "e")

    # ---- bowsprit and jibboom, and the jibs on the stays
    bx0, by0 = X(98), Y(sheer(100) - 0.005)
    bx1, by1 = X(132), Y(sheer(100) + 0.11)
    bw = max(1, round(0.009 * L))
    if want("hull"):
        for i in range(bw):
            g.line(bx0, by0 - i, bx1, by1 - i, "f")
    fore_x = mast_x(80)
    fore_top = Y(0.73)
    if tiny and want("fore"):
        jibs = [(0.30, 0.65), (0.13, 0.85)] if small else [(0.2, 0.8)]
        for ft, fb in jibs:
            # luff along the stay from the foremast to the jibboom
            hx, hy = fore_x + 1, fore_top + ft * (deck_y[80] - fore_top)
            tx, ty = bx0 + fb * (bx1 - bx0), by0 + fb * (by1 - by0) - 1
            clew = (hx + 0.35 * (tx - hx), ty + 0.02 * L)
            g.poly([(hx, hy), (tx, ty), clew], lv["sail"])
            if small:
                g.line(hx, hy, tx, ty, lv["sail_light"])
                g.line(tx, ty, clew[0], clew[1], lv["sail_dark"])

    # ---- standing rigging
    rig = "a" if mid else "b"
    if small:
        for u, hgt, square in masts:
            if not want(names[u]):
                continue
            mx = mast_x(u)
            y0 = Y(hgt) + 0.30 * (deck_y[u] - Y(hgt))
            yd = deck_y[u]
            chain = 5 if mid else 4
            for du in ((-chain, -chain * 0.5) if mid else (-chain,)):
                g.line(mx, y0, X(u + du), yd, rig)
            if big:
                g.line(mx, Y(hgt), X(u - chain * 1.4), yd, rig)
        # stays: fore to bowsprit, main to fore, mizzen to main
        if want("fore"):
            g.line(fore_x, fore_top + 2, bx1 - 1, by1, rig)
        if want("main"):
            g.line(mast_x(52), Y(0.80) + 2, fore_x, deck_y[80] - 0.06 * L, rig)
        if want("mizzen"):
            g.line(mast_x(20), Y(0.60) + 2, mast_x(52), deck_y[52] - 0.08 * L, rig)
        # the ensign staff's halyard and the main's backstay
        if want("main"):
            g.line(mast_x(52), Y(0.80), X(-1), Y(sheer(0)), rig)

    # ---- colors: the ensign aft and a pennant at the main truck
    if tiny and want("hull"):
        sx, sy = X(-1.5), Y(sheer(0))
        staff = max(2, round(0.06 * L))
        g.line(sx, sy, sx - round(0.01 * L), sy - staff, "f")
        fw, fh = max(2, round(0.07 * L)), max(2, round(0.045 * L))
        fx0, fy0 = round(sx - round(0.01 * L)) - fw, round(sy - staff)
        g.rect(fx0, fy0, fx0 + fw - 1, fy0 + fh - 1, lv["flag"])
        if mid:
            g.rect(fx0, fy0 + fh // 2, fx0 + fw - 1, fy0 + fh // 2, lv["flag_mark"])
            g.rect(fx0 + fw // 2, fy0, fx0 + fw // 2, fy0 + fh - 1, lv["flag_mark"])
    if tiny and want("main"):
        mx, my = mast_x(52), Y(0.80)
        plen = max(3, round(0.12 * L))
        for i in range(plen):
            th = max(0, round((1 - i / plen) * max(1, 0.012 * L)))
            wave = round(math.sin(i / max(2.0, plen / 3.0)) * max(0.0, 0.006 * L))
            for t in range(-th, 1):
                g.set(mx - 1 - i, my + 1 + t + wave + i // 6, lv["flag"])
    return g, (left + round(L * 0.5), wl)


# Hand-drawn far ships. The hull is a line, the sails a few pixels, and the farthest
# is hull-down: only the topsails show above the horizon, the strongest cue of range
# there is. `H` is the hull color, `B` the band, `S` the sail and `D` its shadow.
FAR_SHIPS = {
    22: """
..................DD.........
.............S....SS.........
.............SS..SSSS........
.....S.......SS..SSSS........
....SSS.....SSSS.SSSS........
....SSS.....SSSS.SSSS...S....
....SSS.....SSSS.SSSS..SS....
.....D.....SSSSSSSSSS.SSS....
...H.SS.....SSSSSSSSS.SSSS...
..HHHHHHHHHHHHHHHHHHHHHHHH...
..HBBBBBBBBBBBBBBBBBBBBBHHH..
...HHHHHHHHHHHHHHHHHHHHHH....
""",
    14: """
..........S.......
.....S...SSS......
..S..SS..SSS......
..SS.SS..SSS.S....
..SS.SSS.SSSSSS...
.HHHHHHHHHHHHHHH..
..HBBBBBBBBBBBHH..
""",
    8: """
...S.S....
.S.S.SS...
.SSSSSSS..
HHHHHHHHH.
""",
    4: """
.S.S..
SSSSS.
""",
}


# Where each far ship's masts stand, by column: canvas at or left of the first
# number is the mizzen's, up to the second the main's, the rest the foremast's
# with its jibs.
FAR_MAST_COLUMNS = {22: (8, 16), 14: (3, 8), 8: (1, 4), 4: (0, 2)}


def far_part(L, x, ch):
    """The part of a far ship one pixel of its drawing belongs to."""
    if ch in "HB":
        return "hull"
    mizzen, main = FAR_MAST_COLUMNS[L]
    return "mizzen" if x <= mizzen else "main" if x <= main else "fore"


def far_ship(L, livery_name, part=None):
    lv = LIVERY[livery_name]
    g = parse(FAR_SHIPS[L])
    for y in range(g.h):
        for x in range(g.w):
            ch = g.px[y][x]
            if ch != "." and part is not None and far_part(L, x, ch) != part:
                ch = "."
            g.px[y][x] = {"H": lv["hull"], "B": lv["band"], "S": lv["sail"],
                          "D": lv["sail_dark"]}.get(ch, ch)
    # origin: under the mainmast at the waterline (the bottom row for hull-down)
    return g, (g.w // 2, g.h - 1 if L > 4 else g.h)


LADDER = [320, 240, 180, 136, 104, 80, 60, 44, 32, 22, 14, 8, 4]


# --------------------------------------------------------------------------- top-down ship

def ship_top(layer):
    """The player's ship from above, bow to the right, 208 by 64.

    layer is "deck" (the weather deck the crew walk), "gundeck" (the lower deck,
    under it) or "sails" (yards and sails, drawn above everything).
    """
    L, B = 196, 52
    W, H = 228, 64
    g = Grid(W, H)
    cx, cy = 14, H // 2  # stern at cx

    def outline_pts(inset):
        pts = []
        # the hull's plan: a full, rounded body narrowing to the bow
        for i in range(0, 101):
            u = i / 100.0
            if u < 0.70:
                half = B / 2.0 * (0.80 + 0.20 * math.sin(min(1.0, u / 0.35) * math.pi / 2))
            else:
                t = (u - 0.70) / 0.30
                half = B / 2.0 * max(0.0, math.cos(t * math.pi / 2)) ** 0.9
            pts.append((cx + u * L, cy - max(0.0, half - inset)))
        back = [(x, 2 * cy - y) for (x, y) in reversed(pts)]
        return pts + back

    if layer == "sails":
        # three masts: fore and main square-rigged, the mizzen with a spanker
        for (mu, span, depth) in ((0.70, 74, 18), (0.45, 82, 20), (0.20, 60, 14)):
            mx = cx + mu * L
            half = span / 2.0
            # the sail bellies forward of its yard
            pts = [(mx - 1, cy - half), (mx + 1, cy - half)]
            for i in range(0, 21):
                t = -1 + i / 10.0
                pts.append((mx + 1 + depth * (1 - t * t), cy + t * (half - 2)))
            pts += [(mx + 1, cy + half), (mx - 1, cy + half)]
            g.poly(pts, "j")
            # lit along the forward curve, shadowed near the yard
            for y in range(H):
                xs = [x for x in range(W) if g.get(x, y) == "j" and abs(x - mx) < depth + 3]
                if xs:
                    g.set(xs[-1], y, "l")
                    if len(xs) > 3:
                        g.set(xs[0], y, "i")
                        g.set(xs[1], y, "i")
            # seams across the sail
            for s in (-0.5, 0.0, 0.5):
                y = round(cy + s * half)
                for x in range(int(mx), int(mx + depth + 2)):
                    if g.get(x, y) == "j":
                        g.set(x, y, "i")
            # the yard, and the mast cap
            g.rect(mx - 1, cy - half - 1, mx, cy + half + 1, "f")
            g.set(mx - 1, cy - half - 1, "g")
            g.ellipse(mx - 0.5, cy - 0.5, 2.2, 2.2, "e")
            g.ellipse(mx - 0.8, cy - 0.8, 1.0, 1.0, "g")
        # spanker boom and gaff aft of the mizzen, fore-and-aft
        mzx = cx + 0.20 * L
        g.poly([(mzx - 2, cy - 2), (mzx - 2, cy + 2), (cx - 8, cy + 3), (cx - 8, cy - 1)], "j")
        g.line(mzx - 2, cy, cx - 9, cy + 1, "f")
        # jibs out along the bowsprit
        bx = cx + L
        g.poly([(bx - 26, cy - 1), (bx + 10, cy - 1), (bx + 10, cy + 3), (bx - 26, cy + 5)], "j")
        g.line(bx - 26, cy - 1, bx + 10, cy - 1, "l")
        return g, (cx + L // 2, cy)

    # ---- hull and bulwark
    g.poly(outline_pts(0), "f")
    # the stern's flat transom
    g.rect(cx - 2, cy - B / 2 * 0.80 + 1, cx, cy + B / 2 * 0.80 - 1, "f")
    inner = outline_pts(3)
    deck_key = "g" if layer == "deck" else "f"
    g.poly(inner, deck_key, only={"f"})
    g.rect(cx + 1, cy - B / 2 * 0.80 + 3, cx + 3, cy + B / 2 * 0.80 - 3, deck_key)
    # the rail cap: lit on the side toward the top-left light
    for y in range(H):
        row = [x for x in range(W) if g.get(x, y) != "."]
        if not row:
            continue
    top_edge = {}
    for x in range(W):
        col = [y for y in range(H) if g.get(x, y) != "."]
        if col:
            top_edge[x] = col[0]
            g.set(x, col[0], "h")
            g.set(x, col[-1], "e")

    if layer == "deck":
        # planks run fore and aft, a line every 3 px, butts staggered
        for y in range(H):
            if (y - cy) % 3 == 0:
                for x in range(W):
                    if g.get(x, y) == "g":
                        butt = (x + (y * 7) % 23) % 31 == 0
                        g.set(x, y, "f" if not butt else "g")
            elif (y - cy) % 3 == 1:
                for x in range(W):
                    if g.get(x, y) == "g" and (x + y * 5) % 37 < 9:
                        g.set(x, y, "h")
        # quarterdeck break: a step up, aft of the mainmast
        qx = round(cx + 0.36 * L)
        for y in range(H):
            if g.get(qx, y) in ("g", "h", "f") and g.get(qx, y - 1) != "." and g.get(qx, y + 1) != ".":
                g.set(qx, y, "e")
                g.set(qx - 1, y, "h")
        # forecastle break
        fx_ = round(cx + 0.80 * L)
        for y in range(H):
            if g.get(fx_, y) in ("g", "h", "f") and g.get(fx_, y - 1) != "." and g.get(fx_, y + 1) != ".":
                g.set(fx_, y, "e")
                g.set(fx_ + 1, y, "h")
        # gratings over the hatches: open squares the gun deck shows through
        for hu, hw, hh in ((0.56, 12, 10), (0.30, 9, 8), (0.66, 7, 8)):
            hx = round(cx + hu * L)
            g.rect(hx, cy - hh // 2, hx + hw - 1, cy + hh // 2 - 1, "e")
            for yy in range(cy - hh // 2 + 1, cy + hh // 2 - 1, 2):
                for xx in range(hx + 1, hx + hw - 1, 2):
                    g.set(xx, yy, "f")
            g.line(hx, cy - hh // 2, hx + hw - 1, cy - hh // 2, "h")
        # a ladder down, forward of the main hatch
        lx = round(cx + 0.62 * L) + 2
        g.rect(lx, cy + 7, lx + 5, cy + 12, "e")
        for yy in range(cy + 8, cy + 12, 2):
            g.line(lx + 1, yy, lx + 4, yy, "h")
        # masts with their brass bands, and the fife rails round them
        for mu, r in ((0.70, 3.2), (0.45, 3.6), (0.20, 2.8)):
            mx = cx + mu * L
            g.rect(mx - 5, cy - 6, mx + 4, cy - 6, "f")
            g.rect(mx - 5, cy + 5, mx + 4, cy + 5, "f")
            g.ellipse(mx - 0.5, cy - 0.5, r, r, "f")
            g.ellipse(mx - 0.5, cy - 0.5, r - 1, r - 1, "g")
            g.set(mx - 1.5, cy - 1.5, "h")
            g.ellipse(mx - 0.5, cy - 0.5, r + 0.6, r + 0.6, "s", only={"g", "h", "f"})
            g.ellipse(mx - 0.5, cy - 0.5, r - 1, r - 1, "g")
            g.set(mx - 1.5, cy - 1.5, "h")
        # the capstan between main and mizzen: a drum with bars
        kx = round(cx + 0.33 * L)
        g.ellipse(kx, cy, 4.5, 4.5, "e")
        g.ellipse(kx, cy, 3.5, 3.5, "g")
        g.ellipse(kx - 0.5, cy - 0.5, 1.5, 1.5, "s")
        for a in range(4):
            ang = a * math.pi / 4
            g.line(kx + 4 * math.cos(ang), cy + 4 * math.sin(ang),
                   kx + 7 * math.cos(ang), cy + 7 * math.sin(ang), "h")
            g.line(kx - 4 * math.cos(ang), cy - 4 * math.sin(ang),
                   kx - 7 * math.cos(ang), cy - 7 * math.sin(ang), "h")
        # the helm: a double wheel athwartships, the binnacle forward of it
        hx = round(cx + 0.11 * L)
        for dy in (-7, 4):
            g.rect(hx - 1, cy + dy, hx + 1, cy + dy + 3, "f")
            g.line(hx - 2, cy + dy, hx - 2, cy + dy + 3, "h")
            g.line(hx + 2, cy + dy, hx + 2, cy + dy + 3, "e")
            for yy in (cy + dy - 1, cy + dy + 4):
                g.set(hx - 2, yy, "h")
                g.set(hx + 2, yy, "h")
        g.rect(hx - 1, cy - 3, hx + 1, cy + 3, "e")
        g.line(hx, cy - 3, hx, cy + 3, "h")
        bx = hx + 6
        g.rect(bx, cy - 2, bx + 3, cy + 1, "r")
        g.rect(bx + 1, cy - 1, bx + 2, cy, "q")
        # lanterns on the taffrail
        for dy in (-B // 2 + 8, 0, B // 2 - 8):
            g.set(cx + 1, cy + dy, "q")
            g.set(cx + 2, cy + dy, "p")
        # gun ports along the rails: 3 a side on this deck, the guns drawn apart
        for gu in (0.28, 0.50, 0.66):
            gx = round(cx + gu * L)
            for side in (-1, 1):
                ys = [y for y in range(H) if g.get(gx, y) != "."]
                edge = ys[0] if side < 0 else ys[-1]
                g.rect(gx - 2, edge, gx + 2, edge, "k")
                inner_y = edge + 1 if side < 0 else edge - 1
                g.set(gx - 3, inner_y, "e")
                g.set(gx + 3, inner_y, "e")
    else:  # gundeck
        # dark planks, beams across every 12 px, lantern pools
        for y in range(H):
            if (y - cy) % 4 == 0:
                for x in range(W):
                    if g.get(x, y) == "f":
                        g.set(x, y, "e")
        for x in range(cx + 8, cx + L - 20, 12):
            for y in range(H):
                if g.get(x, y) in ("f", "e") and g.get(x, y - 1) != "." and g.get(x, y + 1) != ".":
                    g.set(x, y, "g" if (y + x) % 9 else "h")
        for lu in (0.30, 0.50, 0.66):
            lx = round(cx + lu * L)
            g.ellipse(lx, cy, 5, 4, "g", only={"f", "e"})
            g.rect(lx - 1, cy - 1, lx, cy, "q")
            g.set(lx - 1, cy - 1, "w")
        # the masts pass through, and the ladder comes down
        for mu, r in ((0.70, 3.2), (0.45, 3.6), (0.20, 2.8)):
            mx = cx + mu * L
            g.ellipse(mx - 0.5, cy - 0.5, r, r, "f")
            g.ellipse(mx - 0.5, cy - 0.5, r - 1, r - 1, "g")
        lx = round(cx + 0.62 * L) + 2
        g.rect(lx, cy + 7, lx + 5, cy + 12, "h")
        for yy in range(cy + 8, cy + 12, 2):
            g.line(lx + 1, yy, lx + 4, yy, "e")
        # shot racks by each gun, and the ports
        for gu in (0.28, 0.50, 0.66):
            gx = round(cx + gu * L)
            for side in (-1, 1):
                ys = [y for y in range(H) if g.get(gx, y) != "."]
                edge = ys[0] if side < 0 else ys[-1]
                g.rect(gx - 2, edge, gx + 2, edge, "k")
                ry = edge + 5 if side < 0 else edge - 5
                for i in range(3):
                    g.set(gx + 6 + i * 2, ry, "b")
                    g.set(gx + 6 + i * 2, ry - side, "a")
    # the bowsprit, out past the stem
    bx = cx + L
    g.rect(bx - 6, cy - 1, bx + 14, cy, "f")
    g.line(bx - 6, cy - 1, bx + 14, cy - 1, "g")
    return g, (cx + L // 2, cy)


# --------------------------------------------------------------------------- small things

CANNON_TOP = """
....aaaaaaaaaa..
..bbccccccccbba.
.abcccccccccbbak
..bbbbbbbbbbbba.
....aaaaaaaaaa..
"""

# The gun on its carriage, in the deck plan, muzzle to the right; the carriage is
# wood, the wheels iron-shod. Drawn flat for the engine to shade and outline.
CANNON_TOP_CARRIAGE = """
...ffffffff.....
.bbbbbbbbbbbbbbb
.bbbbbbbbbbbbbbb
.bbbbbbbbbbbbbbb
...ffffffff.....
"""


def cannon_top():
    """A 32-pounder on its truck carriage, from above, muzzle right. Three frames:
    run out, recoiling, and run in for loading."""
    frames = []
    for back in (0, 3, 6):
        g = Grid(22, 12)
        # carriage cheeks and trucks (wheels)
        g.rect(4 + 0, 2, 12, 9, "f")
        g.rect(5, 3, 11, 8, "g")
        for (wx, wy) in ((4, 1), (11, 1), (4, 9), (11, 9)):
            g.rect(wx, wy, wx + 2, wy + 1, "b")
        # the barrel: breech, cascabel, chase and muzzle swell
        bx = 3 + 6 - back
        g.rect(bx, 4, bx + 12, 7, "b")
        g.rect(bx + 12, 3, bx + 13, 8, "b")
        g.rect(bx - 2, 5, bx - 1, 6, "b")
        g.set(bx - 3, 5, "a")
        g.set(bx - 3, 6, "a")
        g.line(bx + 3, 4, bx + 3, 7, "a")
        # breeching rope, slack when run out, taut when recoiled
        g.line(1, 2 if back < 6 else 3, bx, 3, "i")
        g.line(1, 9 if back < 6 else 8, bx, 8, "i")
        frames.append(g)
    return frames


def gun_side():
    """The player's gun seen from the side, big, for the gun view's foreground: a
    32-pounder on its truck carriage. The carriage is one sprite and the barrel
    another, which the game turns about its trunnion for elevation. Drawn flat in
    ramp middles; the engine shades and outlines both."""
    # barrel: 132 by 22, muzzle to the right, trunnion at (40, 11)
    BW, BH = 132, 22
    barrel = Grid(BW, BH)
    cy = BH / 2.0 - 0.5
    def radius(x):
        # breech 10, tapering to 7 at the chase, a swell to 9 at the muzzle
        if x < 6:
            return 4 + x * 1.0
        if x < 46:
            return 10.0
        if x < 50:
            return 9.0
        if x < 120:
            return 9.0 - 2.0 * (x - 50) / 70.0
        return 8.6 if x < 128 else 9.0
    for x in range(BW):
        r = radius(x)
        for y in range(BH):
            if abs(y - cy) <= r:
                barrel.set(x, y, "b")
    # cascabel button behind the breech
    barrel.ellipse(2.5, cy + 0.5, 2.5, 3.0, "b")
    # reinforce rings and the muzzle astragal, in the dark key
    for x in (8, 44, 50, 118, 124):
        for y in range(BH):
            if barrel.get(x, y) == "b":
                barrel.set(x, y, "a")
    # vent and the touch hole's brass patch on top of the breech
    barrel.rect(14, int(cy - 10), 17, int(cy - 10), "s")
    # the bore at the muzzle
    barrel.rect(BW - 2, int(cy - 3), BW - 1, int(cy + 4), "k")
    barrel.set(40, int(cy), "a")
    barrel.set(41, int(cy), "a")

    # carriage: 104 by 52, its stepped cheek, axletrees and four trucks
    CW, CH = 104, 52
    car = Grid(CW, CH)
    # the cheek: a stepped bracket rising toward the front
    car.poly([(4, 34), (18, 34), (18, 28), (32, 28), (32, 22), (48, 22), (48, 15),
              (78, 15), (86, 24), (86, 36), (4, 40)], "g")
    # the trunnion's cap square, iron
    car.rect(50, 12, 62, 17, "b")
    car.ellipse(56, 14, 5, 3.5, "b")
    # the bed and quoin under the breech: a wedge of darker wood
    car.poly([(10, 26), (34, 24), (34, 30), (10, 32)], "f")
    car.rect(4, 36, 88, 40, "f")
    # bolts along the cheek
    for (bx, by) in ((12, 36), (26, 31), (40, 25), (60, 21), (78, 21), (80, 31)):
        car.rect(bx, by, bx + 1, by + 1, "a")
    # trucks: wood wheels with iron hubs
    for (wx, wy, r) in ((20, 42, 9), (72, 42, 9)):
        car.ellipse(wx, wy, r, r, "g")
        car.ellipse(wx, wy, r - 2.5, r - 2.5, "h")
        car.ellipse(wx, wy, 2.5, 2.5, "b")
    # breeching rope through a ring bolt, slack
    for x in range(86, 100):
        car.set(x, 30 + int(((x - 93) ** 2) / 20.0), "j")
    return car, barrel


SHOT_ROUND = ["""
.aa.
abca
abba
.aa.
""", """
ab
ba
"""]

# Chain shot: two balls on a chain, tumbling. Four frames of a half turn.
SHOT_CHAIN = ["""
..........
.ab.......
.bb.......
...c......
....c.....
.....c....
......c...
.......bb.
.......ba.
..........
""", """
..........
..........
..........
..........
ab.cccc.ab
bb......bb
..........
..........
..........
..........
""", """
..........
.......ab.
.......bb.
......c...
.....c....
....c.....
...c......
.bb.......
.ba.......
..........
""", """
...ab.....
...bb.....
....c.....
....c.....
.....c....
.....c....
.....c....
......bb..
......ba..
..........
"""]

# Grape: a canvas bag of iron balls as it leaves the gun, then the balls spread.
SHOT_GRAPE = ["""
..iii...
.ijjji..
ijbjbji.
ijjbjji.
ijbjbji.
.ijjji..
..iii...
........
""", """
...b....
.b...b..
..b.b...
b..b..b.
..b..b..
.b..b...
....b.b.
..b.....
"""]


# A shot hole in the hull or the deck plan: a dark hole with pale splinters
# sprung round it. Two frames, two shapes, so a row of them is not one stamp.
SCAR_TOP = ["""
..h..h.
...g...
.gekeg.
h.kke.h
.gekeg.
...g...
..h....
""", """
.h.....
..g.g.h
.gkke..
..ekkg.
.geeg..
h...g..
.....h.
"""]


def _h(*v):
    """A small deterministic hash in 0..1."""
    n = 2166136261
    for a in v:
        n = ((n ^ (int(a) & 0xFFFFFFFF)) * 16777619) & 0xFFFFFFFF
    return n / 4294967295.0


def splash(size):
    """A shot's splash: a column of water that leaps, breaks into spray and falls
    back into a ring of foam. Six frames, origin on the water."""
    if size == "far":
        return [parse(s) for s in ("""
....
....
....
.w..
""", """
....
....
.w..
w77.
""", """
....
.w..
w7w.
777w
""", """
.w..
w...
.7.w
w77.
""", """
....
w..w
....
.w7.
""", """
....
....
....
.77.
""")]
    H = {"near": 48, "mid": 24}[size]
    Wd = {"near": 32, "mid": 16}[size]
    heights = [0.30, 0.70, 1.00, 0.90, 0.55, 0.15]
    frames = []
    for i, hf in enumerate(heights):
        g = Grid(Wd, H)
        base = H - 1
        cx = Wd / 2.0 - 0.5
        top = base - hf * (H - 3)
        rising = i <= 2
        solid = 1.0 if i < 3 else (0.6 if i == 3 else 0.35)
        for y in range(int(top), base + 1):
            t = (base - y) / max(1.0, base - top)  # 0 at the foot, 1 at the top
            half = Wd * (0.10 + 0.10 * (1 - t) ** 2) * (1.0 + 0.35 * (1 - solid))
            half += (_h(y, i, 1) - 0.5) * Wd * 0.06
            if rising and t > 0.85:
                half *= 1.0 + (t - 0.85) * 4  # the crown flares
            for x in range(int(cx - half), int(cx + half) + 1):
                if _h(x, y, i) > solid and t > 0.15:
                    continue  # falling water breaks into holes
                off = abs(x - cx) / max(0.5, half)
                k = "w" if off < 0.35 and t > 0.25 else ("7" if off < 0.75 else "6")
                g.set(x, y, k)
        # spray: droplets thrown up and out from the crown
        n = 10 if size == "near" else 5
        for j in range(n):
            a = _h(j, 7) * math.pi
            r = (0.25 + 0.6 * _h(j, 9)) * Wd * 0.5 * (0.6 + 0.4 * i)
            dx = math.cos(a) * r
            dy = -math.sin(a) * r * 0.6 + (i - 2) * H * 0.07
            if i >= 1:
                g.set(cx + dx, top + dy + 2, "w" if j % 3 else "7")
        # foam ring at the foot, widening as the column falls
        fw = Wd * (0.18 + 0.07 * i)
        for x in range(int(cx - fw), int(cx + fw) + 1):
            if _h(x, i, 3) < 0.85:
                g.set(x, base, "w" if _h(x, i, 4) < 0.6 else "7")
            if size == "near" and abs(x - cx) < fw * 0.8 and _h(x, i, 5) < 0.7:
                g.set(x, base - 1, "7")
        frames.append(g)
    return frames


def muzzle_flash(size):
    """A gun's flash seen from abeam: a fan of fire out of the muzzle, pointing
    right, three frames from the first burst to the last licks."""
    if size == "far":
        return [parse(s) for s in ("""
.q.
qwq
.q.
""", """
.p.
pqp
.p.
""", """
...
.o.
...
""")]
    Wd, Hh = {"near": (40, 24), "mid": (20, 12)}[size]
    frames = []
    for i, (reach, spread) in enumerate(((1.0, 0.55), (0.75, 0.45), (0.45, 0.35))):
        g = Grid(Wd, Hh)
        cy = Hh / 2.0 - 0.5
        rx = Wd * reach
        for y in range(Hh):
            for x in range(Wd):
                fx = x / max(1.0, rx)
                fy = (y - cy) / (Hh / 2.0)
                # a teardrop of fire widening away from the muzzle
                lim = spread * (fx ** 0.6) * (1.0 - fx) * 2.2
                if 0 <= fx <= 1.0 and abs(fy) <= lim:
                    core = abs(fy) / max(0.01, lim)
                    if i == 0:
                        k = "w" if core < 0.35 and fx < 0.6 else ("q" if core < 0.7 else "p")
                    elif i == 1:
                        k = "q" if core < 0.4 and fx < 0.5 else ("p" if core < 0.8 else "o")
                    else:
                        k = "p" if core < 0.5 and fx < 0.6 else "o"
                    g.set(x, y, k)
        # sparks thrown ahead of the flame
        for j in range(3 if size == "near" else 1):
            sx = rx * (0.8 + 0.12 * j) + i * 2
            sy = cy + (j - 1) * Hh * 0.22
            if sx < Wd:
                g.set(sx, sy, "q" if i == 0 else "p")
        frames.append(g)
    return frames


def burst(size):
    """A flash seen end on, as from a gun pointed at us: a round bloom with spikes,
    three frames."""
    D = {"near": 28, "mid": 14}[size]
    frames = []
    for i, r in enumerate((0.48, 0.38, 0.26)):
        g = Grid(D, D)
        c = D / 2.0 - 0.5
        for y in range(D):
            for x in range(D):
                dx, dy = x - c, y - c
                dist = math.hypot(dx, dy) / (D / 2.0)
                ang = math.atan2(dy, dx)
                spike = 0.55 + 0.45 * abs(math.cos(ang * 4 + i))
                if dist <= r * 2 * spike:
                    t = dist / max(0.01, r * 2 * spike)
                    k = ["w", "q", "p"][i] if t < 0.35 else (["q", "p", "o"][i] if t < 0.7 else "o")
                    g.set(x, y, k)
        frames.append(g)
    return frames


BAYER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]


def smoke_puff(size):
    """Gunsmoke: a white billow that swells, drifts up and thins away. Five frames;
    the thinning is an ordered dither, so it stays in the palette and reads as
    haze rather than hatching."""
    D = {"near": 56, "mid": 28, "far": 10}[size]
    frames = []
    lobes = [(-0.20, 0.08, 0.46), (0.16, 0.12, 0.42), (0.0, -0.12, 0.50),
             (0.26, -0.04, 0.34), (-0.28, -0.08, 0.32), (0.06, 0.20, 0.36),
             (-0.08, -0.26, 0.30)]
    if size == "far":
        lobes = lobes[:3]
    for i in range(5):
        g = Grid(D, D)
        grow = 0.45 + 0.14 * i
        for j, (lx, ly, lr) in enumerate(lobes):
            cx = D / 2.0 + lx * D * grow
            cy = D * 0.55 + ly * D * grow - i * D * 0.04
            r = lr * D * grow / 2.0
            g.ellipse(cx, cy, r, r, "c")
        for j, (lx, ly, lr) in enumerate(lobes):
            cx = D / 2.0 + lx * D * grow
            cy = D * 0.55 + ly * D * grow - i * D * 0.04
            r = lr * D * grow / 2.0
            # lit toward the top left
            g.ellipse(cx - r * 0.22, cy - r * 0.25, r * 0.72, r * 0.72, "d", only={"c"})
        # the underside in shadow
        for x in range(D):
            col = [y for y in range(D) if g.get(x, y) != "."]
            for y in col[-max(1, D // 14):]:
                g.set(x, y, "b" if i < 3 else "c")
        # thin it as it ages
        keep = [16, 14, 10, 6, 3][i]
        for y in range(D):
            for x in range(D):
                if g.get(x, y) != "." and BAYER[y % 4][x % 4] >= keep:
                    g.set(x, y, ".")
        frames.append(g)
    return frames


def crew_top(livery):
    """A sailor from above, 10 by 12, walking right in four frames: a hat, the
    shoulders of a coat, arms that swing and feet that show as they stride.
    Flat fills; the engine shades and outlines."""
    coat = "y" if livery == "player" else "f"
    hat = "j" if livery == "player" else "n"
    band = "x" if livery == "player" else "m"
    frames = []
    for a in (2, 0, -2, 0):
        g = Grid(10, 12)
        # feet striding out ahead and behind
        if a:
            g.rect(6 + max(0, a // 2), 3, 7 + max(0, a // 2), 4, "a")
            g.rect(1 - min(0, a // 2) - 1, 7, 2 - min(0, a // 2) - 1, 8, "a")
        # shoulders, wider than the head
        g.rect(2, 1, 6, 10, coat)
        g.rect(3, 0, 5, 11, coat)
        # arms swinging fore and aft, hands in skin
        g.rect(3 + a, 0, 4 + a, 0, "u") if a else None
        g.rect(3 - a, 11, 4 - a, 11, "u") if a else None
        if not a:
            g.rect(4, 0, 4, 0, "u")
            g.rect(4, 11, 4, 11, "u")
        # head under a round hat with a band; the brim's front edge shows the face
        g.ellipse(4.5, 5.5, 2.6, 2.6, hat)
        g.set(4, 5, band)
        g.set(7, 5, "u")
        g.set(7, 6, "u")
        frames.append(g)
    return frames


def crew_side(size, livery):
    """A sailor on deck seen from the side, for the gun view, at three distances.
    Two frames: standing, and hauling or ramming."""
    coat = "y" if livery == "player" else "n"
    hat = "x" if livery == "player" else "m"
    if size == "near":
        rows = ["""
...HH...
..HHHH..
...uus..
...uuu..
..CCCC..
.uCCCCu.
.uCCCC..
..CCCC..
..jjjj..
..j..j..
..j..j..
..k..k..
""", """
...HH...
..HHHH..
...uus..
...uuu..
..CCCC.u
..CCCCu.
..CCCC..
..CCCC..
..jjjj..
.jj..j..
.j...j..
.k...k..
"""]
    elif size == "mid":
        rows = ["""
.H.
.u.
CCC
.C.
.j.
j.j
""", """
.H.
.uu
CC.
.C.
.j.
j.j
"""]
    else:
        rows = ["""
H
C
j
""", """
H
C
.
"""]
    frames = []
    for r in rows:
        g = parse(r)
        for y in range(g.h):
            for x in range(g.w):
                g.px[y][x] = {"H": hat, "C": coat}.get(g.px[y][x], g.px[y][x])
        frames.append(g)
    return frames


def sea_top():
    """The chart sea, 32 by 32, tiling, in four frames. Flat sea_5 with short wave
    strokes of two or three pixels that drift one pixel a frame."""
    frames = []
    strokes = [(3, 4, 3), (18, 2, 2), (25, 9, 3), (8, 13, 2), (14, 18, 3), (28, 20, 2),
               (2, 24, 2), (20, 27, 3), (11, 29, 2), (24, 14, 2)]
    for f in range(4):
        g = Grid(32, 32, "5")
        for (x, y, n) in strokes:
            xx = (x + f) % 32
            for i in range(n):
                g.set((xx + i) % 32, y, "6")
            g.set((xx + n) % 32, (y + 1) % 32, "6")
            g.set((xx - 1) % 32, (y + 1) % 32, "4")
        # a glint on two strokes, alternating frames
        sx, sy, _ = strokes[(f * 3) % len(strokes)]
        g.set((sx + f) % 32, sy, "7")
        frames.append(g)
    return frames


def wake_top():
    """The bow wave and wake from above, 150 by 84, trailing left from the stem: two
    arms of foam that open past the hull's beam, broken into dashes that move back
    a pixel a frame, three frames."""
    frames = []
    W, H = 150, 84
    for f in range(3):
        g = Grid(W, H)
        cy = H / 2.0 - 0.5
        for x in range(W):
            t = (W - 1 - x) / (W - 1.0)  # 0 at the stem, 1 at the far end
            spread = 3 + 38 * t ** 0.8
            for side in (-1, 1):
                y = cy + side * spread
                if (x + f) % 5 != 0 and (t < 0.75 or (x + f) % 3 == 0):
                    g.set(x, y, "w" if t < 0.45 else "7")
                    if t < 0.3:
                        g.set(x, y + side, "7")
                # a second, fainter line inside the first
                if 0.2 < t < 0.9 and (x + 2 * f) % 4 == 0:
                    g.set(x, cy + side * spread * 0.7, "6")
        frames.append(g)
    return frames


def swell(size):
    """Gun view water: a strip that tiles across, the crests of a swell. near is
    under the gun port, far is the band at the horizon. Four frames that roll."""
    W, H = (64, 16) if size == "near" else (64, 5)
    frames = []
    for f in range(4):
        g = Grid(W, H, "3" if size == "near" else "4")
        for x in range(W):
            ph = (x + f * (4 if size == "near" else 2)) / W * 2 * math.pi
            crest = (H * 0.45) + math.sin(ph * 2) * H * 0.22 + math.sin(ph * 3 + 1) * H * 0.08
            for y in range(H):
                if y < crest - (H * 0.12):
                    g.set(x, y, "4" if size == "near" else "5")
                elif y < crest:
                    g.set(x, y, "5" if size == "near" else "6")
            cy = round(crest)
            if 0 <= cy < H and math.sin(ph * 2) > 0.55:
                g.set(x, cy - 1, "7" if size == "near" else "6")
            if size == "near" and math.sin(ph * 2) > 0.85:
                g.set(x, cy - 2, "w")
            if size == "near":
                for y in range(H - 4, H):
                    if (x * 3 + y + f) % 7 == 0:
                        g.set(x, y, "2")
        frames.append(g)
    return frames


def lantern():
    """A ship's lantern, 5 by 8, two frames of flicker. Pair it with a light."""
    return [parse("""
..a..
.aaa.
arqra
aqwqa
arqra
.aaa.
..a..
.....
"""), parse("""
..a..
.aaa.
arpra
aqqqa
arpra
.aaa.
..a..
.....
""")]


def flag(livery, size):
    """An ensign in two frames of waving."""
    lv = LIVERY[livery]
    F, M = lv["flag"], lv["flag_mark"]
    if size == "near":
        fr = ["""
eFFFFFFFFFF..
eFFFFMFFFFFF.
eFFFFMFFFFFF.
eMMMMMMMMMMMM
eFFFFMFFFFFF.
eFFFFMFFFFF..
eFFFFFFFFF...
e............
e............
""", """
eFFFFFFFF....
eFFFFMFFFFF..
eFFFFMFFFFFFF
eMMMMMMMMMMMM
eFFFFMFFFFFFF
eFFFFMFFFFFF.
eFFFFFFFFFF..
e............
e............
"""]
    else:
        fr = ["""
eFFF.
eFMFF
eFFF.
e....
""", """
eFFFF
eFMF.
eFFFF
e....
"""]
    out = []
    for r in fr:
        g = parse(r)
        for y in range(g.h):
            for x in range(g.w):
                g.px[y][x] = {"F": F, "M": M}.get(g.px[y][x], g.px[y][x])
        out.append(g)
    return out


# --------------------------------------------------------------------------- main

def main(out_dir):
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)

    # ---- ships.sprites: side views and the range ladder
    sh = Sheet("""# Ships seen broadside, for the gun view: bow to the right, the origin on the
# waterline under the mainmast, so a ship sits on the horizon line it is drawn at.
# Flip with flip_x for a ship heading left.
#
# The range ladder: enemy_r00 is point blank, enemy_r12 hull-down on the horizon.
# Each step is its own drawing. Detail drops out by size rather than shrinking:
# planking and royals go first, then port lids, seams and rigging, then the ports
# themselves; the last four are drawn by hand, and the farthest shows only its
# topsails over the horizon. Draw the step for a ship's range rather than scaling.
# Painted by hand: no engine shade or outline, which would thicken the rigging.
#
# Each step of the ladder is four sprites drawn at one origin: enemy_rNN, her
# hull with the bowsprit and ensign, and enemy_rNN_fore, _mizzen and _main, each
# mast with its sails and the rigging that holds it, drawn over the hull in that
# order (the main's stays cross the other two), so the game leaves out a mast
# she has lost.
# Written by tools/make_assets.py.""")
    sizes_note = []
    for i, L in enumerate(LADDER):
        for part in PARTS:
            if L in FAR_SHIPS:
                g, o = far_ship(L, "enemy", part)
            else:
                g, o = side_ship(L, "enemy", part)
                if any(c != "." for row in g.px for c in row):
                    o = g.trim(o)
            name = f"enemy_r{i:02d}" + ("" if part == "hull" else f"_{part}")
            if part == "hull":
                sizes_note.append((i, L, g.w, g.h))
                comment = f"Range step {i}: a hull {L} px long, {g.w}x{g.h}."
            else:
                comment = None
            sh.sprite(name, [g], origin=o, comment=comment)
    g, o = side_ship(180, "player")
    o = g.trim(o)
    sh.sprite("player_side", [g], origin=o,
              comment="The player's ship broadside, in black and ochre, at range step 2's size.")
    for L, step in ((60, 6), (22, 9)):
        if L in FAR_SHIPS:
            g, o = far_ship(L, "player")
        else:
            g, o = side_ship(L, "player")
            o = g.trim(o)
        sh.sprite(f"player_r{step:02d}", [g], origin=o,
                  comment=f"A friendly ship at range step {step}.")
    sh.write(out / "ships.sprites")

    # ---- decks.sprites: the player's ship from above
    dk = Sheet("""# The player's ship from above, for the deck view: bow to the right, the origin at
# its middle. Three layers drawn at one position: the gun deck below, the weather
# deck the crew walk, and the sails over both, which the game can thin or hide
# when the camera goes below. The guns are drawn apart, as `cannon_top`, so they
# recoil and turn. Written by tools/make_assets.py.""")
    for layer in ("gundeck", "deck", "sails"):
        g, o = ship_top(layer)
        dk.sprite(f"ship_top_{layer}", [g], origin=o)
    dk.write(out / "decks.sprites")

    # ---- kit.sprites: guns, shot, crew, effects, water
    kt = Sheet("""# Guns, shot, crew, effects and water. Effects come at near, mid and far sizes, so
# a splash or a flash by a distant ship is a smaller drawing, as the ships are.
# Written by tools/make_assets.py.""")
    kt.sprite("cannon_top", cannon_top(), origin=(9, 6), shade=True, outline=True,
              comment="A gun on its carriage from above: run out, recoiling, run in.")
    carriage, barrel = gun_side()
    kt.sprite("gun_carriage", [carriage], origin=(56, 14), shade=True, outline=True,
              comment="The gun view's own gun: the carriage. The barrel's trunnion sits on its origin.")
    kt.sprite("gun_barrel", [barrel], origin=(40, 11), rotsprite=64, shade=True, outline=True,
              comment="The barrel, origin on the trunnion, turned for elevation.")
    kt.sprite("shot_round", [parse(SHOT_ROUND[0])], origin=(2, 2),
              comment="Round shot, near.")
    kt.sprite("shot_round_far", [parse(SHOT_ROUND[1])], origin=(1, 1))
    kt.sprite("shot_chain", [parse(s) for s in SHOT_CHAIN], origin=(5, 5),
              comment="Chain shot, tumbling in four frames.")
    kt.sprite("shot_grape", [parse(s) for s in SHOT_GRAPE], origin=(4, 4),
              comment="Grape: the bag as it leaves the gun, then the balls spread.")
    kt.sprite("scar_top", [parse(s) for s in SCAR_TOP], origin=(3, 3),
              comment="A shot hole from above, where a ball went into her side: two shapes.")
    for size in ("near", "mid", "far"):
        fr = splash(size)
        kt.sprite(f"splash_{size}", fr, origin=(fr[0].w // 2, fr[0].h - 1),
                  comment=f"A splash, {size}: six frames, origin on the water." if size == "near" else None)
    for size in ("near", "mid", "far"):
        fr = muzzle_flash(size)
        kt.sprite(f"flash_{size}", fr, origin=(0, fr[0].h // 2) if size != "far" else (1, 1),
                  comment="A muzzle flash, pointing right from its origin at the muzzle, three frames."
                  if size == "near" else None)
    for size in ("near", "mid"):
        fr = burst(size)
        kt.sprite(f"burst_{size}", fr, origin=(fr[0].w // 2, fr[0].h // 2),
                  comment="A flash seen end on, from a gun pointed at us." if size == "near" else None)
    for size in ("near", "mid", "far"):
        fr = smoke_puff(size)
        kt.sprite(f"smoke_{size}", fr, origin=(fr[0].w // 2, fr[0].h // 2),
                  comment="Gunsmoke, five frames from the puff to nothing." if size == "near" else None)
    kt.sprite("crew_top", crew_top("player"), origin=(5, 6), shade=True, outline=True,
              comment="A sailor of the player's crew from above, walking right.")
    kt.sprite("crew_top_enemy", crew_top("enemy"), origin=(5, 6), shade=True, outline=True)
    for size in ("near", "mid", "far"):
        fr = crew_side(size, "enemy")
        kt.sprite(f"crew_side_{size}", fr, origin=(fr[0].w // 2, fr[0].h),
                  outline=(size == "near"),
                  comment="Enemy crew on deck in the gun view, origin at their feet." if size == "near" else None)
    kt.sprite("sea_top", sea_top(), comment="The chart sea, a 32 px tile in four frames.")
    kt.sprite("wake_top", wake_top(), origin=(149, 42),
              comment="Bow wave and wake, origin at the stem.")
    for size in ("near", "far"):
        kt.sprite(f"swell_{size}", swell(size),
                  comment="Gun view water, a strip that tiles across, four frames." if size == "near" else None)
    kt.sprite("lantern", lantern(), origin=(2, 4))
    kt.sprite("flag_player", flag("player", "near"), origin=(0, 8))
    kt.sprite("flag_enemy", flag("enemy", "near"), origin=(0, 8))
    kt.sprite("flag_enemy_far", flag("enemy", "far"), origin=(0, 3))
    kt.write(out / "kit.sprites")

    for i, L, w, h in sizes_note:
        print(f"enemy_r{i:02d}  hull {L:3d}  {w}x{h}")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "assets")
