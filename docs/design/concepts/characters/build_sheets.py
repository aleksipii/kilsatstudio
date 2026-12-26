#!/usr/bin/env python3
"""Concept model sheets for three original characters (design only, not app code).

Every shape is restricted to what `motion_rig::RigDefinition` can hold: a flat
polygon of 3-64 control points (optionally rounded the way `smooth` rounds it) or
an ellipse, with an optional `over` / `behind` / `silhouette` outline, one drawing
per part per view, and variants for visemes, emotions and blink. Coordinates are
canvas pixels with the origin between the feet, y downwards.

Run: python3 build_sheets.py   (writes margo.svg, otto.svg, juno.svg)
PNG: qlmanage -t -s 2400 -o . margo.svg otto.svg juno.svg   (then drop the .svg
from each .svg.png name)
"""
import math
import os

INK = "#1c1a22"
WHITE = "#fbf8f0"
VIEWS = ["front", "three_quarter", "side", "back"]
VIEW_FI = ["edestä", "kolme neljäsosaa", "sivulta", "takaa"]
EMOTIONS = ["neutral", "happy", "sad", "surprised", "angry"]
EMOTION_FI = ["neutraali", "iloinen", "surullinen", "yllättynyt", "vihainen"]
VISEMES = ["rest", "closed", "teeth_lip", "tongue_teeth", "tongue_up", "sibilant",
           "sh", "r", "a", "e", "i", "o", "u"]


# ---------------------------------------------------------------- shapes
def poly(pts, smooth=0):
    return {"pts": [(float(x), float(y)) for x, y in pts], "smooth": smooth}


def ell(cx, cy, rx, ry):
    return {"ell": (cx, cy, rx, ry)}


def rect(x0, y0, x1, y1, smooth=0):
    return poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], smooth)


def mirror(pts):
    return [(-x, y) for x, y in reversed(pts)]


def tf(shape, dx=0.0, sx=1.0, cx=0.0, dy=0.0):
    """x -> cx + (x - cx) * sx + dx."""
    if shape is None:
        return None
    out = dict(shape)
    if "ell" in shape:
        x, y, rx, ry = shape["ell"]
        out["ell"] = (cx + (x - cx) * sx + dx, y + dy, rx * sx, ry)
    else:
        out["pts"] = [(cx + (x - cx) * sx + dx, y + dy) for x, y in shape["pts"]]
    return out


def capsule(x0, y0, x1, y1, r0, r1=None, k=5):
    """Limb segment with round caps (at most 2k+2 points)."""
    r1 = r0 if r1 is None else r1
    a = math.atan2(y1 - y0, x1 - x0)
    pts = []
    for cx, cy, r, start in ((x0, y0, r0, a + math.pi / 2), (x1, y1, r1, a - math.pi / 2)):
        for i in range(k + 1):
            t = start + math.pi * i / k
            pts.append((cx + r * math.cos(t), cy + r * math.sin(t)))
    return poly(pts)


class Part:
    def __init__(self, pid, joint, shape, fill, line=6, mode="over", views=None, variants=None):
        self.id, self.joint, self.shape, self.fill = pid, joint, shape, fill
        self.line, self.mode = line, mode
        self.views = views or {}       # view -> None (hidden) | shape | (shape, fill)
        self.variants = variants or {}  # name -> None (hidden) | (shape, fill, line)

    def resolve(self, view, state):
        """Variant beats view drawing beats base, like the rig evaluator."""
        shape, fill, line = self.shape, self.fill, self.line
        if view in self.views:
            v = self.views[view]
            if v is None:
                return None
            if isinstance(v, tuple):
                shape, fill = v
            else:
                shape = v
        for name in state:
            if name in self.variants:
                v = self.variants[name]
                if v is None:
                    return None
                vshape, vfill, vline = v
                # A variant is authored for the front view; move it with the part.
                if view in self.views and self.views[view] is not None:
                    vshape = follow(vshape, self.shape, shape)
                shape, fill, line = vshape, vfill or fill, line if vline is None else vline
                break
        return shape, fill, line


def bounds(shape):
    if "ell" in shape:
        x, y, rx, ry = shape["ell"]
        return x - rx, y - ry, x + rx, y + ry
    xs, ys = zip(*shape["pts"])
    return min(xs), min(ys), max(xs), max(ys)


def follow(variant, base, viewed):
    """Stand-in for the per-view variant drawings: squash and shift with the part."""
    b, v = bounds(base), bounds(viewed)
    sx = (v[2] - v[0]) / max(b[2] - b[0], 1e-6)
    bcx, vcx = (b[0] + b[2]) / 2, (v[0] + v[2]) / 2
    return tf(variant, dx=vcx - bcx, sx=sx, cx=bcx)


def turn_face(parts):
    """The rig's automatic face turn (definition.rs `evaluate_part`).

    A variant overrides a per-view drawing, so parts that have variants must not
    have one, or a talking mouth would jump back to its front position. The
    engine instead squashes them toward +x around the features' shared centre.
    Lenses and freckles get drawings made with the same numbers to stay aligned.
    """
    features = [p for p in parts if p.variants]
    lo = min(bounds(p.shape)[0] for p in features)
    hi = max(bounds(p.shape)[2] for p in features)
    center, half = (lo + hi) / 2, (hi - lo) / 2
    for p in parts:
        if p.variants or p.id.startswith(("lens_", "bridge", "freckle_")):
            p.views = {view: tf(p.shape, dx=(1 - k) * half, sx=k, cx=center)
                       for view, k in (("three_quarter", .8), ("side", .55))}
            p.views["back"] = None


# ---------------------------------------------------------------- mouths
def mouth_shapes(cx, cy, w, h=1.0, skew=0.0, tongue="#d9606e", dark="#5a1c2a"):
    """13 visemes + happy/sad/angry: one polygon each (the rig swaps one part)."""
    def p(pts, smooth=2):
        return poly([(cx + x * w, cy + y * h + skew * x * w * 0.12) for x, y in pts], smooth)

    def oval(rw, rh, dy=0.0, n=10):
        return poly([(cx + rw * w * math.cos(2 * math.pi * i / n),
                      cy + dy * h + rh * h * math.sin(2 * math.pi * i / n)) for i in range(n)], 4)

    out = {
        "rest": (p([(-.5, -3), (0, -1), (.5, -4), (.5, 1), (0, 4), (-.5, 2)]), INK, 0),
        "closed": (p([(-.4, -4), (.4, -4), (.46, 0), (.4, 4), (-.4, 4), (-.46, 0)]), INK, 0),
        "teeth_lip": (p([(-.45, -7), (.45, -7), (.45, -1), (.28, 8), (-.28, 8), (-.45, -1)], 0), WHITE, 4),
        "tongue_teeth": (p([(-.42, -8), (.42, -8), (.34, 6), (.2, 6), (.16, 18), (-.16, 18), (-.2, 6), (-.34, 6)]), tongue, 4),
        "tongue_up": (p([(-.44, -2), (-.3, -14), (0, -17), (.3, -14), (.44, -2), (.26, 12), (-.26, 12)]), tongue, 4),
        "sibilant": (p([(-.6, -10), (.6, -10), (.6, 9), (-.6, 9)], 0), WHITE, 4),
        "sh": (p([(-.24, -15), (.24, -15), (.34, 0), (.26, 15), (-.26, 15), (-.34, 0)]), dark, 6),
        "r": (p([(-.3, -5), (-.14, -11), (.14, -11), (.3, -5), (.2, 10), (-.2, 10)]), dark, 4),
        "a": (p([(-.5, -15), (.5, -15), (.52, 4), (.3, 30), (0, 36), (-.3, 30), (-.52, 4)]), dark, 4),
        "e": (p([(-.62, -11), (.62, -11), (.44, 9), (.18, 17), (-.18, 17), (-.44, 9)]), dark, 4),
        "i": (p([(-.72, -11), (-.3, -7), (.3, -7), (.72, -11), (.46, 7), (0, 11), (-.46, 7)]), WHITE, 4),
        "o": (oval(.31, 22, 4), dark, 4),
        "u": (oval(.17, 11), dark, 7),
        "happy": (p([(-.75, -12), (-.3, -4), (.3, -4), (.75, -12), (.55, 10), (.2, 20), (-.2, 20), (-.55, 10)]), dark, 4),
        "sad": (p([(-.55, 9), (-.28, -5), (0, -9), (.28, -5), (.55, 9), (.28, 2), (0, 0), (-.28, 2)]), INK, 0),
        "angry": (p([(-.4, -10), (.4, -10), (.62, 11), (-.62, 11)], 0), WHITE, 5),
    }
    out["surprised"] = out["o"]
    return out


def mouth_part(shapes):
    rest = shapes["rest"]
    variants = {k: v for k, v in shapes.items() if k != "rest"}
    return Part("mouth", "head", rest[0], rest[1], line=rest[2], variants=variants)


# ---------------------------------------------------------------- MARGO
def margo():
    skin, hair, top, trouser, shoe = "#e9b99a", "#1f5560", "#c2582f", "#3b3350", "#2a2430"
    P = []
    # hair behind: asymmetric wedge, long on screen right
    rear = poly([(-60, -548), (-52, -602), (0, -614), (52, -598), (70, -545), (86, -440), (40, -452), (20, -480), (-52, -500)], 0)
    P.append(Part("hair_rear", "head", rear, hair, views={
        "three_quarter": poly([(-72, -520), (-58, -600), (-6, -614), (44, -598), (62, -545), (74, -440), (32, -452), (8, -478), (-58, -470)]),
        "side": poly([(-92, -462), (-66, -590), (-10, -614), (40, -596), (52, -560), (6, -540), (-6, -478), (-44, -452)]),
        "back": poly(mirror(rear["pts"]))}))
    # legs: flared trousers
    for s, sg in (("l", -1), ("r", 1)):
        th = poly([(sg * 4, -300), (sg * 34, -300), (sg * 37, -160), (sg * 9, -160)])
        sh = poly([(sg * 9, -168), (sg * 37, -168), (sg * 56, -22), (sg * 6, -22)])
        ft = poly([(sg * 12, -28), (sg * 40, -28), (sg * 66, -12), (sg * 66, 0), (sg * 10, 0)])
        d = -sg * 17 + (8 if sg > 0 else -8)
        sft = poly([(-14 + d, -28), (14 + d, -28), (46 + d, -10), (46 + d, 0), (-14 + d, 0)])
        for name, joint, shape, col, sshape, mode in (
                ("thigh", "thigh", th, trouser, tf(th, dx=d - sg * 3), "silhouette"),
                ("shin", "shin", sh, trouser, tf(sh, dx=d, sx=.8, cx=sg * 23), "silhouette"),
                ("foot", "foot", ft, shoe, sft, "over")):
            P.append(Part(f"{name}_{s}", f"{joint}_{s}", shape, col, mode=mode, views={
                "three_quarter": tf(shape, sx=.9, dx=4) if name != "foot" else tf(shape, dx=8 if sg > 0 else 12, sx=1),
                "side": sshape}))
    hips = poly([(-34, -318), (34, -318), (35, -276), (-35, -276)])
    P.append(Part("hips", "root", hips, trouser, views={"three_quarter": tf(hips, sx=.9, dx=4), "side": tf(hips, sx=.62, dx=-2)}))
    torso = poly([(-24, -462), (24, -462), (50, -444), (34, -360), (36, -306), (-36, -306), (-34, -360), (-50, -444)])
    P.append(Part("torso", "torso", torso, top, views={
        "three_quarter": poly([(-20, -462), (24, -462), (44, -444), (36, -362), (36, -306), (-28, -306), (-28, -360), (-42, -442)]),
        "side": poly([(-18, -462), (18, -462), (26, -424), (22, -360), (24, -306), (-24, -306), (-20, -380), (-26, -440)])}))
    belt = rect(-36, -318, 36, -302)
    P.append(Part("belt", "torso", belt, "#e0a93b", line=4, views={"three_quarter": tf(belt, sx=.9, dx=4), "side": tf(belt, sx=.65)}))
    button = ell(0, -310, 7, 7)
    P.append(Part("buckle", "torso", button, WHITE, line=4, views={"three_quarter": tf(button, dx=14), "side": tf(button, dx=22), "back": None}))
    # arms: long and thin, rolled sleeve at the elbow
    for s, sg in (("l", -1), ("r", 1)):
        ua = capsule(sg * 45, -434, sg * 62, -356, 12, 11)
        fa = capsule(sg * 62, -356, sg * 70, -274, 8, 7)
        hd = poly([(sg * 63, -276), (sg * 78, -276), (sg * 84, -250), (sg * 77, -236), (sg * 68, -240), (sg * 64, -256), (sg * 55, -252)], 3)
        for name, joint, shape, col in (("upper_arm", "upper_arm", ua, top), ("forearm", "forearm", fa, skin), ("hand", "hand", hd, skin)):
            side = None if sg < 0 else tf(shape, dx=-56, sx=1)
            P.append(Part(f"{name}_{s}", f"{joint}_{s}", shape, col, mode="over", line=5, views={
                "three_quarter": tf(shape, dx=-sg * 4 + 3), "side": side}))
    neck = rect(-14, -486, 14, -452)
    P.append(Part("neck", "head", neck, skin, views={"side": tf(neck, dx=2)}))
    collar = poly([(-22, -470), (22, -470), (27, -448), (-27, -448)])
    P.append(Part("collar", "torso", collar, top, line=5, views={"three_quarter": tf(collar, dx=2), "side": tf(collar, sx=.85, dx=1)}))
    head = poly([(-44, -590), (0, -602), (44, -590), (52, -540), (42, -500), (16, -470), (-16, -470), (-42, -500), (-52, -540)], 4)
    P.append(Part("head", "head", head, skin, views={
        "three_quarter": poly([(-46, -588), (-2, -602), (40, -590), (52, -542), (48, -502), (28, -470), (-4, -470), (-38, -494), (-52, -540)], 4),
        "side": poly([(-48, -586), (-6, -602), (32, -590), (44, -552), (40, -500), (30, -470), (4, -470), (-24, -488), (-52, -538)], 4)}))
    ear = ell(-52, -530, 9, 14)
    P.append(Part("ear", "head", ear, skin, line=4, views={"three_quarter": tf(ear, dx=8), "side": ell(-16, -528, 10, 15), "back": ell(48, -530, 9, 14)}))
    ring = ell(-53, -505, 7, 9)
    P.append(Part("earring", "head", ring, "#e0a93b", line=3, views={"three_quarter": tf(ring, dx=8), "side": ell(-16, -503, 7, 9), "back": ell(49, -505, 7, 9)}))
    # face: heavy-lidded almond eyes
    for s, sg in (("l", -1), ("r", 1)):
        def eye(top_in, top_out, bot, sg=sg):
            pts = [(sg * 7, -541 + top_in), (sg * 22, -541 + (top_in + top_out) / 2 - 2), (sg * 39, -541 + top_out),
                   (sg * 33, -541 + bot), (sg * 20, -541 + bot + 2), (sg * 11, -541 + bot - 1)]
            return poly(pts if sg > 0 else pts[::-1], 2)
        base = eye(-4, -7, 9)
        P.append(Part(f"eye_{s}", "head", base, WHITE, line=4, variants={
            "blink": (eye(2, 1, 6), INK, 0), "happy": (eye(-3, -6, 3), None, None),
            "sad": (eye(-6, 2, 9), None, None), "surprised": (eye(-13, -14, 12), None, None),
            "angry": (eye(4, -7, 8), None, None)}))
        pup = ell(sg * 21, -537, 4.6, 6.4)
        P.append(Part(f"pupil_{s}", "head", pup, INK, line=0, variants={
            "blink": None, "happy": (ell(sg * 21, -541, 4.6, 4), None, None),
            "surprised": (ell(sg * 22, -541, 3.6, 4.4), None, None)}))

        def brow(yi, yo, sg=sg):
            pts = [(sg * 6, yi), (sg * 42, yo), (sg * 42, yo + 5), (sg * 6, yi + 7)]
            return poly(pts if sg > 0 else pts[::-1])
        base = brow(-560, -565)
        P.append(Part(f"brow_{s}", "head", base, INK, line=0, variants={
            "happy": (brow(-565, -567), None, None), "sad": (brow(-572, -556), None, None),
            "surprised": (brow(-572 if sg < 0 else -576, -570 if sg < 0 else -575), None, None),
            "angry": (brow(-550, -570), None, None)}))
    nose = poly([(-1, -538), (5, -538), (13, -509), (-1, -507)])
    P.append(Part("nose", "head", nose, "#d99a7c", line=4, views={
        "three_quarter": poly([(5, -538), (11, -538), (25, -510), (7, -506)]),
        "side": poly([(36, -542), (43, -544), (66, -510), (38, -505)]), "back": None}))
    m = mouth_shapes(3, -492, 36, .6, skew=-1)
    P.append(mouth_part(m))
    front = poly([(-56, -528), (-54, -586), (-20, -610), (32, -608), (58, -576), (62, -520), (44, -540), (28, -574), (-8, -580), (-36, -566), (-46, -540)])
    P.append(Part("hair_front", "head", front, hair, views={
        "three_quarter": poly([(-58, -520), (-54, -586), (-22, -610), (28, -608), (54, -578), (60, -530), (44, -546), (32, -574), (-2, -580), (-30, -562), (-42, -530)]),
        "side": poly([(-60, -512), (-58, -582), (-26, -610), (22, -606), (46, -582), (48, -562), (26, -574), (4, -568), (-2, -546), (-34, -532)]),
        "back": poly([(-84, -446), (-70, -545), (-52, -600), (0, -614), (54, -600), (60, -530), (44, -480), (6, -474), (-34, -470), (-46, -455)])}))
    return {"name": "MARGO VANTA", "file": "margo", "height": 612, "parts": P, "head": (0, -532, 190), "mouth": (3, -486, 74),
            "line": "Pitää kulmabaaria kuin verotarkastusta: kuivasti, tarkasti ja vaikuttumatta.",
            "palette": [skin, hair, top, trouser, "#e0a93b", shoe], "bg": "#e9e4d6"}


# ---------------------------------------------------------------- OTTO
def otto():
    skin, hair, shirt, brace, trouser, boot = "#d9946f", "#b9bcc0", "#2f7d74", "#e3a72f", "#5d4034", "#2a2430"
    P = []
    for s, sg in (("l", -1), ("r", 1)):
        th = poly([(sg * 6, -158), (sg * 52, -158), (sg * 50, -90), (sg * 18, -90)])
        sh = poly([(sg * 18, -96), (sg * 50, -96), (sg * 50, -24), (sg * 24, -24)])
        ft = poly([(sg * 20, -32), (sg * 54, -32), (sg * 78, -16), (sg * 78, 0), (sg * 18, 0)], 0)
        d = -sg * 30 + (9 if sg > 0 else -9)
        sft = poly([(-17 + d, -32), (17 + d, -32), (48 + d, -15), (48 + d, 0), (-17 + d, 0)])
        for name, shape, col, sshape, mode in (("thigh", th, trouser, tf(th, dx=d - sg * 2), "silhouette"),
                                               ("shin", sh, trouser, tf(sh, dx=d - sg * 3), "silhouette"),
                                               ("foot", ft, boot, sft, "over")):
            P.append(Part(f"{name}_{s}", f"{name}_{s}", shape, col, mode=mode, views={
                "three_quarter": tf(shape, sx=.92, dx=5) if name != "foot" else tf(shape, dx=10), "side": sshape}))
    hips = poly([(-54, -186), (54, -186), (52, -140), (-52, -140)])
    P.append(Part("hips", "root", hips, trouser, views={"three_quarter": tf(hips, sx=.92, dx=5), "side": tf(hips, sx=.66)}))
    torso = poly([(-50, -352), (50, -352), (104, -322), (96, -282), (58, -176), (-58, -176), (-96, -282), (-104, -322)], 0)
    P.append(Part("torso", "torso", torso, shirt, views={
        "three_quarter": poly([(-40, -352), (54, -352), (96, -322), (92, -280), (60, -176), (-46, -176), (-80, -278), (-88, -322)]),
        "side": poly([(-28, -352), (30, -352), (66, -314), (68, -270), (44, -176), (-40, -176), (-58, -260), (-56, -322)], 2)}))
    for s, sg in (("l", -1), ("r", 1)):
        br = poly([(sg * 30, -351), (sg * 48, -351), (sg * 36, -176), (sg * 20, -176)])
        P.append(Part(f"brace_{s}", "torso", br, brace, line=4, views={
            "three_quarter": tf(br, dx=7, sx=.95), "side": None if sg < 0 else poly([(-4, -351), (14, -351), (40, -176), (24, -176)]),
            "back": poly([(sg * 30, -351), (sg * 48, -351), (-sg * 20, -176), (-sg * 36, -176)])}))
    belt = rect(-56, -188, 56, -172)
    P.append(Part("belt", "root", belt, boot, line=4, views={"three_quarter": tf(belt, sx=.9, dx=6), "side": tf(belt, sx=.75)}))
    for s, sg in (("l", -1), ("r", 1)):
        ua = capsule(sg * 98, -310, sg * 113, -248, 25, 21)
        fa = capsule(sg * 113, -248, sg * 116, -186, 17, 14)
        hd = poly([(sg * 103, -188), (sg * 130, -188), (sg * 140, -158), (sg * 128, -138), (sg * 108, -138), (sg * 100, -160), (sg * 88, -158), (sg * 92, -176)], 3)
        for name, shape, col in (("upper_arm", ua, shirt), ("forearm", fa, skin), ("hand", hd, skin)):
            side = None if sg < 0 else tf(shape, dx=-104, sx=1)
            P.append(Part(f"{name}_{s}", f"{name}_{s}", shape, col, line=5, views={
                "three_quarter": tf(shape, dx=-sg * 10 + 4), "side": side}))
    neck = rect(-32, -376, 32, -340)
    P.append(Part("neck", "head", neck, skin, views={"side": tf(neck, sx=.9, dx=4)}))
    head = poly([(-64, -468), (64, -468), (68, -420), (60, -374), (36, -356), (-36, -356), (-60, -374), (-68, -420)], 3)
    P.append(Part("head", "head", head, skin, views={
        "three_quarter": poly([(-66, -468), (60, -468), (68, -424), (66, -374), (46, -356), (-24, -356), (-56, -376), (-68, -422)], 3),
        "side": poly([(-58, -468), (48, -468), (54, -424), (56, -374), (40, -356), (-10, -356), (-46, -378), (-60, -424)], 3)}))
    ear = ell(-68, -414, 12, 16)
    P.append(Part("ear", "head", ear, skin, line=4, views={"three_quarter": tf(ear, dx=10), "side": ell(-20, -412, 12, 17), "back": tf(ear, dx=2)}))
    ear_r = ell(68, -414, 12, 16)
    P.append(Part("ear_far", "head", ear_r, skin, line=4, views={"three_quarter": None, "side": None, "back": tf(ear_r, dx=-2)}))
    flat = poly([(-70, -424), (-72, -497), (72, -497), (70, -424), (58, -448), (52, -462), (-52, -462), (-58, -448)], 0)
    P.append(Part("hair_front", "head", flat, hair, views={
        "three_quarter": poly([(-70, -418), (-72, -497), (68, -497), (68, -446), (58, -462), (-40, -462), (-48, -440), (-58, -420)]),
        "side": poly([(-62, -398), (-66, -497), (58, -497), (56, -462), (-6, -462), (-12, -430), (-34, -420), (-38, -396)]),
        "back": poly([(-72, -497), (72, -497), (70, -400), (48, -374), (-48, -374), (-70, -400)], 2)}))
    # square glasses, no eye whites: ink pill eyes inside pale lenses
    for s, sg in (("l", -1), ("r", 1)):
        lens = poly([(sg * 9, -440), (sg * 55, -440), (sg * 55, -401), (sg * 9, -401)] if sg > 0 else
                    [(-55, -440), (-9, -440), (-9, -401), (-55, -401)], 2)
        P.append(Part(f"lens_{s}", "head", lens, "#dcebea", line=7))
        base = ell(sg * 29, -419, 6, 9)
        bar = rect(sg * 29 - 11, -421, sg * 29 + 11, -416)
        P.append(Part(f"pupil_{s}", "head", base, INK, line=0, variants={
            "blink": (bar, None, None), "happy": (poly([(sg * 29 - 13, -413), (sg * 29 - 8, -424), (sg * 29, -428), (sg * 29 + 8, -424), (sg * 29 + 13, -413), (sg * 29 + 6, -417), (sg * 29, -419), (sg * 29 - 6, -417)]), None, None),
            "sad": (ell(sg * 29, -413, 5.5, 7), None, None), "surprised": (ell(sg * 29, -420, 9, 12), None, None),
            "angry": (ell(sg * 26, -416, 6, 6), None, None)}))

        def brow(yi, yo, sg=sg):
            pts = [(sg * 8, yi), (sg * 56, yo), (sg * 56, yo + 10), (sg * 8, yi + 12)]
            return poly(pts if sg > 0 else pts[::-1])
        base = brow(-457, -457)
        P.append(Part(f"brow_{s}", "head", base, "#70737a", line=3, variants={
            "happy": (brow(-462, -460), None, None), "sad": (brow(-465, -449), None, None),
            "surprised": (brow(-475, -473), None, None), "angry": (brow(-440, -461), None, None)}))
    bridge = rect(-10, -430, 10, -423)
    P.append(Part("bridge", "head", bridge, INK, line=0, ))
    # temple arm: only drawn in the side view
    P.append(Part("temple", "head", bridge, INK, line=0, views={"front": None, "three_quarter": None, "back": None,
                                                             "side": rect(-16, -424, -3, -418)}))
    nose = poly([(-12, -418), (12, -418), (20, -388), (-20, -388)], 2)
    P.append(Part("nose", "head", nose, "#c97d5c", line=4, views={
        "three_quarter": poly([(-4, -418), (16, -418), (32, -390), (-4, -386)], 2),
        "side": poly([(40, -420), (56, -420), (80, -391), (44, -386)], 2), "back": None}))
    m = mouth_shapes(0, -376, 52, .52)
    P.append(mouth_part(m))
    return {"name": "OTTO BRASK", "file": "otto", "height": 497, "parts": P, "head": (0, -424, 180), "mouth": (0, -371, 90),
            "line": "Eläkkeellä oleva ostarin vartija, jolle jokainen olohuone on yhä tapahtumapaikka.",
            "palette": [skin, hair, shirt, brace, trouser, boot], "bg": "#e6e9e0"}


# ---------------------------------------------------------------- JUNO
def juno():
    skin, hair, coat, lining, leg, boot, band = "#8a5640", "#2b1c2e", "#e0586a", "#f2d9a6", "#2f4a78", "#f0b43c", "#3fb0a2"
    P = []
    plume = poly([(-10, -500), (-26, -546), (0, -572), (48, -582), (96, -558), (112, -512), (100, -470), (86, -506), (66, -528), (34, -530), (16, -500)], 4)
    P.append(Part("ponytail", "head", plume, hair, views={
        "three_quarter": tf(plume, dx=-32),
        "side": poly([(-4, -500), (-4, -556), (-40, -580), (-92, -562), (-114, -508), (-102, -456), (-84, -498), (-66, -520), (-34, -524), (-20, -498)], 4),
        "back": poly(mirror(plume["pts"]), 4)}))
    for s, sg in (("l", -1), ("r", 1)):
        th = poly([(sg * 10, -210), (sg * 36, -210), (sg * 34, -112), (sg * 14, -112)])
        sh = poly([(sg * 14, -118), (sg * 34, -118), (sg * 34, -46), (sg * 16, -46)])
        ft = poly([(sg * 10, -58), (sg * 42, -58), (sg * 44, -30), (sg * 68, -20), (sg * 66, 0), (sg * 8, 0)], 2)
        d = -sg * 22 + (9 if sg > 0 else -9)
        sft = poly([(-18 + d, -58), (14 + d, -58), (18 + d, -30), (48 + d, -20), (46 + d, 0), (-20 + d, 0)], 2)
        for name, shape, col, sshape, mode in (("thigh", th, leg, tf(th, dx=d), "silhouette"),
                                               ("shin", sh, leg, tf(sh, dx=d), "silhouette"),
                                               ("foot", ft, boot, sft, "over")):
            P.append(Part(f"{name}_{s}", f"{name}_{s}", shape, col, mode=mode, views={
                "three_quarter": tf(shape, sx=.92, dx=5) if name != "foot" else tf(shape, dx=10), "side": sshape}))
    coatf = poly([(-30, -398), (30, -398), (54, -372), (70, -290), (98, -172), (52, -160), (0, -156), (-52, -160), (-98, -172), (-70, -290), (-54, -372)], 2)
    P.append(Part("coat", "torso", coatf, coat, views={
        "three_quarter": poly([(-24, -398), (32, -398), (52, -372), (66, -290), (92, -172), (52, -158), (8, -156), (-40, -162), (-82, -174), (-58, -290), (-44, -372)], 2),
        "side": poly([(-24, -398), (22, -398), (34, -368), (38, -290), (52, -168), (14, -158), (-26, -160), (-66, -176), (-44, -290), (-36, -370)], 2)}))
    plk = poly([(-7, -390), (7, -390), (12, -158), (-12, -158)])
    P.append(Part("placket", "torso", plk, lining, line=4, views={
        "three_quarter": tf(plk, dx=16), "side": poly([(20, -386), (30, -386), (50, -168), (36, -162)]), "back": None}))
    for i, y in enumerate((-338, -276, -214)):
        t = ell(20, y, 8, 8)
        P.append(Part(f"toggle_{i}", "torso", t, band, line=4, views={"three_quarter": tf(t, dx=14), "side": None, "back": None}))
    for s, sg in (("l", -1), ("r", 1)):
        ua = poly([(sg * 40, -376), (sg * 58, -368), (sg * 82, -296), (sg * 58, -286), (sg * 38, -346)], 2)
        fa = capsule(sg * 70, -293, sg * 82, -232, 12, 9)
        hd = poly([(sg * 74, -234), (sg * 91, -234), (sg * 98, -210), (sg * 90, -194), (sg * 78, -196), (sg * 74, -212), (sg * 64, -210), (sg * 68, -224)], 3)
        for name, shape, col, dxs in (("upper_arm", ua, coat, -52), ("forearm", fa, skin, -66), ("hand", hd, skin, -66)):
            if name == "upper_arm":
                side = poly([(-14, -372), (8, -368), (20, -296), (-12, -290), (-20, -346)], 2)
            else:
                side = tf(shape, dx=-70)
            P.append(Part(f"{name}_{s}", f"{name}_{s}", shape, col, line=5, views={
                "three_quarter": tf(shape, dx=-sg * 6 + 4), "side": None if sg < 0 else side}))
    neck = rect(-15, -414, 15, -390)
    P.append(Part("neck", "head", neck, skin, views={"side": tf(neck, dx=2)}))
    collar = poly([(-42, -402), (-8, -400), (0, -380), (8, -400), (42, -402), (34, -374), (0, -368), (-34, -374)], 2)
    P.append(Part("collar", "torso", collar, lining, line=5, views={
        "three_quarter": tf(collar, dx=8, sx=.92), "side": poly([(-30, -402), (24, -402), (34, -378), (4, -372), (-32, -382)], 2),
        "back": poly([(-44, -402), (44, -402), (36, -364), (0, -348), (-36, -364)], 2)}))
    head = poly([(-42, -510), (0, -524), (42, -510), (54, -466), (66, -434), (48, -408), (0, -400), (-48, -408), (-66, -434), (-54, -466)], 4)
    P.append(Part("head", "head", head, skin, views={
        "three_quarter": poly([(-46, -508), (-2, -524), (38, -510), (50, -468), (68, -436), (54, -408), (14, -400), (-36, -408), (-58, -436), (-54, -468)], 4),
        "side": poly([(-44, -506), (-4, -524), (32, -508), (42, -468), (54, -436), (44, -408), (20, -400), (-20, -408), (-48, -440), (-54, -474)], 4)}))
    ear = ell(-58, -456, 9, 13)
    P.append(Part("ear", "head", ear, skin, line=4, views={"three_quarter": tf(ear, dx=8), "side": ell(-18, -452, 10, 14), "back": ell(54, -456, 9, 13)}))
    stud = ell(-61, -436, 8, 8)
    P.append(Part("earring", "head", stud, band, line=3, views={"three_quarter": tf(stud, dx=8), "side": ell(-19, -430, 8, 8), "back": ell(57, -436, 8, 8)}))
    # dome eyes: flat underside, round top
    for s, sg in (("l", -1), ("r", 1)):
        def dome(rise, floor, tilt=0, sg=sg):
            cx = sg * 23
            pts = [(cx - 15, floor - sg * tilt), (cx - 15, floor - rise * .7 - sg * tilt), (cx - 7, floor - rise),
                   (cx + 7, floor - rise), (cx + 15, floor - rise * .7 + sg * tilt), (cx + 15, floor + sg * tilt)]
            return poly(pts, 3)
        base = dome(30, -448)
        P.append(Part(f"eye_{s}", "head", base, WHITE, line=4, variants={
            "blink": (rect(sg * 23 - 15, -455, sg * 23 + 15, -449), INK, 0),
            "happy": (poly([(sg * 23 - 16, -450), (sg * 23 - 9, -466), (sg * 23, -470), (sg * 23 + 9, -466), (sg * 23 + 16, -450), (sg * 23, -460)], 2), INK, 0),
            "sad": (dome(24, -448, -5), None, None), "surprised": (dome(42, -446), None, None),
            "angry": (dome(19, -449, -6), None, None)}))
        pup = ell(sg * 22, -458, 6.5, 8)
        P.append(Part(f"pupil_{s}", "head", pup, INK, line=0, variants={
            "blink": None, "happy": None, "sad": (ell(sg * 22, -456, 6, 6), None, None),
            "surprised": (ell(sg * 23, -466, 5, 6), None, None), "angry": (ell(sg * 19, -457, 5, 5.5), None, None)}))

        def brow(yi, ym, yo, sg=sg):
            pts = [(sg * 8, yi), (sg * 24, ym), (sg * 39, yo), (sg * 39, yo + 6), (sg * 24, ym + 7), (sg * 8, yi + 6)]
            return poly(pts if sg > 0 else pts[::-1], 2)
        base = brow(-491, -496, -490)
        P.append(Part(f"brow_{s}", "head", base, hair, line=0, variants={
            "happy": (brow(-495, -502, -495), None, None), "sad": (brow(-501, -493, -483), None, None),
            "surprised": (brow(-498, -505, -498), None, None), "angry": (brow(-478, -490, -497), None, None)}))
    nose = poly([(-6, -446), (6, -446), (9, -434), (0, -430), (-9, -434)], 3)
    P.append(Part("nose", "head", nose, "#6e3f31", line=0, views={
        "three_quarter": tf(nose, dx=8), "side": poly([(38, -450), (58, -434), (50, -428), (38, -430)], 2), "back": None}))
    for s, sg in (("l", -1), ("r", 1)):
        for i, (x, y) in enumerate(((34, -437), (45, -434))):
            f = ell(sg * x, y, 2.6, 2.6)
            P.append(Part(f"freckle_{s}{i}", "head", f, "#5a3128", line=0))
    m = mouth_shapes(0, -421, 40, .5)
    P.append(mouth_part(m))
    front = poly([(-50, -462), (-54, -500), (-30, -526), (4, -534), (38, -524), (55, -498), (52, -466), (40, -490), (24, -500), (10, -514), (-6, -496), (-28, -502), (-42, -488)], 3)
    P.append(Part("hair_front", "head", front, hair, views={
        "three_quarter": poly([(-56, -440), (-56, -502), (-32, -526), (0, -534), (34, -524), (50, -500), (48, -476), (38, -492), (24, -502), (12, -512), (-4, -496), (-28, -498), (-38, -460)], 3),
        "side": poly([(-52, -430), (-58, -500), (-36, -526), (-2, -534), (28, -522), (44, -496), (30, -500), (14, -506), (-4, -494), (-4, -466), (-28, -448)], 3),
        "back": poly([(-62, -434), (-54, -500), (-30, -526), (0, -534), (30, -526), (54, -500), (62, -434), (40, -406), (0, -398), (-40, -406)], 3)}))
    tie = poly([(-8, -532), (24, -540), (30, -520), (-2, -510)], 3)
    P.append(Part("hairband", "head", tie, band, line=5, views={"three_quarter": tf(tie, dx=-32), "side": tf(tie, dx=-32, sx=.8), "back": tf(tie, dx=-18)}))
    return {"name": "JUNO PELLE", "file": "juno", "height": 582, "parts": P, "head": (8, -488, 208), "mouth": (0, -417, 74),
            "line": "Innostunut aloittelija kaikessa, asiantuntija ei missään.",
            "palette": [skin, hair, coat, lining, band, leg, boot], "bg": "#e4e7ec"}


# ---------------------------------------------------------------- renderer
def path(shape):
    """SVG path; `smooth` uses the rig's own rounding (quadratic B-spline)."""
    pts, n = shape["pts"], len(shape["pts"])
    f = lambda p: f"{p[0]:.1f},{p[1]:.1f}"
    if not shape.get("smooth"):
        return "M" + " L".join(map(f, pts)) + " Z"
    mid = [((pts[i][0] + pts[(i + 1) % n][0]) / 2, (pts[i][1] + pts[(i + 1) % n][1]) / 2) for i in range(n)]
    return "M" + f(mid[-1]) + "".join(f" Q{f(pts[i])} {f(mid[i])}" for i in range(n)) + " Z"


def element(shape, attrs):
    if "ell" in shape:
        x, y, rx, ry = shape["ell"]
        return f'<ellipse cx="{x:.1f}" cy="{y:.1f}" rx="{rx:.1f}" ry="{ry:.1f}" {attrs}/>'
    return f'<path d="{path(shape)}" {attrs}/>'


def ordered(parts):
    """Draw order: brows over the fringe, forearms and hands in front."""
    rank = lambda p: 2 if p.id.startswith(("forearm_", "hand_")) else 1 if p.id.startswith("brow_") else 0
    return sorted(parts, key=rank)


def figure(ch, view="front", state=()):
    drawn = [(p, r) for p in ordered(ch["parts"]) if (r := p.resolve(view, state))]
    out = []
    for p, (shape, fill, line) in drawn:
        if p.mode == "silhouette" and line:
            out.append(element(shape, f'fill="{INK}" stroke="{INK}" stroke-width="{2 * line}" stroke-linejoin="round"'))
    for p, (shape, fill, line) in drawn:
        stroke = f' stroke="{INK}" stroke-width="{line}" stroke-linejoin="round"' if line and p.mode == "over" else ""
        out.append(element(shape, f'fill="{fill}"{stroke}'))
    return "".join(out)


def text(x, y, s, size=26, weight=400, anchor="middle", fill=INK):
    return (f'<text x="{x}" y="{y}" font-family="Helvetica, Arial, sans-serif" font-size="{size}" '
            f'font-weight="{weight}" text-anchor="{anchor}" fill="{fill}">{s}</text>')


def card(x, y, w, h, fill="#ffffff"):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="10" fill="{fill}"/>'


def crop(ch, x, y, w, h, box, state):
    cx, cy, bw, bh = box
    return (f'<svg x="{x}" y="{y}" width="{w}" height="{h}" viewBox="{cx - bw / 2} {cy - bh / 2} {bw} {bh}" overflow="hidden">'
            f'{figure(ch, "front", state)}</svg>')


def sheet(ch):
    W, H = 2400, 2400
    o = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">',
         f'<rect width="{W}" height="{H}" fill="{ch["bg"]}"/>',
         text(60, 100, ch["name"], 72, 700, "start"), text(60, 152, ch["line"], 34, 400, "start"),
         text(W - 60, 100, f'seisova korkeus {ch["height"]} px (1920×1080)', 30, 400, "end"),
         text(W - 60, 145, "ääriviiva #1c1a22 · tasavärit", 24, 400, "end")]
    # turnaround at canvas scale
    ground = 950
    o.append(card(40, 200, 2320, 820))
    for i, (view, fi) in enumerate(zip(VIEWS, VIEW_FI)):
        cx = 340 + i * 573
        o.append(f'<g transform="translate({cx},{ground})">{figure(ch, view)}</g>')
        o.append(text(cx, 1000, fi, 28))
    o.append(f'<path d="M60 {ground + 3} H2340" stroke="#8c8894" stroke-width="3"/>')
    top = ground - ch["height"]
    o.append(f'<path d="M60 {top} H2340" stroke="#8c8894" stroke-width="2" stroke-dasharray="10 10"/>')
    o.append(text(66, top - 10, f'{ch["height"]} px', 22, 400, "start", "#5d5966"))
    # expressions + blink
    o.append(text(60, 1090, "Ilmeet ja räpäytys", 40, 700, "start"))
    hx, hy, hs = ch["head"]
    cw, gap = 370, 20
    for i, (state, fi) in enumerate([((), EMOTION_FI[0])] + [((e,), f) for e, f in zip(EMOTIONS[1:], EMOTION_FI[1:])] + [(("blink",), "räpäytys")]):
        x = 40 + i * (cw + 20)
        o.append(card(x, 1120, cw, cw + 60))
        o.append(crop(ch, x, 1120, cw, cw, (hx, hy, hs, hs), state))
        o.append(text(x + cw / 2, 1120 + cw + 40, fi, 30))
    # mouths
    o.append(text(60, 1630, "Suut: 13 viseemiä (motion_lipsync::Viseme), yksi vaihdettava monikulmio per muoto", 40, 700, "start"))
    mx, my, ms = ch["mouth"]
    for i, v in enumerate(VISEMES):
        col, row = i % 7, i // 7
        x, y = 40 + col * 332, 1660 + row * 330
        o.append(card(x, y, 312, 310))
        o.append(crop(ch, x + 6, y, 300, 250, (mx, my + ms * .02, ms * 1.2, ms), () if v == "rest" else (v,)))
        o.append(text(x + 156, y + 292, v, 30, 700))
    # palette
    x, y = 40 + 6 * 332, 1990
    o.append(card(x, y, 312, 310))
    o.append(text(x + 156, y + 44, "paletti", 30, 700))
    for i, c in enumerate(ch["palette"] + [INK]):
        sx, sy = x + 22 + (i % 4) * 70, y + 70 + (i // 4) * 90
        o.append(f'<rect x="{sx}" y="{sy}" width="60" height="60" fill="{c}" stroke="{INK}" stroke-width="3"/>')
        o.append(text(sx + 30, sy + 80, c, 14))
    o.append("</svg>")
    return "\n".join(o)


# ---------------------------------------------------------------- rig limit checks
def crosses(a, b, c, d):
    s = lambda p, q, r: (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    return s(a, b, c) * s(a, b, d) < 0 and s(c, d, a) * s(c, d, b) < 0


def check(ch):
    problems = []
    parts = ch["parts"]
    for p in parts:
        shapes = [("base", p.shape)]
        shapes += [(k, v[0] if isinstance(v, tuple) else v) for k, v in p.views.items() if v]
        shapes += [(k, v[0]) for k, v in p.variants.items() if v]
        for label, s in shapes:
            if "pts" not in s:
                continue
            pts, n = s["pts"], len(s["pts"])
            if not 3 <= n <= 64:
                problems.append(f"{p.id}/{label}: {n} points")
            if any(crosses(pts[i], pts[(i + 1) % n], pts[j], pts[(j + 1) % n])
                   for i in range(n) for j in range(i + 2, n) if not (i == 0 and j == n - 1)):
                problems.append(f"{p.id}/{label}: self-intersecting")
        if len(p.variants) > 16:
            problems.append(f"{p.id}: {len(p.variants)} variants")
    return problems


if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    for ch in (margo(), otto(), juno()):
        turn_face(ch["parts"])
        with open(os.path.join(here, ch["file"] + ".svg"), "w", encoding="utf-8") as f:
            f.write(sheet(ch))
        print(ch["file"], len(ch["parts"]), "parts;", check(ch) or "limits ok")
