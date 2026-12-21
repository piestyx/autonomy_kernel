"""Small oblique illustrations. All dimensions are relative to a site's footprint."""

from math import cos, sin, tau

import cairo

INK, STEEL, SILVER = 0x27303B, 0x536371, 0xA9B6BC
CREAM, WHITE = 0xECDCC0, 0xFFFAE5
ORANGE, GOLD, RED, ICE = 0xE0722D, 0xFFC343, 0xFA482D, 0x62F4FE


def _paint(c, colour, alpha=1):
    c.set_source_rgba((colour >> 16) / 255, (colour >> 8 & 255) / 255,
                      (colour & 255) / 255, alpha)


def _line(c, colour, width, *points):
    _paint(c, colour)
    c.set_line_width(width)
    for point in points:
        c.line_to(*point)
    c.stroke()


def _fill(c, colour, edge):
    _paint(c, colour)
    if edge is not None:
        c.fill_preserve()
        _line(c, edge, 1)
    else:
        c.fill()


def _poly(c, colour, *points, edge=INK):
    for point in points:
        c.line_to(*point)
    c.close_path()
    _fill(c, colour, edge)


def _oval(c, x, y, rx, ry, colour, edge=INK):
    c.save()
    c.translate(x, y)
    c.scale(rx, ry)
    c.arc(0, 0, 1, 0, tau)
    c.restore()
    _fill(c, colour, edge)


def _light(c, x, y, colour):
    for radius, alpha in [(8, 0.08), (4, 0.24), (2, 1), (1, 1)]:
        _paint(c, WHITE if radius == 1 else colour, alpha)
        c.arc(x, y, radius, 0, tau)
        c.fill()


def _box(c, x, y, w, d, h, shades=(WHITE, CREAM, SILVER)):
    """Cabinet with the near left corner at (x,y)."""
    start, front = (x, y - h), (x + w, y + w / 4 - h)
    right = (x + w + d, front[1] - d / 2)
    _poly(c, shades[1], (x, y), start, front, (x + w, y + w / 4))
    _poly(c, shades[2], (x + w, y + w / 4), front, right, (right[0], right[1] + h))
    _poly(c, shades[0], start, (x + d, y - h - d / 2), right, front)
    if d >= 9 and h >= 13:
        for i in range(3):
            _line(c, STEEL, 1, (x + w + 2, front[1] + 4 + 2 * i),
                  (right[0] - 2, right[1] + 6 + 2 * i))
        _line(c, STEEL, 2, (x + 1, y - 1), (x + w - 1, y + w / 4 - 1))


def _drum(c, x, y, r, h, colour=CREAM, cap=WHITE):
    """A cylinder, or just a wraparound strip if there is no cap."""
    top, rise = y - h, r * 0.36
    c.save()
    c.translate(x, y)
    c.scale(r, rise)
    c.arc(0, 0, 1, 0, tau / 2)
    c.arc_negative(0, -h / rise, 1, tau / 2, 0)
    c.close_path()
    c.restore()
    _paint(c, colour)
    c.fill_preserve()
    shade = cairo.LinearGradient(x - r, 0, x + r, 0)
    for u, alpha in ((0, .24), (.12, 0), (.53, 0), (.82, .54), (1, .8)):
        shade.add_color_stop_rgba(u, .09, .13, .18, alpha)
    c.set_source(shade)
    c.fill_preserve()
    _line(c, INK, 1)
    if r <= 20:
        _line(c, WHITE, r * .09, (x - r * .61, top + rise * .8), (x - r * .61, y + rise * .8))
    if cap is not None:
        _oval(c, x, top, r, rise, cap)


def _pipe(c, *points, colour=GOLD, width=4):
    _line(c, INK, width + 2, *points)
    _line(c, colour, width, *points)
    _line(c, WHITE, .8, *((x - .6, y - .6) for x, y in points))


def _mine(c, stage, active, t):
    # Concentric benches reveal darker rock as the excavation advances.
    for i, colour in enumerate((0xE89C58, 0xB55F3B, 0x8A422E, 0x633132, 0x382831)[:stage + 1]):
        s = 1 - .14 * i
        rim = [(-44, -8), (-14, -24), (32, -21), (56, -8), (49, 9), (9, 22), (-39, 12)]
        points = [(10 + x * s, y * s) for x, y in rim]
        _poly(c, colour, *points, edge=0x69342C)
        _line(c, 0xF8AA67, 1.4, *points[-3:])
    for x, y in ((-60, 10), (-53, 12), (0, 16), (7, 13), (18, 18), (30, 15)):
        _poly(c, 0x974C32, (x - 5, y), (x, y - 5), (x + 6, y), (x, y + 2), edge=0x5B3630)
        _line(c, 0xF7B879, 1.4, (x - 4, y), (x, y - 4))
    # Tracks, engine, cab and articulated boom.
    _line(c, INK, 13, (-50, -2), (-17, 5))
    for x in range(-50, -11, 7):
        _oval(c, x, -2 + (x + 50) / 5, 3, 3.8, STEEL)
    _box(c, -58, -10, 38, 11, 13, (GOLD, ORANGE, STEEL))
    for x in range(-54, -42, 3):
        _line(c, INK, 1.5, (x, -19), (x, -14))
    _poly(c, GOLD, (-43, -19), (-42, -43), (-20, -39), (-15, -13))
    _poly(c, STEEL, (-39, -27), (-39, -40), (-23, -37), (-21, -24))
    _line(c, ICE, 1.5, (-37, -37), (-26, -35))
    _line(c, INK, 2, (-29, -38), (-29, -22))
    _box(c, -46, -42, 27, 7, 3, (WHITE, GOLD, ORANGE))
    lift = 7 * sin(t * .9) if active else 0
    elbow, bucket = (16, -57 + lift), (48, -14 + lift)
    _pipe(c, (-25, -15), elbow, bucket, width=8)
    _pipe(c, (-12, -18), (14, elbow[1] + 10), (35, bucket[1] - 8), colour=SILVER, width=3)
    for x, y in ((-25, -15), elbow, bucket):
        _oval(c, x, y, 3, 3, STEEL)
    _poly(c, STEEL, bucket, (51, -1 + lift), (39, 3 + lift), (28, -4 + lift),
          (41, -6 + lift), edge=INK)
    if active:
        _light(c, -37, -49, GOLD)


def _foundry(c, stage, active, t):
    _box(c, -55, -7, 84, 26, 5, (STEEL, INK, STEEL))
    for x, y in [(-18, -22), (-38, -17)]:
        _drum(c, x, y, 9, 34, SILVER)
        _drum(c, x, y - 31, 9, 7, ORANGE, None)
        _drum(c, x, y - 38, 9, 6)
        _oval(c, x, y - 44, 6, 2, INK)
        if active:
            for i in range(3):
                f = (t * .3 + i / 3 + x) % 1
                _paint(c, WHITE, .42 * (1 - f))
                c.arc(x + 18 * f, y - 47 - 16 * f, 2 + 5 * f, 0, tau)
                c.fill()
    _drum(c, 30, -7, 17, 29, ORANGE)
    _drum(c, 30, -32, 18, 6, STEEL)
    _drum(c, 30, -39, 13, 9)
    _pipe(c, (28, -49), (27, -58), (4, -53), (4, -25), colour=SILVER)
    _box(c, -50, -8, 62, 23, 23)
    for x in range(-35, -1, 8):
        _line(c, STEEL, 3, (x, -32 + (x + 35) / 4), (x + 13, -39 + (x + 35) / 4))
    _box(c, -46, -6, 26, 3, 16, (SILVER, INK, STEEL))
    for x in range(-42, -20, 5):
        y = (x + 42) / 4
        _line(c, ORANGE if active else STEEL, 3, (x, -18 + y), (x, -10 + y))
    _pipe(c, (2, -16), (2, 0), (38, 9), (38, -22), width=3)
    if active:
        _light(c, -33, -11, ORANGE)
        _light(c, 6, -12, ICE)


def _pump(c, stage, active, t):
    _box(c, -61, -4, 83, 38, 5, (STEEL, INK, STEEL))
    for x, y in ((18, -16), (35, 0), (3, 4)):
        _drum(c, x, y, 16, 35, 0x4BB8CD if active else STEEL)
        _drum(c, x, y - 1, 16, 7, CREAM, None)
        _drum(c, x, y - 29, 16, 8)
        _drum(c, x, y - 36, 8, 5, STEEL, SILVER)
        for dx in (-11, 0, 11):
            _line(c, WHITE, 1, (x + dx, y - 24), (x + dx, y - 4))
    _pipe(c, (-33, -29), (-33, -57), (3, -48), (3, -37), width=5)
    _box(c, -56, -6, 29, 15, 27)
    _oval(c, -42, -17, 10, 10, STEEL)
    _oval(c, -42, -17, 8, 8, INK)
    for i in range(4):
        a = i * tau / 4 + (t if active else 0)
        _line(c, ICE if active else SILVER, 2, (-42, -17), (-42 + 6 * sin(a), -17 + 6 * cos(a)))
    _pipe(c, (-20, -14), (-20, 4), (4, 11), (4, -7), colour=SILVER)
    _light(c, -52, -28, ICE if active else RED)


def _relay(c, stage, active, t):
    _box(c, -36, -3, 48, 26, 6, (SILVER, STEEL, INK))
    for side in [-1, 1]:
        _line(c, INK, 5, (side * 20, -7), (side * 4, -68))
        _line(c, CREAM, 2.5, (side * 20 - 1, -7), (side * 4 - 1, -68))
        _line(c, STEEL, 3, (side * 18, -9), (-side * 13, -29),
              (side * 9, -46), (-side * 4, -62))
    for y, w in [(-60, 29), (-43, 40)]:
        _pipe(c, (-w, y), (w, y), colour=ORANGE, width=3)
        for x in [-w + 3, w - 3]:
            _line(c, INK, 3, (x, y), (x, y + 11))
            for dy in (4, 7, 10):
                _line(c, SILVER, 2, (x - 3, y + dy), (x + 3, y + dy))
    _line(c, INK, 2, (0, -61), (0, -74))
    _box(c, -37, 3, 21, 9, 20)
    _box(c, 8, 9, 25, 10, 15, (GOLD, ORANGE, STEEL))
    for x in range(12, 32, 4):
        _line(c, INK, 2, (x, -2 + (x - 12) / 4), (x, 6 + (x - 12) / 4))
    _light(c, -28, -9, ICE if active else RED)
    if active or sin(4 * t) > 0:
        _light(c, 0, -73, ICE if active else RED)
    if not active:
        _line(c, INK, 4, (37, -31), (46, -21), (43, -11))
        for i in range(5):
            f = (t * 2 + i * .2) % 1
            _line(c, GOLD, 1.6, (45, -11), (45 + 15 * f, -11 + (i - 2) * 6 * f))


def _solar(c, stage, active, t):
    for x, y in [(-22, -25), (-59, -1)]:
        for i in range(3):
            a, b = x + i * 28, y + i * 6
            _line(c, INK, 4, (a + 4, b + 2), (a + 15, b + 4))
            _pipe(c, (a + 9, b + 2), (a + 9, b - 10), colour=SILVER)
            _poly(c, 0x1B375C, (a, b - 9), (a + 26, b - 3), (a + 32, b - 30), (a + 6, b - 36))
            _line(c, STEEL, 3, (a, b - 8), (a + 26, b - 2))
            for j in range(5):
                _line(c, SILVER, .7, (a + 6.5 * j, b - 9 + 1.5 * j), (a + 6 + 6.5 * j, b - 36 + 1.5 * j))
                _line(c, 0x6F9CC2, .7, (a + 1.5 * j, b - 9 - 6.75 * j), (a + 26 + 1.5 * j, b - 3 - 6.75 * j))
            _line(c, WHITE, 1.4, (a + 6, b - 36), (a + 32, b - 30))
    _box(c, 35, 7, 18, 10, 14)
    if active:
        _light(c, 40, 0, ICE)


def _hab(c, stage, active, t):
    if stage:
        _drum(c, 0, 1, 52, 6, STEEL, SILVER)
        _oval(c, 0, -5, 45, 15, CREAM)
        for i in range(8):
            a = tau * i / 8
            _line(c, SILVER, 1.5, (0, -5), (45 * cos(a), -5 + 15 * sin(a)))
        _oval(c, 0, -5, 15, 5, STEEL)
    else:
        c.set_dash([5, 4])
        _oval(c, 0, 0, 50, 17, 0xAE6544, WHITE)
        c.set_dash([])
    for x, y in [(-43, -10), (43, -10), (-43, 11), (43, 11)]:
        _drum(c, x, y, 3, 10, ORANGE)
    if stage < 2:
        return
    lit = stage == 4 and active
    if stage == 4:
        _pipe(c, (-40, 0), (-40, -62), colour=SILVER, width=2)
        _line(c, INK, 2, (-49, -52), (-31, -55))
        if lit:
            _light(c, -40, -63, ICE)
    _drum(c, 0, -3, 43, 26, CREAM, STEEL)
    _drum(c, 0, -14, 44, 9, STEEL, None)
    for x in range(-36, 37, 9):
        y = -3 - x * x / 200
        _line(c, ICE if lit else INK, 4, (x - 2, y), (x + 2, y))
    _drum(c, 0, -22, 44, 7, CREAM, INK)
    if stage == 2:
        _oval(c, 0, -29, 40, 14, STEEL)
        _oval(c, 0, -26, 38, 11, INK)
    if stage >= 3:
        c.move_to(-44, -29)
        c.curve_to(-40, -76, 40, -76, 44, -29)
        c.curve_to(44, -8, -44, -8, -44, -29)
        _fill(c, WHITE, INK)
        c.move_to(-3, -64)
        c.curve_to(23, -59, 33, -36, 20, -16)
        c.curve_to(34, -18, 44, -23, 44, -29)
        c.curve_to(42, -50, 24, -65, -3, -64)
        _fill(c, SILVER, None)
        for x in [-34, 0, 34]:
            c.move_to(0, -62)
            c.curve_to(.75 * x, -55, x, -34, x, -14 - x * x / 200)
            _line(c, STEEL, 1)
        _drum(c, 0, -60, 12, 4, ORANGE)
        _oval(c, 0, -64, 7, 2.4, ICE if lit else STEEL)
    _box(c, -27, 17, 22, 10, 18)
    _box(c, -24, 18, 14, 2, 14, (STEEL, INK, INK))
    _line(c, ICE if lit else GOLD, 2, (-21, 8), (-14, 10))
    if lit:
        _light(c, -17, 9, ICE)


def _survey(c):
    corners = [(-60, -4), (-20, -24), (60, -4), (20, 16)]
    c.set_dash([5, 4])
    _poly(c, 0xAE6544, *corners, edge=WHITE)
    c.set_dash([])
    for x, y in corners:
        _drum(c, x, y, 3, 10, ORANGE)


def _garden(c, stage, active, t):
    _box(c, -60, -4, 80, 40, 5, (STEEL, INK, SILVER))
    lit = stage == 3 and active
    if stage >= 2:
        _poly(c, 0x175463, (-56, -9), (-56, -38), (20, -19), (20, 10))
        _poly(c, 0x24798B, (20, 10), (20, -19), (38, -48), (56, -37), (56, -8))
        # Two inclined growing racks sit behind a shared sheet of glazing.
        for y in (-24, -10):
            _line(c, SILVER, 3, (-56, y), (20, y + 19))
            _line(c, INK, 1, (-56, y - 2), (20, y + 17))
            if stage == 3:
                for i in range(8):
                    x, base = -51 + 9.5 * i, y - 1 + 9.5 * i / 4
                    _line(c, 0x98DC37 if lit else 0x679F49, 2, (x, base - 1), (x, base - 6))
                    _oval(c, x, base - 8, 1.7, 3, 0x90D32A if lit else 0x629533, None)
                    for side in (-1, 1):
                        _line(c, 0xDFFF65 if lit else 0x92C350, 3,
                              (x, base - 4), (x + side * 2.4, base - 7 + side))
        _paint(c, 0x78FFEE, .16)
        c.move_to(-56, -38)
        c.rel_line_to(76, 19)
        c.rel_line_to(0, 29)
        c.rel_line_to(-76, -19)
        c.fill()
        _paint(c, WHITE, .29)
        for x, y in [(-51, -36), (-13, -27)]:
            c.move_to(x, y)
            c.rel_line_to(-5, 17)
            c.rel_line_to(0, 10)
            c.rel_line_to(9, -26)
        c.fill()
        _poly(c, 0x277888, (-38, -67), (-20, -56), (56, -37), (38, -48))
        _poly(c, 0x56CCC8 if lit else 0x589CA6, (-56, -38), (-38, -67), (38, -48), (20, -19))
        for x in (-29, 9):
            y = -67 + (x + 38) / 4
            _line(c, 0xA2F3EB, 4, (x, y + 3), (x - 15, y + 26))
    # Glasshouse ribs remain visible during assembly.
    for i in range(5):
        x, y = -56 + i * 19, -9 + i * 4.75
        _pipe(c, (x, y), (x, y - 29), (x + 18, y - 58), colour=CREAM, width=2)
    _pipe(c, (-38, -67), (38, -48), (56, -37), (56, -8), colour=SILVER, width=2)
    _pipe(c, (-56, -38), (20, -19), colour=CREAM, width=2)
    if stage >= 2:
        for y in (-29, -26, -23):
            _line(c, INK, 1.6, (33, y + 2), (43, y - 3))
        _box(c, 30, 7, 10, 19, 22)
        _poly(c, INK, (41, 8), (41, -10), (55, -17), (55, 1))
        _line(c, SILVER, 1, (48, 4), (48, -13))
        if lit:
            _light(c, 48, -10, ICE)
            _light(c, -56 + (t % 4) * 19, -38 + (t % 4) * 4.75, ICE)


def _still(c, stage, active, t):
    _box(c, -60, -4, 80, 40, 5, (STEEL, INK, SILVER))
    lit = stage == 3 and active
    for x, y in [(31, -8), (13, 4)]:
        _drum(c, x, y, 14, 4, STEEL, INK)
        if stage >= 2:
            _drum(c, x, y - 4, 13, 26, 0x3087DC if lit else 0x3F6590)
            _drum(c, x, y - 21, 13, 3, SILVER, None)
            _drum(c, x, y - 29, 14, 4, SILVER)
            _drum(c, x, y - 33, 5, 3, STEEL, SILVER)
    if stage == 1:
        _pipe(c, (-52, -11), (-52, -59), (-10, -48), (-10, 0), colour=SILVER)
        _line(c, STEEL, 2, (-52, -11), (-10, -48))
        _line(c, STEEL, 2, (-52, -59), (-10, 0))
        return
    _pipe(c, (-21, -52), (-21, -65), (31, -52), (31, -43), colour=SILVER, width=6)
    _box(c, -52, -11, 42, 14, 48, (WHITE, STEEL, SILVER))
    # The condenser pipe doubles back across its cooling fins.
    for x in range(-49, -11, 4):
        y = -54 + (x + 49) / 4
        _line(c, INK, 2, (x, y), (x, y + 38))
    coil = []
    for i in range(5):
        y = -53 + i * 8
        row = [(-46, y), (-16, y + 7.5)]
        coil.extend(row[::-1] if i % 2 else row)
    _pipe(c, *coil, colour=SILVER, width=4)
    if stage == 3:
        _pipe(c, coil[-1], (-16, -2), (14, 6), (14, -9), colour=GOLD)
        _oval(c, -8, 0, 7, 7, WHITE)
        _line(c, RED, 2, (-8, 0), (-5 if lit else -12, -3))
        if lit:
            _light(c, 14, -10, ICE)
            for i in range(5):
                f = t % 1 if i % 2 == 0 else 1 - t % 1
                _light(c, -46 + f * 30, -53 + i * 8 + f * 7.5, ICE)


_SITES = {"Mine": _mine, "Foundry": _foundry, "Pump": _pump,
          "Relay": _relay, "Solar": _solar, "Hab": _hab,
          "Garden": _garden, "Still": _still}


def draw_site(cr, site, stage, active, t):
    """Draw one site at the origin. Only replay time drives moving details."""
    cr.save()
    cr.new_path()
    cr.set_dash([])
    cr.set_line_join(cairo.LINE_JOIN_ROUND)
    cr.set_line_cap(cairo.LINE_CAP_ROUND)
    if site in ("Garden", "Still") and not stage:
        _survey(cr)
        cr.restore()
        return
    if site != "Hab" or stage:
        _paint(cr, 0x3A1D27, .42)
        cr.move_to(-51, 4)
        cr.line_to(-23, -19)
        cr.line_to(42, -16)
        cr.line_to(77, 8)
        cr.line_to(29, 25)
        cr.close_path()
        cr.fill()
    _SITES[site](cr, stage, active, t)
    cr.restore()
