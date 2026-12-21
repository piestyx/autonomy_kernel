"""Kestrel Basin. Project the kernel's radial roads onto the terrain."""
from math import sin, tau, hypot
import cairo

from paint import BLACK, WHITE, GOLD, RED, BLUE, MINT, rect, line, dot, ink, label
from terrain import draw_terrain
from structures import draw_site

SITES = {"Mine": (140, 165), "Solar": (640, 108), "Foundry": (425, 295),
         "Hab": (812, 207), "Pump": (236, 410), "Relay": (615, 423)}
COLOURS = {"Ada": GOLD, "Dex": BLUE, "Kit": MINT, "Sol": 0xE7ACFF}
# Slightly different lanes make passing workers readable.
LANES = {"Ada": (15, 6), "Dex": (-22, 1), "Kit": (-17, 23), "Sol": (30, -9)}


def dock(site):
    x, y = SITES[site]
    return x, y + 26


def lerp(a, b, f):
    return tuple(x + (y-x)*f for x, y in zip(a, b))


def position(frame, name, lengths):
    r = frame.units[name]
    f = r.offset / lengths.get(r.road, 1)
    x, y = lerp(dock("Foundry"), dock(r.road), f)
    dx, dy = LANES[name]
    return x + dx, y + dy


def robot(c, x, y, name, unit, direction, stride, selected):
    colour = COLOURS[name] if unit.online else RED
    shell, shadow = 0xFFF9DA, 0x9AA2A2
    c.save()
    c.translate(x, y)
    c.set_line_cap(cairo.LINE_CAP_ROUND)
    line(c, BLACK, 9, (-2, -1), (16, 3), alpha=.35)
    if selected:
        ink(c, colour)
        c.save()
        c.scale(1, .46)
        c.arc(0, 0, 19, 0, tau)
        c.restore()
        c.set_line_width(2)
        c.stroke()
    c.scale(direction, 1)
    for side in (-1, 1):
        q = side * stride
        foot = (side*3 + q*5, -2 - max(q*3, 0))
        knee = (side*3+3+q*3, -8)
        line(c, BLACK, 6, (side*3, -14), knee, foot)
        line(c, shadow, 3, (side*3, -14), knee, foot)
        line(c, BLACK, 4, foot, (foot[0]+3, foot[1]))
    c.translate(0, -abs(stride))
    rect(c, -10, -25, 7, 13, BLACK, 2)
    rect(c, -7, -26, 14, 15, BLACK, 4)
    rect(c, -5, -25, 10, 11, shell, 2)
    rect(c, -5, -18, 10, 4, colour)
    rect(c, -8, -36, 17, 13, BLACK, 4)
    rect(c, -6, -35, 14, 10, shell, 3)
    rect(c, -3, -32, 12, 6, BLACK, 2)
    rect(c, 1, -31, 6, 2, 0x73FDFF if unit.online else RED, 1)
    if unit.load != "Empty":
        cargo = {"Battery": GOLD, "Fuse": 0xE7ACFF, "Ore": 0xC4743B, "Panel": MINT}[unit.load]
        rect(c, 5, -22, 14, 13, BLACK, 2)
        rect(c, 6, -21, 12, 10, cargo, 1)
        if unit.load == "Battery":
            line(c, BLACK, 1.5, (13, -20), (10, -16), (14, -16), (11, -12))
        else:
            rect(c, 10, -21, 2, 10, BLACK, alpha=.5)
        hand = (8, -13)
    else:
        hand = (-5-6*stride, -12)
    line(c, BLACK, 6, (-5, -22), (-6, -15), hand)
    line(c, shell, 3, (-5, -22), (-6, -15), hand)
    dot(c, -5, -22, 3, colour)
    c.restore()
    rect(c, x-18, y+7, 36, 16, colour if selected else BLACK, 5, .96)
    label(c, x, y+19, name, 12, BLACK if selected else colour, True, "centre")


def cable(c, f, t):
    path = (SITES["Solar"], (558, 188), (564, 329), SITES["Relay"], (435, 407), SITES["Pump"])
    line(c, 0x793F2F, 7, *path)
    line(c, 0x332634, 4, *path)
    c.save()
    c.set_dash([7, 6], -t*6)
    line(c, RED if f.broken else 0x8DFFED, 2, *path)
    c.restore()
    for x, y in path[1:-1]:
        dot(c, x, y, 4, BLACK)
        dot(c, x, y, 2, RED if f.broken else WHITE)


def track(c, a, b, length):
    x, y = a
    length_px = hypot(x-b[0], y-b[1])
    u, v = (y-b[1])/length_px, (b[0]-x)/length_px
    line(c, 0x6B392E, 19, a, b, alpha=.20)
    line(c, 0xF3B171, 16, a, b, alpha=.36)
    c.save()
    for side in (6, -6):
        c.set_dash([2, 2])
        line(c, 0x673224, 4, (x+u*side, y+v*side), (b[0]+u*side, b[1]+v*side), alpha=.45)
    c.restore()
    for n in range(1, length):
        dx, dy = lerp(a, b, n/length)
        dot(c, dx, dy, 1.6, WHITE, .6)


def plaque(c, site, text, colour=WHITE):
    x, y = SITES[site]
    y -= 89
    w = 18 + len(text)*7.5
    rect(c, x-w/2, y-12, w, 23, BLACK, 5, .85)
    label(c, x, y+4, text, 12, colour, True, "centre", True)


class Basin:
    def __init__(self):
        self.terrain = cairo.ImageSurface(cairo.FORMAT_RGB24, 960, 560)
        draw_terrain(cairo.Context(self.terrain))

    def draw(self, c, player):
        c.save()
        c.rectangle(0, 0, 960, 560)
        c.clip()
        c.set_source_surface(self.terrain)
        c.paint()
        f, t = player.now, player.time
        m = player.mission
        prev = player.frames[max(0, f.t-1)]
        fraction = t - f.t + 1
        for site, length in m.lengths.items():
            track(c, dock("Foundry"), dock(site), length)
        cable(c, f, t)
        if f.stage >= 3:
            line(c, BLACK, 4, SITES["Solar"], (725, 145), SITES["Hab"])
            if f.stage == 4:
                line(c, MINT, 2, SITES["Solar"], (725, 145), SITES["Hab"])
        # Highlight the currently assigned route, including any return via the hub.
        unit = f.units[player.selected]
        if unit.job.startswith("To "):
            goal = unit.job.split()[1]
            start = lerp(dock("Foundry"), dock(unit.road), unit.offset / m.lengths.get(unit.road, 1))
            turns = [] if unit.road in ("Foundry", goal) else [dock("Foundry")]
            path = [start, *turns, dock(goal)]
            line(c, BLACK, 5, *path, alpha=.7)
            c.save()
            c.set_dash([8, 5], -t*10)
            line(c, COLOURS[player.selected], 3, *path)
            c.restore()
        for site, (x, y) in SITES.items():
            c.save()
            c.translate(x, y)
            stage = {"Hab": f.stage, "Mine": 4*(m.ore-f.ore)//m.ore}.get(site, 4)
            active = {"Pump": not f.purge, "Relay": not f.broken,
                      "Mine": f.units["Dex"].job == "Excavate", "Foundry": f.feed > 0}.get(site, True)
            draw_site(c, site, stage, active, t)
            if f.cell == site:
                rect(c, 35, 5, 30, 17, BLACK, 3)
                rect(c, 37, 7, 26*f.charge/20, 13, GOLD, 1)
                label(c, 50, 18, "B1", 11, BLACK if f.charge > 14 else WHITE, True, "centre")
            c.restore()
        plaque(c, "Mine", f"MINE  {f.ore} ORE")
        plaque(c, "Solar", f"SOLAR  {f.bank} PWR")
        plaque(c, "Hab", ["HAB  SURVEY", "HAB  PAD", "HAB  WALLS",
                          "HAB  SEALED", "HAB  ONLINE"][f.stage], MINT if f.opened != "-" else WHITE)
        plaque(c, "Foundry", f"KILN  {f.kiln}/3" if f.feed else f"FOUNDRY  {f.panels} PANEL" + ("S" if f.panels != 1 else ""))
        plaque(c, "Relay", f"FAULT  {f.repair}m WORK" if f.broken else "RELAY  LIVE",
               RED if f.broken else WHITE)
        plaque(c, "Pump", f"PUMP  {f.power.upper()}", RED if f.purge else BLUE)
        points = {}
        for name, unit in f.units.items():
            a, b = (position(s, name, m.lengths) for s in (prev, f))
            x, y = lerp(a, b, fraction)
            stride = sin(t*tau*1.5) if a != b else 0
            robot(c, x, y, name, unit, -1 if b[0] < a[0] else 1, stride, name == player.selected)
            points[name] = x, y
            if unit.job in ("Build", "Repair"):
                for k in range(6):
                    q = (t*3 + k*.17) % 1
                    dx = 21*q*sin(13*k)
                    dot(c, x+15+dx, y-14-32*q*(1-q), 1.8*(1-q), GOLD if k%2 else WHITE)
        if player.compare:
            other = "Earth" if player.branch == "Local" else "Local"
            frames = m.frames[other]
            alt = frames[f.t]
            a, b = (position(s, "Ada", m.lengths) for s in (frames[prev.t], alt))
            x, y = lerp(a, b, fraction)
            if hypot(x-points["Ada"][0], y-points["Ada"][1]) > 40 or alt.cell != f.cell:
                colour = BLUE if other == "Earth" else MINT
                rect(c, x-43, y-71, 86, 21, BLACK, 6, .9)
                label(c, x, y-56, other+" · B1", 13, colour, True, "centre")
                line(c, colour, 2, (x, y-50), (x, y-21))
                dot(c, x, y-18, 7, BLACK)
                dot(c, x, y-18, 4, colour)
        c.restore()
        return points
