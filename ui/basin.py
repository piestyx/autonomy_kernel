"""Kestrel Basin. Project the kernel's radial roads onto the terrain."""
from math import sin, tau, hypot
import cairo

from paint import BLACK, WHITE, GOLD, RED, BLUE, MINT, rect, line, dot, ink, label
from terrain import draw_terrain
from structures import draw_site

PROJECTS = {"Garden": (350, 120), "Still": (820, 405)}
SITES = {"Mine": (140, 165), "Solar": (640, 108), "Foundry": (425, 295),
         "Hab": (812, 207), "Pump": (236, 410), "Relay": (615, 423), **PROJECTS}
COLOURS = {"Ada": GOLD, "Dex": BLUE, "Kit": MINT, "Sol": 0xE7ACFF}
CARGO = {"Battery": GOLD, "Fuse": 0xE7ACFF, "Ore": 0xC4743B, "Panel": MINT,
         "Food": 0xB0E875, "Salvage": 0xFFDF60}
# Slightly different lanes make passing workers readable.
LANES = {"Ada": (15, 6), "Dex": (-22, 1), "Kit": (-17, 23), "Sol": (30, -9)}
# Three workers can now share the same construction dock.
SHIFT_LANES = {"Ada": (12, 6), "Dex": (-52, 1), "Kit": (-26, 23), "Sol": (51, -9)}


def dock(site):
    x, y = SITES[site]
    return x, y + 26


def lerp(a, b, f):
    return tuple(x + (y-x)*f for x, y in zip(a, b))


def legs(site, length):
    """Bend the Still road around the relay without changing its travel time."""
    a, b = dock("Foundry"), dock(site)
    if site == "Still":
        bend = (659, 299)
        return [(a, bend, length//2), (bend, b, length-length//2)]
    return [(a, b, length)]


def route(site, offset, lengths):
    """Return all waypoints from the hub up to this recorded road offset."""
    points = [dock("Foundry")]
    for a, b, steps in legs(site, lengths.get(site, 0)):
        if offset <= 0:
            break
        points.append(lerp(a, b, min(offset, steps)/steps))
        offset -= steps
    return points


def position(frame, name, lengths):
    r = frame.units[name]
    x, y = route(r.road, r.offset, lengths)[-1]
    dx, dy = (SHIFT_LANES if "Garden" in lengths else LANES)[name]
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
        rect(c, 5, -22, 14, 13, BLACK, 2)
        rect(c, 6, -21, 12, 10, CARGO[unit.load], 1)
        if unit.load == "Battery":
            line(c, BLACK, 1.5, (13, -20), (10, -16), (14, -16), (11, -12))
        elif unit.load == "Salvage":
            for dx in (0, 6):
                line(c, BLACK, 2.5, (6+dx, -12), (12+dx, -20))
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
    for n in range(1 if a == dock("Foundry") else 0, length):
        dx, dy = lerp(a, b, n/length)
        dot(c, dx, dy, 1.6, WHITE, .6)


def plaque(c, site, text, colour=WHITE, dx=0, dy=0, detail=""):
    x, y = SITES[site]
    x += dx
    y += dy-89
    w = 18 + max(len(text), len(detail))*7.5
    h = 38 if detail else 23
    rect(c, x-w/2, y-h//2-1, w, h, BLACK, 5, .85)
    label(c, x, y-4 if detail else y+4, text, 12, colour, True, "centre", True)
    if detail:
        label(c, x, y+11, detail, 11, GOLD, True, "centre", True)


def project_plaque(c, site, project):
    status = ("SURVEY", "FRAME", "BUILT", "RUNNING" if project.active else "IDLE")[project.stage]
    detail = ""
    if project.stock:
        detail = f"{project.stock} PANEL" + ("S" if project.stock != 1 else "")
    if project.weld:
        detail += f"  WELD {project.weld}/6"
    plaque(c, site, f"{site.upper()}  {status}", MINT if project.active else WHITE,
           dx=42 if site == "Still" else 0, detail=detail)


def compare_ada(c, x, y, other, colour, workers):
    """Keep the other carrier visible even when the two positions coincide."""
    # Prefer the nearest space beside the road that leaves the crew and plaques legible.
    def clear(cx, cy):
        return (52 <= cx <= 908 and 16 <= cy <= 477
                and all(abs(cx-u) > 68 or not v-48 < cy < v+35 for u, v in workers.values())
                and all(abs(cx-u) > 127 or not v-120 < cy < v+28 for u, v in SITES.values()))

    choices = ((x+dx, y+dy) for dy in (20, -24, 49, -56) for dx in (74, -74, 106, -106))
    cx, cy = next((p for p in choices if clear(*p)), (x+74, y+20))
    side = 1 if cx > x else -1
    line(c, colour, 2, (cx-47*side, cy), (x+14*side, y))
    rect(c, cx-47, cy-11, 94, 21, BLACK, 6, .9)
    label(c, cx, cy+4, other+" · Ada", 13, colour, True, "centre")
    c.save()
    c.translate(x, y)
    c.scale(1, .5)
    c.new_path()
    c.arc(0, 0, 14, 0, tau)
    ink(c, colour)
    c.set_line_width(3)
    c.stroke()
    c.restore()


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
        colony = player.settings.colony
        frozen = colony and f.frozen
        prev = player.frames[max(0, f.t-1)]
        fraction = t - f.t + 1
        for site, length in m.lengths.items():
            if colony or site not in PROJECTS:
                for a, b, steps in legs(site, length):
                    track(c, a, b, steps)
        cable(c, f, t)
        if f.stage >= 3:
            line(c, BLACK, 4, SITES["Solar"], (725, 145), SITES["Hab"])
            if f.stage == 4:
                line(c, MINT, 2, SITES["Solar"], (725, 145), SITES["Hab"])
        # Highlight the currently assigned route, including any return via the hub.
        unit = f.units[player.selected]
        if unit.job.startswith("To "):
            goal = unit.job.split()[1]
            origin = route(unit.road, unit.offset, m.lengths)
            target = route(goal, m.lengths.get(goal, 0), m.lengths)
            if unit.road == goal:
                path = [origin[-1], *target[len(origin)-1:]]
            else:
                path = [*reversed(origin), *target[1:]]
            line(c, BLACK, 5, *path, alpha=.7)
            c.save()
            c.set_dash([8, 5], -t*10)
            line(c, COLOURS[player.selected], 3, *path)
            c.restore()
        stages = {"Hab": f.stage, "Mine": 4*(m.ore-f.ore)//m.ore}
        running = {"Pump": not (f.purge or frozen), "Relay": not f.broken,
                   "Mine": f.units["Dex"].job == "Excavate", "Foundry": f.feed > 0}
        projects = {"Garden": f.garden, "Still": f.still} if colony else {}
        for site, project in projects.items():
            stages[site], running[site] = project.stage, project.active
        for site, (x, y) in SITES.items():
            if not colony and site in PROJECTS:
                continue
            c.save()
            c.translate(x, y)
            draw_site(c, site, stages.get(site, 4), running.get(site, True), t)
            if site in projects:
                # The same banded mint cargo that Ada carries, awaiting a weld.
                for n in range(projects[site].stock):
                    rect(c, -57, 5-8*n, 20, 10, BLACK, 2)
                    rect(c, -56, 6-8*n, 18, 8, MINT, 1)
                    rect(c, -48, 6-8*n, 2, 8, BLACK, alpha=.5)
            if f.cell == site:
                rect(c, 35, 5, 30, 17, BLACK, 3)
                rect(c, 37, 7, 26*f.charge/20, 13, GOLD, 1)
                label(c, 50, 18, "B1", 11, BLACK if f.charge > 14 else WHITE, True, "centre")
            c.restore()
        plaque(c, "Mine", f"MINE  {f.ore} ORE")
        plaque(c, "Solar", f"SOLAR  {f.bank} PWR")
        plaque(c, "Hab", ["HAB  SURVEY", "HAB  PAD", "HAB  WALLS",
                          "HAB  SEALED", "HAB  ONLINE"][f.stage], MINT if f.opened != "-" else WHITE)
        for site, project in projects.items():
            project_plaque(c, site, project)
        foundry = f"KILN  {f.kiln}/3" if f.feed else f"FOUNDRY  {f.panels} PANEL" + ("S" if f.panels != 1 else "")
        plaque(c, "Foundry", foundry, dx=70 if colony else 0)
        plaque(c, "Relay", f"FAULT  {f.repair}m WORK" if f.broken else "RELAY  LIVE",
               RED if f.broken else WHITE, dx=-29 if colony else 0, dy=126 if colony else 0)
        plaque(c, "Pump", "PUMP  FROZEN" if frozen else f"PUMP  {f.power.upper()}",
               RED if f.purge or frozen else BLUE)
        points = {}
        for name, unit in f.units.items():
            a, b = (position(s, name, m.lengths) for s in (prev, f))
            x, y = lerp(a, b, fraction)
            stride = sin(t*tau*1.5) if a != b else 0
            robot(c, x, y, name, unit, -1 if b[0] < a[0] else 1, stride, name == player.selected)
            points[name] = x, y
            if unit.job in ("Build", "Repair", "Weld Garden", "Weld Still"):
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
            colour = BLUE if other == "Earth" else MINT
            if colony:
                compare_ada(c, x, y, other, colour, points)
            elif hypot(x-points["Ada"][0], y-points["Ada"][1]) > 40 or alt.cell != f.cell:
                rect(c, x-43, y-71, 86, 21, BLACK, 6, .9)
                label(c, x, y-56, other+" · B1", 13, colour, True, "centre")
                line(c, colour, 2, (x, y-50), (x, y-21))
                dot(c, x, y-18, 7, BLACK)
                dot(c, x, y-18, 4, colour)
        c.restore()
        return points
