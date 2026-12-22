"""Expansion buildings in the same oblique projection as the landing site."""

from math import cos, sin, sqrt, tau

import cairo

from structures import (CREAM, GOLD, ICE, INK, ORANGE, RED, SILVER, STEEL, WHITE,
                        _box, _drum, _fill, _light, _line, _oval, _paint, _pipe,
                        _poly, _survey)


def _accumulator(c, stage, live, t):
    for i in range(3):
        x, y = -55 + 33*i, -11 + 8*i
        _box(c, x, y, 26, 18, 6, (SILVER, INK, STEEL))
        if stage == 1:
            for dx in (2, 24):
                _pipe(c, (x+dx, y-5), (x+dx, y-28), colour=SILVER, width=2)
            _box(c, x+3, y-5, 19, 16, 10, (SILVER, 0x218989, STEEL))
            continue
        _box(c, x, y-5, 26, 18, 39, (SILVER, 0x13626A, 0x214451))
        for j in range(4):
            level = y-11-j*9
            _line(c, 0x29B8A7, 6, (x+4, level), (x+22, level+4.5))
            if live and j == int(t*2+i) % 4:
                _line(c, ICE, 3, (x+4, level), (x+22, level+4.5))
        _box(c, x-1, y-43, 28, 18, 4)
        for dx, colour in [(13, INK), (29, RED)]:
            _drum(c, x+dx, y-50+dx/4, 4, 5, colour, colour)
        if stage == 3:
            if i:
                _pipe(c, (x-4, y-56), (x+13, y-52), width=3)
            _poly(c, GOLD, (x+16, y-34), (x+6, y-19), (x+13, y-19),
                  (x+11, y-9), (x+21, y-24), (x+14, y-24))
            if live:
                _light(c, x+30, y-10, ICE)


def _workshop(c, stage, live, t):
    _box(c, -55, -10, 44, 23, 7, (SILVER, ORANGE, STEEL))
    _box(c, 9, 8, 28, 17, 12, (CREAM, SILVER, INK))
    for dx in range(13, 36, 7):
        _line(c, INK, 3, (dx, 1+(dx-13)/4), (dx, 5+(dx-13)/4))
    if stage == 1:
        _pipe(c, (-54, -17), (-54, -52), (-11, -41), (-11, -6), colour=ORANGE)
        _line(c, INK, 3, (-53, -17), (-11, -41))
        return
    _box(c, -55, -14, 44, 23, 36, (GOLD, ORANGE, 0xA54024))
    _box(c, -51, -12, 33, 3, 27, (WHITE, INK, STEEL))
    for j in range(5 if not live else 2):
        y = -35 + j*4
        _line(c, SILVER, 2.5, (-48, y), (-21, y+7))
    for j in range(4):
        _line(c, STEEL, 3, (-46+j*9, -51+j*2), (-34+j*9, -57+j*2))
    _drum(c, 0, -3, 10, 12, ORANGE)
    # Equal length links. Solve the upper elbow position as the torch traverses the jig.
    reach = 33 + 10*sin(1.5*t) if live else 34
    shoulder, wrist = (0, -18), (reach, -32)
    h = sqrt(34**2 / (reach**2 + 14**2) - .25)
    elbow = (reach/2 - 14*h, -25 - reach*h)
    _pipe(c, (7, -20), (elbow[0]+6, elbow[1]+4), colour=SILVER, width=3)
    _pipe(c, shoulder, elbow, wrist, colour=ORANGE, width=10)
    _pipe(c, wrist, (reach, -16), colour=SILVER)
    for x, y in (shoulder, elbow, wrist):
        _oval(c, x, y, 6, 6, STEEL)
        _oval(c, x, y, 3, 3, WHITE)
    if stage == 3:
        _box(c, 15, -5, 24, 8, 6, (SILVER, STEEL, INK))
        _line(c, INK, 5, (reach, -19), (reach, -12))
        if live:
            _light(c, -44, -19, ICE)
            _light(c, reach, -11, ICE)
            for i in range(5):
                f = (t*3 + i/5) % 1
                _oval(c, reach+14*f*cos(i*3), -11-34*f*(1-f), 1.5, 1, GOLD, None)


def _nursery(c, stage, live, t):
    # The curved ribs run over the seed beds to the shaded end wall.
    def front(x, y):
        c.move_to(x, y)
        c.curve_to(x, y-35, x+9, y-53, x+20, y-50)

    def arch(x, y):
        front(x, y)
        c.curve_to(x+34, y-47, x+39, y-32, x+39, y-19)

    if stage >= 2:
        front(-58, -8)
        c.line_to(38, -39)
        c.line_to(18, 11)
        c.close_path()
        _fill(c, 0x266B62, INK)
        for i in range(8):
            x, y = -52 + 9*i, -11 + i*2.25
            if stage == 3:
                _line(c, 0x6FC857 if live else 0x549647, 7, (x, y), (x, y-14))
                _line(c, 0xD0FF66 if live else 0x95BC65, 4,
                      (x-3, y-19), (x, y-14), (x+3, y-23))
        _line(c, SILVER, 5, (-56, -9), (18, 10))
        _line(c, 0x71D9C5, 10, (-50, -39), (26, -20))
        _line(c, ICE if live else SILVER, 3, (-43, -50), (33, -31))
        arch(18, 11)
        c.close_path()
        _fill(c, 0x437D80, INK)
    for i in range(5):
        arch(-58+19*i, -8+4.75*i)
        c.set_line_width(4)
        _paint(c, INK)
        c.stroke_preserve()
        _line(c, WHITE, 2)
    _pipe(c, (-38, -58), (38, -39), colour=CREAM, width=2)
    if stage >= 2:
        _oval(c, 38, -22, 10, 10, INK)
        for i in range(3):
            a = i*tau/3 + (t*2 if live else 0)
            _line(c, ICE if live else SILVER, 4, (38, -22), (38+6*cos(a), -22+6*sin(a)))
        _box(c, 26, 9, 9, 15, 14)
        if live:
            _light(c, 31, 1, ICE)


def _cistern(c, stage, live, t):
    for x, y in ((26, -7), (-25, -1)):
        _drum(c, x, y, 29, 5, STEEL, INK)
        if stage == 1:
            _drum(c, x, y-5, 27, 9, 0x3476AC, STEEL)
            _oval(c, x, y-14, 24, 8, INK)
            continue
        _drum(c, x, y-5, 28, 36, 0x297BD0)
        for dy in (6, 33):
            _drum(c, x, y-dy, 28, 5, SILVER, None)
        _drum(c, x, y-40, 29, 5, CREAM)
        _drum(c, x, y-45, 9, 4, STEEL, SILVER)
        _line(c, INK, 6, (x-17, y-25), (x-17, y-7))
        _line(c, ICE if live else SILVER, 3, (x-17, y-25), (x-17, y-7))
        for dy in (7, 13, 19, 25):
            _line(c, INK, 1.5, (x-14, y-dy), (x-10, y-dy))
    if stage == 3:
        _pipe(c, (-25, -51), (-25, -61), (26, -67), (26, -56),
              colour=ICE if live else SILVER, width=5)
        _pipe(c, (-24, -7), (-24, 5), (22, 10), (22, -9), width=4)
        _oval(c, 0, 7, 8, 8, ORANGE)
        _oval(c, 0, 7, 6, 6, INK)
        for i in range(4):
            angle = tau*i/4 + (t if live else 0)
            _line(c, ORANGE, 2, (0, 7), (6*cos(angle), 7+6*sin(angle)))
        if live:
            _light(c, -25 + 51*(t % 2)/2, -61-3*(t % 2), ICE)


def _quarters(c, stage, live, t):
    if stage >= 2:
        _pipe(c, (-29, -21), (0, -40), (26, -13), colour=SILVER, width=12)
        _pipe(c, (-15, -7), (14, -4), colour=ORANGE, width=13)
    height = 6 if stage == 1 else 32
    for x, y in ((0, -20), (-30, 2), (27, 7)):
        rim = [(x+u, y+v) for u, v in [(-25, 4), (-12, 10), (13, 10), (25, 4),
                                        (25, -4), (12, -10), (-12, -10), (-25, -4)]]
        _poly(c, WHITE, *((a, b-height) for a, b in rim))
        _poly(c, SILVER, rim[3], rim[4], (x+25, y-4-height), (x+25, y+4-height))
        for (a, b), (u, v), colour in zip(rim, rim[1:], (WHITE, CREAM, SILVER)):
            _poly(c, colour, (a, b), (a, b-height), (u, v-height), (u, v))
        if stage == 1:
            _oval(c, x, y-6, 15, 5, STEEL)
            continue
        _box(c, x-9, y-32, 12, 8, 3, (SILVER, STEEL, INK))
        _line(c, INK, 10, (x-18, y-10), (x+17, y-10))
        for dx in (-15, -5, 5, 15):
            _line(c, GOLD if live else STEEL, 5, (x+dx, y-9), (x+dx, y-11))
        if y > 0:
            _box(c, x-12, y+11, 16, 6, 12)
            _poly(c, INK, (x-9, y+1), (x+1, y+4), (x+1, y+14), (x-9, y+11))
            if live:
                _line(c, ICE, 2, (x-7, y+4), (x-1, y+6))
    if stage == 3:
        _pipe(c, (12, -52), (12, -69), colour=SILVER, width=2)
        _line(c, INK, 2, (6, -62), (18, -65))
        if live:
            _light(c, 12, -69, ICE if sin(t*3) > 0 else GOLD)


def _beacon(c, stage, live, t):
    _drum(c, 0, 0, 33, 8, STEEL)
    _drum(c, 0, -8, 20, 6, ORANGE)
    for x in (-15, 15):
        _pipe(c, (x, -12), (5, -34), colour=SILVER, width=7)
    _box(c, -48, 5, 15, 11, 18)
    if stage == 1:
        return
    c.translate(0, -43)
    c.rotate(-.38 + (.1*sin(.6*t) if live else 0))
    c.move_to(-46, 0)
    c.curve_to(-28, 40, 28, 40, 46, 0)
    _fill(c, 0xBA6221, INK)
    _oval(c, 0, 0, 46, 17, GOLD)
    _oval(c, 0, 0, 40, 14, 0xFFDD78)
    for i in range(12):
        a = tau*i/12
        _line(c, ORANGE, 1.5, (0, 4), (40*cos(a), 14*sin(a)))
    _oval(c, 0, 3, 11, 5, ORANGE)
    if stage == 3:
        for anchor in ((-33, 8), (0, -14), (33, 8)):
            _line(c, INK, 2.5, anchor, (0, -24))
        _oval(c, 0, -24, 6, 5, STEEL)
        if live:
            _light(c, 0, -25, ICE)


_BUILDINGS = {"Accumulator": _accumulator, "Workshop": _workshop, "Nursery": _nursery,
              "Cistern": _cistern, "Quarters": _quarters, "Beacon": _beacon}


def draw_expansion(c, site, stage, active, t):
    """Draw an expansion site with motion driven only by replay time."""
    c.save()
    c.new_path()
    c.set_dash([])
    c.set_line_join(cairo.LINE_JOIN_ROUND)
    c.set_line_cap(cairo.LINE_CAP_ROUND)
    if stage == 0:
        _survey(c)
    else:
        _paint(c, 0x3A1D27, .42)
        for point in [(-55, 4), (-15, -20), (41, -17), (76, 8), (29, 24)]:
            c.line_to(*point)
        c.fill()
        if site not in ("Quarters", "Cistern"):
            _box(c, -60, -4, 80, 40, 5, (STEEL, INK, SILVER))
        _BUILDINGS[site](c, stage, stage == 3 and active, t)
    c.restore()
