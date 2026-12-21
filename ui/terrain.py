"""Static relief for the 960 by 560 settlement view, painted once per map."""

from math import cos, sin, tau
from random import Random

import cairo


def _colour(hex_rgb):
    return tuple(channel / 255 for channel in bytes.fromhex(hex_rgb))


def _gradient(start, end, *colours):
    g = cairo.LinearGradient(*start, *end)
    for i, ink in enumerate(colours):
        g.add_color_stop_rgb(i / (len(colours) - 1), *_colour(ink))
    return g


def _between(p, q, fraction):
    return tuple(a + (b - a) * fraction for a, b in zip(p, q))


def draw_terrain(cr):
    rng = Random(1701)

    def fill(points, ink, opacity=1):
        cr.move_to(*points[0])
        for p in points[1:]:
            cr.line_to(*p)
        if isinstance(ink, str):
            cr.set_source_rgba(*_colour(ink), opacity)
        else:
            cr.set_source(ink)
        cr.fill()

    def ring(x, y, r, n, variance):
        points = []
        for i in range(n):
            a = tau * i / n
            length = r * rng.uniform(1 - variance, 1 + variance)
            points.append((x + length * cos(a), y + .54 * length * sin(a)))
        return points

    def crater(x, y, r):
        # A broad apron, sunlit lip, inner wall and a drift of sand on the floor.
        rim = ring(x, y, r, 37, .07)

        def contour(scale, dy=0):
            return [(x + (a-x)*scale, y + (b-y)*scale + dy*r) for a, b in rim]

        for scale in (1.35, 1.18, 1.1):
            fill(contour(scale, .06), "833c2d", .13)
        fill(rim, _gradient((x-r*.4, y-r*.4), (x+r*.3, y+r*.4),
                            "fcb36b", "dc7545", "9b432c"))
        fill(contour(.84, -.015), _gradient((x-r*.21, y-r*.4), (x+r*.2, y+r*.42),
                                            "662f29", "b65430", "f8a961"))
        fill(contour(.66, .06), "ac522f", .77)
        fill(contour(.59, .085), "cc6c3f", .7)
        for i, (a, b) in enumerate(rim):
            fill([(a, b), rim[i-1], (x + (a-x)*rng.uniform(1, 1.5), y + (b-y)*1.35)],
                 rng.choice(["732524", "ffd990"]), rng.uniform(0, .17))

    def rock(x, y, radius, height):
        """Extrude a broken crown into faceted, horizontally bedded rock."""
        n = 21 if radius > 28 else 7
        crown = ring(x, y-height, radius, n, .25)
        base = [(a + .23*(a-x), b + height + .18*(b-y+height)) for a, b in crown]
        shadow = [(a + height*1.58, b + height*1.54) for a, b in crown]
        fill(shadow[-n//4:] + shadow[:n//2] + base[n//2:], "57232b", .3)
        fill(base, "863a2b")
        tones = ("78342c", "98422c", "b65330", "d8743c", "ec9551")
        bands = [(.07, .26, "461e28"), (.47, .55, "ffb161"),
                 (.62, .74, "592535"), (.89, 1, "ed7d42")]
        for i, (a, b) in enumerate(crown):
            c, d = crown[i-1]
            # Only the slopes facing the viewer are exposed.
            if (a-c)*(base[i][1]-b) > (b-d)*(base[i][0]-a):
                continue
            light = (b-d) / max(1, abs(c-a) + abs(d-b)) + rng.uniform(-.25, .25)
            fill([(c, d), (a, b), base[i], base[i-1]],
                 tones[max(0, min(4, int(2 + 4*light)))])
            if radius > 28:
                for start, end, tint in bands:
                    fill([_between(crown[j], base[j], h) for j, h in
                          [(i-1, start), (i, start), (i, end), (i-1, end)]], tint, .32)
        fill(crown, _gradient((x, y-height-radius*.5), (x, y-height+radius*.5),
                              "b85736", "ee9857"))
        if radius > 28:
            fill(ring(x, y-height, radius*.7, n, .25), "962f20", .21)
            for i, point in enumerate(crown):
                fill([point, crown[i-1], _between(point, (x, y-height), .2)],
                     rng.choice(["ffcc87", "803831"]), .26)

    cr.save()
    cr.set_source(_gradient((240, 0), (570, 580), "ef965a", "d67645", "bd5535"))
    cr.paint()

    # Wind-swept sand sheets and thinner, nearly parallel ripples.
    for _ in range(1100):
        x, y = rng.uniform(-100, 1000), rng.uniform(0, 590)
        length = 4 + 170 * rng.random()**4
        height = length * rng.uniform(.02, .23)
        fill([(x-length, y+length*.24), (x, y-height*.5),
              (x+length, y-length*.19), (x+length*.39, y+height-length*.1)],
             rng.choice(["ffe3a1", "872820"]), rng.uniform(.012, .065))

    for pit in [(352, 67, 55), (416, 33, 16), (66, 303, 32), (82, 265, 10),
                (770, 393, 20), (497, 542, 42)]:
        crater(*pit)

    rocks = [(-12, 57, 106, 63), (139, 12, 92, 35), (7, 104, 48, 35),
             (837, 20, 82, 42), (955, 68, 105, 55), (984, 310, 75, 60),
             (-38, 459, 108, 64), (20, 558, 139, 80), (168, 601, 99, 55),
             (957, 486, 111, 73), (882, 529, 97, 63), (813, 595, 145, 69)]
    for x, y in [(211, 58), (24, 139), (51, 247), (306, 98), (540, 52),
                 (842, 77), (884, 337), (119, 349), (360, 481), (733, 497),
                 (790, 368), (942, 197), (108, 440), (573, 343)]:
        for _ in range(18):
            r = 1 + rng.random()**4 * 14
            rocks.append((rng.gauss(x, 23), rng.gauss(y, 11), r, r*rng.uniform(.32, 1)))
    for rock_data in sorted(rocks, key=lambda stone: stone[1]):
        rock(*rock_data)

    for _ in range(16500):
        x, y = rng.random()*960, rng.random()*560
        cr.rectangle(x, y, rng.uniform(.5, 2.1), .85)
        cr.set_source_rgba(*rng.choice([(1, .87, .5), (.23, .07, .05)]), .13)
        cr.fill()
    cr.restore()
