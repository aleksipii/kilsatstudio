#!/usr/bin/env python3
"""Concept art generator: writes the three background SVGs and their framings.

Only shapes that motion-art can hold are used: rect, ellipse, polyline (stroke)
and polygon (a rectangle with a polygon clip). No curves, gradients or text.
Run: python3 draw.py   (writes next to this file)
"""
import math, os

HERE = os.path.dirname(os.path.abspath(__file__))
INK = "#4a4552"
BANDS = [("sky", 0.0), ("far", 0.3), ("mid", 0.6), ("ground", 1.0), ("item", 1.0), ("front", 1.25)]


class Set:
    def __init__(self):
        self.bands = {name: [] for name, _ in BANDS}
        self.cur = None

    def group(self, band, name):
        self.cur = []
        self.bands[band].append((name, self.cur))

    @staticmethod
    def paint(fill, line):
        s = f' fill="{fill}"'
        if line:
            s += f' stroke="{INK}" stroke-width="4" stroke-linejoin="round"'
        return s

    def rect(self, x, y, w, h, fill, line=False):
        self.cur.append(f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}"{self.paint(fill, line)}/>')

    def oval(self, cx, cy, rx, ry, fill, line=False):
        self.cur.append(f'<ellipse cx="{cx:g}" cy="{cy:g}" rx="{rx:g}" ry="{ry:g}"{self.paint(fill, line)}/>')

    def poly(self, pts, fill, line=False):
        p = " ".join(f"{x:.1f},{y:.1f}" for x, y in pts)
        self.cur.append(f'<polygon points="{p}"{self.paint(fill, line)}/>')

    def stroke(self, pts, color=INK, width=4):
        p = " ".join(f"{x:.1f},{y:.1f}" for x, y in pts)
        self.cur.append(f'<polyline points="{p}" fill="none" stroke="{color}" stroke-width="{width:g}" stroke-linecap="round" stroke-linejoin="round"/>')

    def svg(self, x=0, y=0, zoom=1.0):
        out = ['<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080" viewBox="0 0 1920 1080">']
        for band, p in BANDS:
            z = 1 + (zoom - 1) * p
            t = ""
            if zoom != 1 or x or y:
                t = f' transform="translate(960 540) scale({z:.4f}) translate({-960 - x * p:g} {-540 - y * p:g})"'
            out.append(f'<g id="{band}"{t}>')
            for name, items in self.bands[band]:
                out.append(f'  <g id="{band}.{name}">')
                out += ["    " + i for i in items]
                out.append("  </g>")
            out.append("</g>")
        out.append("</svg>\n")
        return "\n".join(out)


def ring(cx, cy, rx, ry, a0=0, a1=360, n=24):
    return [(cx + rx * math.cos(math.radians(a0 + (a1 - a0) * i / n)),
             cy + ry * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]


# ---------------------------------------------------------------- living room
def living_room():
    s = Set()
    WALL, WALL_SH, FLOOR = "#8fb5a6", "#7ca294", "#c79a6b"
    s.group("sky", "taivas")
    s.rect(-200, -100, 2320, 1280, "#bfe0ea")
    s.group("far", "kerrostalot")
    for x, y, w, c in [(60, 330, 210, "#d9c3a5"), (300, 270, 190, "#c9d0d6"), (520, 360, 230, "#d8ad98")]:
        s.rect(x, y, w, 600, c)
        for r in range(6):
            for k in range(3):
                s.rect(x + 22 + k * (w - 44) / 3, y + 26 + r * 62, 34, 34, "#8ea2b0")
    s.group("mid", "koivut")
    for x, top in [(150, 420), (470, 470), (600, 440)]:
        for dx, dy, r in [(-34, 40, 52), (30, 20, 58), (0, -30, 50)]:
            s.oval(x + dx, top + dy, r, r * 0.9, "#8aa85c")
        s.rect(x - 8, top + 40, 16, 420, "#ece7dc")
        for k in range(4):
            s.rect(x - 8, top + 110 + k * 62, 10, 6, "#6b6670")
    s.rect(-100, 740, 1100, 260, "#a9bd78")

    s.group("ground", "seina")
    # wall built around the window opening so the view can move behind it
    s.rect(-60, -40, 200, 850, WALL)
    s.rect(140, -40, 500, 210, WALL)
    s.rect(140, 660, 500, 150, WALL)
    s.rect(640, -40, 1340, 850, WALL)
    s.rect(-60, -40, 2040, 100, "#e8ddc7")
    s.stroke([(-60, 60), (1980, 60)])
    s.group("ground", "lattia")
    s.rect(-60, 800, 2040, 320, FLOOR)
    for y in (850, 915, 1000):
        s.stroke([(-60, y), (1980, y)], "#b3855a", 4)
    s.rect(-60, 782, 2040, 24, "#e8ddc7", True)

    s.group("ground", "ikkuna")
    s.rect(120, 150, 540, 22, "#f2ead8", True)
    s.rect(120, 660, 540, 28, "#f2ead8", True)
    for x in (130, 382, 630):
        s.rect(x, 170, 20, 492, "#f2ead8", True)
    s.rect(150, 330, 480, 12, "#f2ead8", True)
    s.group("ground", "verhot")
    s.stroke([(80, 128), (700, 128)], "#6e4f3a", 12)
    for x0, sign in [(92, 1), (688, -1)]:
        s.poly([(x0, 134), (x0 + sign * 92, 134), (x0 + sign * 58, 470), (x0 + sign * 84, 730), (x0, 730)], "#d96f4e", True)
        s.stroke([(x0 + sign * 34, 150), (x0 + sign * 26, 460), (x0 + sign * 34, 716)], "#b9573b", 8)
        s.rect(min(x0, x0 + sign * 66), 460, 66, 20, "#f0b95a", True)

    s.group("item", "matto")
    s.poly([(470, 872), (1410, 872), (1530, 1035), (350, 1035)], "#e6d6b4", True)
    for a, b, c in [(0.08, 0.2, "#c4563f"), (0.34, 0.4, "#47728a"), (0.55, 0.67, "#c4563f"), (0.8, 0.9, "#47728a")]:
        y0, y1 = 872 + 163 * a, 872 + 163 * b
        l = lambda y: 470 - 120 * (y - 872) / 163
        r = lambda y: 1410 + 120 * (y - 872) / 163
        s.poly([(l(y0), y0), (r(y0), y0), (r(y1), y1), (l(y1), y1)], c)

    s.group("item", "hylly")
    s.rect(740, 250, 290, 590, "#8a5a3c", True)
    s.rect(760, 270, 250, 530, "#5f3d2b")
    for i, y in enumerate((370, 480, 590, 700)):
        x = 768
        cols = ["#d9a441", "#47728a", "#c4563f", "#6f8f5a", "#e6d6b4", "#8b5a86"]
        for k in range([9, 5, 7, 4][i]):
            w = 16 + (k * 7 + i * 5) % 12
            h = 66 + (k * 13 + i * 3) % 24
            s.rect(x, y - h, w, h, cols[(k + i * 2) % 6], True)
            x += w + 3
        s.rect(752, y, 266, 14, "#a06b47", True)
    s.oval(955, 452, 26, 28, "#e9e2d0", True)
    s.poly([(925, 590), (940, 535), (975, 535), (990, 590)], "#47728a", True)
    s.rect(760, 714, 122, 86, "#a06b47", True)
    s.rect(888, 714, 122, 86, "#a06b47", True)
    s.oval(864, 757, 7, 7, "#f0d58a", True)
    s.oval(906, 757, 7, 7, "#f0d58a", True)

    s.group("item", "kello")
    s.oval(1180, 230, 62, 62, "#f0b95a", True)
    s.oval(1180, 230, 46, 46, "#f7f1e1", True)
    s.stroke([(1180, 230), (1180, 196)], width=6)
    s.stroke([(1180, 230), (1204, 242)], width=6)

    s.group("item", "taulu")
    s.rect(1088, 340, 190, 150, "#6e4f3a", True)
    s.rect(1104, 356, 158, 118, "#f2ead8")
    s.rect(1104, 432, 158, 42, "#47728a")
    s.poly([(1130, 432), (1175, 380), (1220, 432)], "#6f8f5a")
    s.oval(1232, 388, 16, 16, "#d9a441")

    s.group("item", "levylipasto")
    for x in (1080, 1292):
        s.poly([(x, 790), (x + 24, 790), (x + 14, 846), (x + 4, 846)], "#5f3d2b", True)
    s.rect(1060, 660, 280, 134, "#a06b47", True)
    s.rect(1076, 678, 120, 98, "#8a5a3c", True)
    for x in range(1214, 1326, 18):
        s.stroke([(x, 680), (x, 774)], "#5f3d2b", 6)
    s.rect(1084, 632, 150, 28, "#d9d2c2", True)
    s.oval(1146, 636, 54, 12, "#2f2b36", True)
    s.oval(1146, 636, 16, 4, "#d96f4e")
    s.stroke([(1218, 626), (1186, 640)], width=5)

    s.group("item", "kaakeliuuni")
    s.rect(1690, 170, 200, 660, "#f1ede2", True)
    s.rect(1830, 172, 58, 656, "#d8d3c6")
    s.rect(1672, 140, 236, 40, "#f1ede2", True)
    s.rect(1672, 810, 236, 40, "#d8d3c6", True)
    for y in range(250, 800, 80):
        s.stroke([(1692, y), (1888, y)], "#b9b4a8", 3)
    for x in (1756, 1822):
        s.stroke([(x, 182), (x, 808)], "#b9b4a8", 3)
    s.rect(1730, 620, 90, 100, "#8f7b55", True)
    s.oval(1800, 670, 8, 8, "#e8cf8a", True)

    s.group("item", "nojatuoli")
    s.poly([(1452, 620), (1478, 560), (1600, 560), (1632, 625), (1628, 800), (1462, 800)], "#d9a441", True)
    s.rect(1430, 700, 56, 130, "#d9a441", True)
    s.rect(1600, 700, 56, 130, "#b98730", True)
    s.rect(1486, 738, 114, 50, "#e8b850", True)
    s.rect(1486, 786, 114, 44, "#b98730", True)
    for x in (1442, 1630):
        s.rect(x, 830, 14, 28, "#5f3d2b", True)

    s.group("item", "lattiavalaisin")
    s.oval(1388, 846, 40, 10, "#3f3a46", True)
    s.stroke([(1388, 846), (1388, 468)], "#3f3a46", 9)
    s.poly([(1348, 400), (1428, 400), (1456, 478), (1320, 478)], "#f4dfa8", True)

    s.group("front", "viherkasvi")
    for ang, ln, c in [(-150, 250, "#3f6b4f"), (-118, 320, "#4f8060"), (-80, 270, "#3f6b4f"), (-45, 230, "#4f8060"), (-12, 170, "#3f6b4f"), (-172, 190, "#4f8060")]:
        a = math.radians(ang)
        bx, by = 80, 960
        tx, ty = bx + ln * math.cos(a), by + ln * math.sin(a)
        nx, ny = -math.sin(a) * 46, math.cos(a) * 46
        mx, my = bx + (tx - bx) * 0.66, by + (ty - by) * 0.66
        s.stroke([(bx, by), (mx, my)], "#2f5540", 9)
        s.poly([(bx + (tx - bx) * .35, by + (ty - by) * .35), (mx + nx, my + ny), (tx, ty), (mx - nx, my - ny)], c, True)
    s.poly([(-10, 950), (180, 950), (150, 1100), (20, 1100)], "#b9573b", True)
    s.group("front", "sohvapoyta")
    s.oval(1850, 1010, 190, 40, "#8a5a3c", True)
    s.rect(1780, 1030, 24, 80, "#5f3d2b", True)
    s.rect(1800, 946, 50, 62, "#47728a", True)
    s.stroke(ring(1852, 976, 20, 18, -90, 90, 8), "#47728a", 10)
    return s


# ---------------------------------------------------------------- bar
def bar():
    s = Set()
    WALL, FLOOR = "#2f5661", "#8c5a50"
    s.group("sky", "yotaivas")
    s.rect(-200, -100, 2320, 1280, "#232a4d")
    for i in range(34):
        s.oval(40 + (i * 263) % 900, 150 + (i * 97) % 260, 3, 3, "#e9e4c8")
    s.oval(616, 262, 30, 30, "#f3e7b0")
    s.group("far", "kaupunki")
    x = 40
    for i, (w, h) in enumerate([(120, 250), (90, 330), (150, 210), (100, 380), (130, 270), (110, 320), (160, 230), (100, 290)]):
        s.rect(x, 760 - h, w, h + 200, "#3b4470" if i % 2 else "#343c66")
        for r in range(int(h / 60)):
            for k in range(int(w / 40)):
                if (i + r * 2 + k) % 3 == 0:
                    s.rect(x + 14 + k * 40, 780 - h + r * 50, 14, 20, "#e8c66a")
        x += w + 12
    s.group("mid", "raitiovaunu")
    s.rect(280, 540, 420, 130, "#c8d0c4")
    s.rect(280, 632, 420, 38, "#c4563f")
    for k in range(6):
        s.rect(298 + k * 66, 558, 48, 56, "#f3d98a")
    s.stroke([(440, 540), (490, 480), (440, 430)], "#1d2140", 6)
    s.stroke([(40, 428), (900, 428)], "#1d2140", 4)
    s.rect(-60, 670, 1100, 200, "#2b3057")

    s.group("ground", "seina")
    # two arched windows: wall pieces around the openings
    s.rect(-60, -40, 240, 860, WALL)
    s.rect(440, -40, 90, 860, WALL)
    s.rect(790, -40, 1190, 860, WALL)
    for x0, x1 in [(180, 440), (530, 790)]:
        cx, r = (x0 + x1) / 2, (x1 - x0) / 2
        s.rect(x0, 660, x1 - x0, 160, WALL)
        arc = ring(cx, 330, r, r, 180, 360, 24)
        s.poly([(x0, -40), (x1, -40)] + arc[::-1], WALL)
    s.group("ground", "ikkunakehykset")
    for x0, x1 in [(180, 440), (530, 790)]:
        cx, r = (x0 + x1) / 2, (x1 - x0) / 2
        s.stroke([(x0, 660)] + ring(cx, 330, r, r, 180, 360, 24) + [(x1, 660)], "#d98b5f", 20)
        s.stroke([(cx, 200), (cx, 660)], "#d98b5f", 8)
        s.stroke([(x0, 330), (x1, 330)], "#d98b5f", 8)
        for a in (225, 315):
            s.stroke([(cx, 330), ring(cx, 330, r, r, a, a, 1)[0]], "#d98b5f", 6)
        s.rect(x0 - 24, 660, x1 - x0 + 48, 26, "#d98b5f", True)
    s.group("ground", "palkki")
    s.rect(-60, -40, 2040, 110, "#33303c")
    for x in range(20, 1980, 120):
        s.oval(x, 44, 7, 7, "#6b6675")
    s.group("ground", "lattia")
    s.rect(-60, 800, 2040, 320, FLOOR)
    for row, y in enumerate((800, 845, 905, 990)):
        h = (45, 60, 85, 110)[row]
        w = (110, 140, 190, 250)[row]
        for k in range(-1, 1980 // w + 1):
            if (k + row) % 2 == 0:
                s.rect(k * w, y, w, h, "#9a675a")
    s.stroke([(-60, 800), (1980, 800)])

    s.group("item", "linjakyltti")
    s.rect(850, 180, 190, 250, "#efe6d0", True)
    for i, c in enumerate(["#c4563f", "#47728a", "#6f8f5a", "#d9a441"]):
        y = 222 + i * 54
        s.oval(886, y, 18, 18, c, True)
        s.stroke([(920, y - 7), (1012, y - 7)], "#8b8494", 7)
        s.stroke([(920, y + 9), (980, y + 9)], "#8b8494", 5)

    s.group("item", "pullohylly")
    s.rect(1120, 180, 700, 480, "#5a3540", True)
    for i, y in enumerate((300, 430, 560)):
        cols = ["#6f8f5a", "#d9a441", "#8fb0c0", "#c4563f", "#efe6d0"]
        x = 1140
        for k in range(13):
            if i == 2 and 3 <= k <= 5:
                x += 51  # leave the gap behind the tap
                continue
            c = cols[(k * 2 + i) % 5]
            h = 62 + (k * 11 + i * 7) % 30
            w = 28 + (k + i) % 3 * 5
            s.rect(x, y - h, w, h, c, True)
            s.rect(x + w / 2 - 5, y - h - 20, 10, 22, c, True)
            x += 51
        s.rect(1120, y, 700, 16, "#d98b5f", True)

    s.group("item", "tiski")
    s.rect(1060, 650, 900, 200, "#5f8a6c", True)
    for x in range(1090, 1950, 46):
        s.stroke([(x, 660), (x, 846)], "#4c7459", 12)
    s.rect(1030, 618, 950, 40, "#e2b07a", True)
    s.rect(1060, 658, 900, 16, "#3f6049")
    s.stroke([(1060, 812), (1980, 812)], "#c9a14e", 12)
    s.group("item", "hana")
    s.rect(1304, 604, 88, 16, "#c9a14e", True)
    s.rect(1336, 540, 24, 66, "#c9a14e", True)
    s.rect(1296, 526, 104, 24, "#e6c878", True)
    for x, c in [(1302, "#c4563f"), (1340, "#efe6d0"), (1378, "#47728a")]:
        s.rect(x, 488, 16, 40, c, True)
    s.group("item", "lasit")
    for x in (1140, 1530, 1575):
        s.poly([(x, 570), (x + 34, 570), (x + 29, 618), (x + 5, 618)], "#bcd8dc", True)

    s.group("item", "jakkarat")
    for x in (1160, 1420, 1690):
        s.oval(x, 868, 48, 11, "#33303c", True)
        s.stroke([(x, 868), (x, 734)], "#6b6675", 12)
        s.stroke([(x - 30, 820), (x + 30, 820)], "#c9a14e", 7)
        s.oval(x, 728, 58, 20, "#c4563f", True)

    s.group("item", "poytaryhma")
    s.oval(650, 848, 62, 12, "#33303c", True)
    s.stroke([(650, 848), (650, 736)], "#33303c", 14)
    s.oval(650, 732, 130, 22, "#e2b07a", True)
    s.rect(612, 678, 30, 52, "#d9a441", True)
    s.rect(612, 678, 30, 14, "#f6efe0", True)
    s.poly([(678, 730), (686, 692), (708, 692), (716, 730)], "#47728a", True)

    s.group("item", "lamput")
    for x in (335, 660, 1250, 1630):
        s.stroke([(x, 70), (x, 96)], "#1f1d26", 5)
        s.poly([(x - 20, 92), (x + 20, 92), (x + 48, 132), (x - 48, 132)], "#d9a441", True)
        s.oval(x, 135, 22, 9, "#fbeeb4", True)

    s.group("front", "tynnyri")
    s.poly([(-30, 860), (150, 860), (180, 960), (150, 1100), (-30, 1100)], "#7a4d3a", True)
    s.stroke([(-30, 905), (162, 905)], "#33303c", 14)
    s.stroke([(-30, 1030), (165, 1030)], "#33303c", 14)
    s.oval(60, 860, 92, 20, "#9a675a", True)
    return s


# ---------------------------------------------------------------- street
def street():
    s = Set()
    s.group("sky", "taivas")
    s.rect(-200, -100, 2320, 1280, "#f3d9b8")
    s.rect(-200, -100, 2320, 420, "#a9cfdc")
    s.rect(-200, 320, 2320, 80, "#cbdcd6")
    for x, y in [(330, 150), (1320, 100)]:
        for dx, dy, rx in [(0, 0, 90), (70, 10, 70), (-70, 14, 60)]:
            s.oval(x + dx, y + dy, rx, 30, "#f7f1e6")
    s.group("far", "kattosiluetti")
    x = -60
    for i, (w, h) in enumerate([(180, 420), (130, 520), (200, 380), (120, 600), (220, 450), (150, 540), (190, 400), (160, 500), (200, 430), (170, 560), (180, 420), (200, 470)]):
        c = "#b7a8b8" if i % 2 else "#a9a3b9"
        s.rect(x, 820 - h, w, h, c)
        if i % 3 == 0:
            s.poly([(x, 820 - h), (x + w / 2, 760 - h), (x + w, 820 - h)], c)
        if i % 3 == 1:
            s.rect(x + 24, 780 - h, 26, 44, c)
        x += w
    s.group("mid", "puisto")
    for x, y, r in [(640, 610, 90), (730, 570, 100), (820, 620, 85), (690, 660, 100), (790, 680, 90)]:
        s.oval(x, y, r, r * 0.85, "#7f9c68")
    s.rect(560, 700, 340, 160, "#93a86f")

    def facade(x0, x1, top, c, sh, cols, rows):
        s.rect(x0, top, x1 - x0, 800 - top, c, True)
        s.rect(x1 - 36, top + 4, 34, 796 - top, sh)
        s.rect(x0 - 14, top - 26, x1 - x0 + 28, 34, sh, True)
        step = (x1 - x0 - 60) / cols
        for r in range(rows):
            for k in range(cols):
                wx, wy = x0 + 30 + k * step + (step - 74) / 2, top + 40 + r * 128
                s.rect(wx, wy, 74, 92, "#f2e9d8", True)
                s.rect(wx + 8, wy + 8, 58, 76, "#6f8a9c")
                s.stroke([(wx + 37, wy + 8), (wx + 37, wy + 84)], "#f2e9d8", 6)
                s.rect(wx - 8, wy + 92, 90, 10, sh, True)

    s.group("ground", "leipomotalo")
    facade(-60, 600, 100, "#dfa95c", "#c48f47", 4, 3)
    s.group("ground", "leipomo")
    s.rect(40, 540, 500, 260, "#5d7f74", True)
    s.rect(70, 590, 280, 170, "#cfe3df", True)
    s.stroke([(210, 590), (210, 760)], "#5d7f74", 8)
    s.rect(390, 590, 120, 210, "#7b4f3d", True)
    s.rect(410, 612, 80, 90, "#cfe3df", True)
    s.oval(486, 724, 8, 8, "#e8cf8a", True)
    for x in (105, 170, 235, 295):
        s.oval(x, 736, 28, 18, "#c9853f", True)
        s.stroke([(x - 10, 730), (x, 742)], "#f0c67d", 5)
    s.stroke([(70, 752), (350, 752)], "#7b4f3d", 8)
    for i in range(10):
        a, b = 20 + i * 54, 74 + i * 54
        c = "#c4563f" if i % 2 == 0 else "#f2e9d8"
        s.oval((a + b) / 2, 572, 27, 18, c, True)
        s.poly([(a + 14, 512), (b + 6, 512), (b, 576), (a, 576)], c, True)
    s.group("ground", "pinkkitalo")
    facade(920, 1500, 190, "#d99186", "#bf786f", 3, 2)
    s.rect(960, 520, 190, 280, "#47617a", True)
    s.rect(982, 545, 146, 255, "#5b7893", True)
    s.stroke([(1055, 545), (1055, 800)], "#47617a", 8)
    s.poly(ring(1055, 522, 95, 62, 180, 360, 16), "#f2e9d8", True)
    s.poly(ring(1055, 514, 74, 44, 180, 360, 16), "#6f8a9c", True)
    s.stroke([(1055, 472), (1055, 512)], "#f2e9d8", 6)
    for x in (1210, 1350):
        s.rect(x, 560, 110, 170, "#f2e9d8", True)
        s.rect(x + 10, 570, 90, 150, "#6f8a9c")
    s.group("ground", "sinitalo")
    facade(1500, 1990, 60, "#8aa9b4", "#74929d", 3, 4)
    s.group("ground", "aita")
    s.rect(600, 776, 320, 12, "#4f5360", True)
    s.rect(600, 716, 320, 10, "#4f5360", True)
    for x in range(618, 920, 36):
        s.stroke([(x, 704), (x, 800)], "#4f5360", 7)
    s.group("ground", "jalkakaytava")
    s.rect(-60, 800, 2040, 180, "#c3bbb2")
    for x in range(-60, 1980, 190):
        s.stroke([(x, 804), (x - (960 - x) * 0.16, 976)], "#aaa198", 4)
    s.stroke([(-60, 872), (1980, 872)], "#aaa198", 4)
    s.stroke([(-60, 800), (1980, 800)])
    s.rect(-60, 976, 2040, 24, "#e1dbd1", True)
    s.rect(-60, 1000, 2040, 120, "#66646e")

    s.group("item", "johdot")
    s.stroke([(-60, 26), (1980, 70)], "#4f5360", 3)
    s.stroke([(-60, 62), (1980, 30)], "#4f5360", 3)
    s.group("item", "pysakki")
    s.stroke([(860, 856), (860, 380)], "#4f5360", 14)
    s.rect(814, 318, 92, 92, "#f0c34e", True)
    s.rect(834, 340, 52, 36, "#4f5360")
    s.rect(840, 346, 40, 14, "#f0c34e")
    s.oval(846, 384, 7, 7, "#4f5360")
    s.oval(874, 384, 7, 7, "#4f5360")
    s.rect(832, 500, 56, 90, "#f2e9d8", True)
    for y in (520, 540, 560):
        s.stroke([(842, y), (878, y)], "#8b8494", 4)
    s.group("item", "kioski")
    s.rect(1610, 560, 250, 290, "#6f8f5a", True)
    s.rect(1800, 562, 58, 286, "#5b7849")
    s.poly([(1580, 562), (1650, 480), (1820, 480), (1890, 562)], "#c4563f", True)
    s.oval(1735, 468, 18, 18, "#f0c34e", True)
    s.rect(1634, 596, 150, 130, "#38414e", True)
    for i, c in enumerate(["#f0c34e", "#8fb0c0", "#d99186"]):
        s.rect(1646 + i * 46, 676, 34, 50, c, True)
    s.rect(1620, 726, 180, 24, "#e2b07a", True)
    s.group("item", "polkupyora")
    for x in (636, 756):
        s.stroke(ring(x, 828, 46, 46), "#35323d", 8)
    s.stroke([(636, 828), (672, 768), (730, 768), (698, 830), (636, 828)], "#c4563f", 9)
    s.stroke([(672, 768), (698, 830), (730, 768), (756, 828)], "#c4563f", 9)
    s.stroke([(672, 768), (666, 746)], "#c4563f", 9)
    s.stroke([(650, 744), (684, 744)], "#35323d", 10)
    s.stroke([(730, 768), (724, 730), (746, 724)], "#35323d", 8)

    s.group("front", "postilaatikko")
    s.rect(60, 940, 26, 160, "#4f5360", True)
    s.rect(-10, 830, 166, 160, "#e8a63c", True)
    s.oval(73, 832, 83, 30, "#e8a63c", True)
    s.rect(20, 872, 106, 14, "#4f5360")
    s.rect(34, 912, 76, 44, "#f2e9d8", True)
    s.group("front", "kukkaruukku")
    for x, y, r in [(1780, 940, 56), (1850, 905, 66), (1915, 950, 60)]:
        s.oval(x, y, r, r, "#4f8060", True)
    for x, y in [(1765, 925), (1840, 880), (1885, 930), (1915, 905)]:
        s.oval(x, y, 14, 14, "#f0c34e", True)
    s.poly([(1720, 970), (1960, 970), (1930, 1100), (1750, 1100)], "#b9573b", True)
    return s


# name: (builder, {framing: (camera x, camera y, zoom)})
SETS = {
    "olohuone": (living_room, {"laaja": (0, 0, 1.0), "kaksikko": (160, 30, 1.45), "lahikuva": (460, 60, 2.1)}),
    "varikkobaari": (bar, {"laaja": (0, 0, 1.0), "kaksikko": (160, 30, 1.45), "lahikuva": (-140, -40, 2.1)}),
    "katu": (street, {"laaja": (0, 0, 1.0), "kaksikko": (160, 30, 1.45), "lahikuva": (460, 60, 2.1)}),
}

if __name__ == "__main__":
    for name, (make, framings) in SETS.items():
        s = make()
        for framing, cam in framings.items():
            with open(os.path.join(HERE, f"{name}-{framing}.svg"), "w") as f:
                f.write(s.svg(*cam))
        # layer budget: a fill and an outline are two motion-art layers
        layers = sum(1 + (' stroke="' in i and 'fill="none"' not in i)
                     for band in s.bands.values() for _, items in band for i in items)
        print(name, "groups", sum(len(b) for b in s.bands.values()), "layers", layers)
    # scale check only (not part of the sets): 480 and 620 px stand-ins on y=940
    os.makedirs(os.path.join(HERE, "png"), exist_ok=True)
    for name, (make, framings) in SETS.items():
        for framing, (cx, cy, z) in framings.items():
            man = lambda x, h: (f'<rect x="{x-70}" y="{940-h+130}" width="140" height="{h-130}" fill="#d0d0d0" stroke="#1c1a22" stroke-width="6"/>'
                                f'<ellipse cx="{x}" cy="{940-h+70}" rx="70" ry="70" fill="#d0d0d0" stroke="#1c1a22" stroke-width="6"/>')
            g = f'<g transform="translate(960 540) scale({z}) translate({-960-cx} {-540-cy})">{man(820, 620)}{man(1420, 480)}</g>'
            svg = make().svg(cx, cy, z).replace('<g id="front"', g + '\n<g id="front"')
            with open(os.path.join(HERE, "png", f"check-{name}-{framing}.svg"), "w") as f:
                f.write(svg)
