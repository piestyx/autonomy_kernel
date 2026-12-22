"""An overview of the expanded basin. Only the replay clock drives the art."""
from math import hypot, sin, tau

import cairo

from basin import CARGO, COLOURS, lerp, robot, track
from expansion import draw_expansion
from paint import BLACK, BLUE, GOLD, MINT, RED, WHITE, dot, label, line, rect
from structures import draw_site
from terrain import draw_terrain


# The road to each site starts at the foundry apron. A long journey can be
# quite short on the map, so use the recorded road length for every move.
SITES = {
    "Mine": (122, 150), "Workshop": (268, 106), "Solar": (442, 94),
    "Accumulator": (606, 114), "Garden": (778, 111), "Nursery": (839, 262),
    "Hab": (721, 239), "Quarters": (775, 406), "Beacon": (608, 430),
    "Relay": (443, 400), "Still": (285, 420), "Cistern": (125, 384),
    "Pump": (248, 264), "Foundry": (470, 239),
}
DOCK = {name: (x, y+29) for name, (x, y) in SITES.items()}
HUB = DOCK["Foundry"]
LANES = {"Ada": (18, 4), "Dex": (-57, 1), "Kit": (-20, 5), "Sol": (56, -1)}


def donor_stage(frame, site):
    op = getattr(frame, "recovery", None)
    if op and op.donor == site and op.stage in (
            "Removing", "Ready", "Carrying", "Refitting", "Spare", "Repairing",
            "Replacing", "Welding", "Starting"):
        return op.stage
    return None


def halo(c, x, y, width, height, colour, opacity):
    """Feathered pools of light or dust."""
    c.save()
    c.translate(x, y)
    c.scale(width, height)
    g = cairo.RadialGradient(0, 0, 0, 0, 0, 1)
    rgb = tuple((colour >> shift & 255)/255 for shift in (16, 8, 0))
    for radius, alpha in ((0, opacity), (.45, .4*opacity), (1, 0)):
        g.add_color_stop_rgba(radius, *rgb, alpha)
    c.set_source(g)
    c.rectangle(-1, -1, 2, 2)
    c.fill()
    c.restore()


def weather(c, t, intensity, daylight):
    # The same gust occupies the same patch of sand when seeking backwards.
    colour = 0xFFE3AC if daylight else 0xDAC4BE
    rect(c, 0, 0, 960, 560, 0xDE7733 if daylight else 0xB27461, alpha=.065*intensity)
    c.save()
    c.translate(0, 80)
    c.rotate(-.15)
    for n in range(7*intensity):
        x = (n*617 + t*(31+n%4*12)) % 1520 - 280
        y = (n*229) % 670 - 55 + 15*sin(t*.6+n)
        halo(c, x, y, 245, 15+7*(n%5), colour, .29 if daylight else .17)
    for n in range(67*intensity):
        x = (n*563 + t*(92+n%11*13)) % 1170 - 120
        y = (n*193) % 710 - 83 + 3*sin(t*2+n)
        length = 3 + 37*(n%8/7)**3
        line(c, colour, .75+n%3*.4, (x, y), (x+length, y-1), alpha=.26+n%5*.047)
    c.restore()


def roads(c, frame, lengths):
    for site, steps in lengths.items():
        if site == "Foundry":
            continue
        end = DOCK[site]
        project = frame.sites.get(site)
        if project and not (project.stage or project.stock or project.built):
            c.save()
            c.set_dash([5, 6])
            line(c, WHITE, 1.5, HUB, end, alpha=.58)
            c.restore()
        else:
            track(c, HUB, end, steps)
    # Four loading lanes keep the centre clear where all the tracks converge.
    x, y = HUB
    c.save()
    c.translate(x, y)
    c.scale(1, .31)
    dot(c, 0, 0, 71, 0x7F4433)
    dot(c, 0, -5, 70, 0x3E4047)
    dot(c, 0, -5, 66, 0x696064)
    dot(c, 0, -5, 62, 0x514C4B)
    c.restore()
    for dx, dy in LANES.values():
        line(c, GOLD, 2, (x+dx-6, y+dy), (x+dx+6, y+dy))
    for dx in (-37, 0, 37):
        line(c, WHITE, 1, (x+dx, y-13), (x+dx, y+12), alpha=.65)


def night_lights(c, frame, lengths):
    for site, (x, y) in SITES.items():
        project = frame.sites.get(site)
        if project and not project.stage:
            continue
        if site != "Foundry":
            for n in range(1, lengths[site], 2):
                a, b = lerp(HUB, DOCK[site], n/lengths[site])
                if hypot(a-HUB[0], b-HUB[1]) > 40:
                    halo(c, a, b, 9, 6, BLUE, .42)
                    dot(c, a, b, 1.4, WHITE)
        if (not frame.bank or site in frame.faults or (project and not project.active)
                or (site == "Relay" and frame.blackout)
                or donor_stage(frame, site) not in (None, "Removing", "Ready")):
            continue
        lamp = MINT if site in ("Garden", "Nursery") else GOLD
        halo(c, x, y+8, 83, 20, lamp, .38)
        for side in (-1, 1):
            a = x+side*37
            line(c, BLACK, 2, (a, y+12), (a, y+3))
            halo(c, a, y+3, 16, 13, lamp, .85)
            dot(c, a, y+3, 2.3, WHITE)


def panel(c, x, y):
    rect(c, x, y, 22, 10, BLACK, 2)
    rect(c, x+1, y+1, 20, 8, MINT, 2)
    rect(c, x+10, y+1, 2, 8, BLACK, alpha=.6)


def building(c, site, frame, t):
    x, y = SITES[site]
    c.save()
    c.translate(x, y)
    scale = .9 if site == "Foundry" else .78
    c.scale(scale, scale)
    if site in frame.sites:
        project = frame.sites[site]
        draw_expansion(c, site, project.stage, project.active, t)
        for i in range(project.stock):
            # Four high, so a full delivery never buries the site sign.
            col, row = divmod(i, 4)
            panel(c, -58+23*col, 6-8*row+3*col)
    else:
        active = site not in frame.faults
        if site == "Solar":
            active = active and frame.daylight
        elif site == "Mine":
            active = active and frame.units["Dex"].job == "Excavate"
        elif site == "Foundry":
            active = frame.feed > 0 and frame.kiln > 0
        elif site == "Relay":
            active = not frame.blackout
        elif site in ("Pump", "Still"):
            active = active and frame.bank > 0
        stage = 3 if site in ("Garden", "Still") else 4
        donor = donor_stage(frame, site)
        # Keep the ribs exposed until Kit finishes the weld.
        if donor not in (None, "Removing", "Ready"):
            stage = 2 if donor == "Starting" else 1
        draw_site(c, site, stage, active, t)
        if donor == "Welding":
            panel(c, -58, 6)
    c.restore()


def badge(c, site, frame, t, points):
    x, y = SITES[site]
    text, colour = site.upper(), WHITE
    if site in frame.faults or (site == "Relay" and frame.blackout):
        text += "  FAULT" if site in frame.faults else "  BLACKOUT"
        colour = RED
        halo(c, x, y-10, 74, 39, RED, .28+.18*sin(5*t))
        for side in (-1, 1):
            px = x+side*49
            line(c, BLACK, 3, (px, y+9), (px, y-9))
            dot(c, px, y-10, 5, BLACK)
            dot(c, px, y-10, 3, RED)
            halo(c, px, y-10, 18, 18, RED, .5+.5*sin(5*t))
    elif site in frame.sites:
        project = frame.sites[site]
        if project.stage == 3:
            colour = MINT if project.active else WHITE
        else:
            text += f"  {project.built}/{project.need}"
            colour = GOLD if project.stock or project.built else BLUE
    elif site == "Mine":
        text += f"  {frame.ore} ORE"
    elif site == "Foundry":
        text += f"  {frame.panels} PANEL" + ("S" if frame.panels != 1 else "")
    op = getattr(frame, "recovery", None)
    work = False
    if op:
        stage = donor_stage(frame, site)
        if stage and site not in frame.faults:
            status = {"Ready": "ON HOLD", "Removing": "UNBOLT", "Welding": "WELD", "Starting": "RESTART"}
            text += "  " + status.get(stage, "LENT" if site in frame.sites else "OFFLINE")
            colour = MINT if stage in ("Welding", "Starting") else CARGO["Salvage"]
            work = stage in status
        elif site == "Foundry" and op.stage in ("Refitting", "Spare"):
            work = op.stage == "Refitting"
            text = "FOUNDRY  REFIT" if work else "FOUNDRY  SPARE"
            colour = CARGO["Salvage"] if work else CARGO["Fuse"]
        elif site == "Mine" and op.stage == "Repairing":
            text, colour = "MINE  REPAIR", CARGO["Fuse"]
    w = 16+len(text)*7.2
    # Leave room for a worker crossing the site sign, including an SOS flag.
    top = 73 if getattr(frame, "sos", ()) else 48
    shift = 95 if site == "Foundry" else 80
    for dx, dy in ((0, -74), (0, 44), (-shift, -74), (shift, -74), (0, -98)):
        if (w/2 < x+dx < 960-w/2 and y+dy > 11
                and all(abs(x+dx-a) > w/2+19 or not b-top < y+dy < b+34 for a, b in points.values())):
            x, y = x+dx, y+dy
            break
    else:
        y -= 74
    rect(c, x-w/2, y-10, w, 21, BLACK, 5, .9)
    label(c, x, y+5, text, 12, colour, True, "centre", True)
    if work and op.need:
        rect(c, x-w/2+4, y+8, (w-8)*op.progress/op.need, 3, colour)


def free_lane(x, y, points, width=37, height=84):
    """Use the nearest open lane, including space for the flag and name."""
    close = [a for a, b in points.values() if abs(y-b) < height]
    if not close:
        return x
    choices = [x] + [a+shift for a in close for shift in (-38, 38)]
    return min((u for u in choices if 20 < u < 940 and all(abs(u-a) > width for a in close)),
               key=lambda u: abs(u-x))


def rescue_lanes(frame, frames):
    """Reserve adjoining lanes when a helper reaches the casualty."""
    call = getattr(frame, "sortie", None)
    if not call:
        return (), 0
    a, b = frame.units[call.victim], frame.units[call.helper]
    first = (call.victim,)
    if (a.road, a.offset) == (b.road, b.offset):
        first += (call.helper,)
    # Keep the hitch pointing the same way on the final step home.
    road = a.road
    if frames and call.phase == "Bench":
        road = frames[max(0, frame.t-call.work-1)].units[call.victim].road
    return first, -1 if DOCK[road][0] > HUB[0] else 1


def positions(frame, lengths, frames=None):
    # Place docked workers first. A passing worker can walk alongside them
    # without pushing a stationary worker around on the next frame.
    def travelling(name):
        unit = frame.units[name]
        lane = side*berths.get(name, LANES[name][0]) if len(first) == 2 else 0
        return unit.offset < lengths.get(unit.road, 0), lane

    # Keep the repairer on the mine side of the loading apron and put
    # Kit on the side nearest the donor. Use normal docks elsewhere.
    op = getattr(frame, "recovery", None)
    berths = {}
    if op and op.donor in SITES and donor_stage(frame, op.donor):
        west = SITES[op.donor][0] < HUB[0]
        berths = {"Kit": -20, "Sol": -95} if west else {"Kit": 56, "Sol": -20}
    first, side = rescue_lanes(frame, frames)
    sos = getattr(frame, "sos", ())
    points = {}
    order = sorted((n for n in frame.units if n not in first), key=travelling)
    for name in (*first, *order):
        unit = frame.units[name]
        dest = DOCK[unit.road]
        x, y = lerp(HUB, dest, unit.offset/(lengths.get(unit.road) or 1))
        distance = min(hypot(x-a, y-b) for a, b in (HUB, dest))
        spread = max(.22, 1-distance/65)
        dx, dy = LANES[name]
        on_apron = berths and hypot(x-HUB[0], y-HUB[1]) < 90
        if on_apron:
            dx = berths.get(name, dx)
        x, y = x+dx*spread, y+dy*spread
        if first:
            # Leave space for the hitch. Park any second casualty on the far
            # side so the approaching helper can pass without covering it.
            victim = frame.units[first[0]]
            if name == first[0]:
                if unit.offset or len(first) == 2:
                    x = HUB[0] - side*max(55, (HUB[0]-x)*side)
            elif name in first:
                a, y = points[first[0]]
                x = a + side*50
            elif name in sos and (unit.road, unit.offset) == (victim.road, victim.offset):
                x = points[first[0]][0]-38*side
        # Include the nameplate in the handoff clearance.
        width, height = (36, 58) if on_apron else (37, 22)
        points[name] = (free_lane(x, y, points, width, 84 if sos else height), y)
    return points


def lifeline(c, f, points, t):
    """A dashed approach ends at the actual breakdown, even halfway up a road."""
    call = getattr(f, "sortie", None)
    if not call:
        return
    helper, victim = f.units[call.helper], f.units[call.victim]
    a, b = points[call.helper], points[call.victim]
    if call.phase == "Outbound":
        via = (helper.offset and victim.offset
               and (helper.road != victim.road or helper.job == "Home"))
        path = (a, HUB, b) if via else (a, b)
    elif call.phase == "Coupled":
        path = (a, HUB)
    else:
        path = ()
    if path:
        c.save()
        line(c, BLACK, 6, *path, alpha=.85)
        c.set_dash([10, 5], -t*12)
        line(c, MINT, 3, *path)
        c.restore()

    if call.phase == "Outbound":
        return
    # Both occupy the same recorded position once attached.
    a, b = (a[0], a[1]-15), (b[0], b[1]-15)
    mid = lerp(a, b, .5)
    if call.phase == "Coupled":
        line(c, BLACK, 7, a, b)
        line(c, GOLD, 3, a, b)
        dot(c, *mid, 5, BLACK)
        dot(c, *mid, 3, WHITE)
        x, y = points[call.victim]
        rect(c, x-14, y-4, 28, 5, BLACK, 2)
        for side in (-8, 8):
            dot(c, x+side, y+1, 4, BLACK)
            dot(c, x+side, y+1, 2, GOLD)
    else:
        # Bench work and jump starts use a live lead.
        wire = (a, (mid[0], mid[1]+6), b)
        line(c, BLACK, 6, *wire)
        line(c, BLUE, 3, *wire)
        for i in range(6):
            u = (t*2+i/6) % 1
            dot(c, mid[0]+u*14*sin(i*4), mid[1]+6-55*u*(1-u), 2-u, WHITE if i%2 else GOLD)


def emergency_flags(c, f, points, t):
    call = getattr(f, "sortie", None)
    for name in getattr(f, "sos", ()):
        x, y = points[name]
        halo(c, x, y-50, 39, 27, RED, .5+.4*sin(6*t))
        rect(c, x-18, y-60, 36, 18, BLACK, 5)
        label(c, x, y-47, "SOS", 13, RED, True, "centre", True)
        dot(c, x, y-39, 3, RED)
    if call:
        x, y = points[call.helper]
        title = {"Outbound": "AID", "Coupled": "TOW", "Jump": "JUMP", "Bench": "FIX"}[call.phase]
        rect(c, x-18, y-60, 36, 18, BLACK, 5)
        label(c, x, y-47, title, 13, MINT, True, "centre", True)
        if call.phase in ("Jump", "Bench"):
            steps = 4 if call.phase == "Jump" else 3
            rect(c, x-15, y-42, 30*call.work/steps, 3, MINT)


def handoff(c, frame, points, t):
    """Trace only the moving part. A stopped carrier keeps the load in place."""
    op = getattr(frame, "recovery", None)
    if not op:
        return None
    leg = {"Carrying": ("Salvage", "Foundry"), "Repairing": ("Fuse", "Mine"),
           "Replacing": ("Panel", op.donor)}.get(op.stage)
    if not leg:
        return None
    load, target = leg
    for name, unit in frame.units.items():
        if unit.load != load or not unit.online or unit.job != "To " + target:
            continue
        start, end = points[name], DOCK[target]
        dx, dy = end[0]-start[0], end[1]-start[1]
        length = hypot(dx, dy)
        if length < 24:
            return None
        x, y = dx/length, dy/length
        line(c, BLACK, 7, start, end, alpha=.7)
        line(c, CARGO[load], 3, start, end)
        for step in range(20, int(length)-8, 38):
            distance = step + (t*12) % 38
            if distance > length-5:
                break
            a, b = lerp(start, end, distance/length)
            arrow = ((a-6*x-5*y, b-6*y+5*x), (a, b), (a-6*x+5*y, b-6*y-5*x))
            line(c, BLACK, 5, *arrow)
            line(c, CARGO[load], 2.5, *arrow)
        return name
    return None


def motion(player):
    f, t, lengths = player.now, player.time, player.mission.lengths
    prev = player.frames[max(0, f.t-1)]
    before, after = (positions(frame, lengths, player.frames) for frame in (prev, f))
    rescue = getattr(f, "sos", ()) or getattr(prev, "sos", ())
    points = {}
    for name in (after if rescue else f.units):
        x, y = lerp(before[name], after[name], t-f.t+1)
        if rescue:
            # A change of berth at the same road offset isn't a walk.
            a, b = prev.units[name], f.units[name]
            if (a.road, a.offset) == (b.road, b.offset):
                before[name] = after[name]
                x, y = after[name]
            if t < f.t:
                x = free_lane(x, y, points)
        points[name] = x, y
    return before, after, points


def crew(c, player):
    f, t = player.now, player.time
    before, after, points = motion(player)
    unit = f.units[player.selected]
    carrier = handoff(c, f, points, t)
    call = getattr(f, "sortie", None)
    if unit.job.startswith("To ") and player.selected != carrier:
        target = unit.job[3:]
        via = [HUB] if unit.road not in ("Foundry", target) and target != "Foundry" else []
        path = [points[player.selected], *via, DOCK[target]]
        c.save()
        line(c, BLACK, 5, *path, alpha=.7)
        c.set_dash([8, 5], -t*10)
        line(c, COLOURS[player.selected], 3, *path)
        c.restore()
    lifeline(c, f, points, t)
    for site in SITES:
        badge(c, site, f, t, points)
    for name, (x, y) in points.items():
        unit = f.units[name]
        if not f.daylight:
            halo(c, x, y, 26, 12, COLOURS[name], .45)
        a, b = before[name], after[name]
        stride = sin(t*tau*1.5) if a != b else 0
        direction = -1 if b[0] < a[0] else 1
        if name in getattr(f, "sos", ()):
            stride = 0
        if call and name == call.victim and call.phase != "Outbound":
            direction = -1 if points[call.helper][0] > x else 1
        if call and name == call.helper and call.phase != "Coupled" and unit.job != "Home":
            direction = 1 if points[call.victim][0] > x else -1
        robot(c, x, y, name, unit, direction, stride, name == player.selected)
        if unit.online and unit.job.partition(" ")[0] in ("Weld", "Repair", "Start", "Unbolt", "Refit"):
            for i in range(7):
                u = (t*2+i/7) % 1
                dot(c, x+8+u*19*sin(i*4), y-15-34*u*(1-u), 1.7*(1-u), GOLD if i%2 else WHITE)
    emergency_flags(c, f, points, t)
    return points


class Frontier:
    def __init__(self):
        self.terrain = cairo.ImageSurface(cairo.FORMAT_RGB24, 960, 560)
        draw_terrain(cairo.Context(self.terrain))

    def draw(self, c, player):
        f, t = player.now, player.time
        c.save()
        c.rectangle(0, 0, 960, 560)
        c.clip()
        c.set_source_surface(self.terrain)
        c.paint()
        roads(c, f, player.mission.lengths)
        if not f.daylight:
            rect(c, 0, 0, 960, 560, 0x101F41, alpha=.73)
        for site in SITES:
            building(c, site, f, t)
        if f.daylight:
            # Low, warm light moves across the basin at dawn and dusk.
            phase = (max(0, f.t-1) % 1480)/900
            halo(c, 960*phase, 0, 1080, 595, 0xFFAF51, .29*(2*phase-1)**4)
        else:
            rect(c, 0, 0, 960, 560, 0x122853, alpha=.25)
            night_lights(c, f, player.mission.lengths)
        if f.dust:
            weather(c, t, f.dust, f.daylight)
        points = crew(c, player)
        c.restore()
        return points
