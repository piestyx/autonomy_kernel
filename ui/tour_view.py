"""Long runs use a per-sol timeline. Journal entries link back to replay frames."""
from console import Console, WIDTH, HEIGHT, SOURCES, TRACK_X, TRACK_W
from basin import COLOURS
from frontier import Frontier
from mission import BRANCHES
from paint import (BLACK, BG, PANEL, LIFT, LINE, WHITE, PALE, SUB, MINT, GOLD,
                   RED, BLUE, dot, line, rect, label)


class TourView(Console):
    def __init__(self, player):
        self.map = Frontier()
        self.p = player
        self.targets = []
        self.cursor = (-1, -1)
        self.hover = None
        self.drag_day = None

    def draw(self, c):
        self.targets.clear()
        rect(c, 0, 0, WIDTH, HEIGHT, BG)
        self.header(c)
        c.save()
        c.translate(16, 70)
        for name, (x, y) in self.map.draw(c, self.p).items():
            self.targets.append((x-6, y+31, 44, 60, ("select", name)))
        self.caption(c)
        c.restore()
        self.controls(c)
        self.days(c)
        self.readings(c)
        self.log(c)
        self.orders(c)
        self.crew(c)
        if self.p.help:
            self.guide(c)
        elif self.p.journal is not None:
            self.journal(c)

    def caption(self, c):
        p, f = self.p, self.p.now
        r = f.units[p.selected]
        rect(c, 14, 492, 932, 55, BLACK, 8, .94)
        label(c, 31, 514, p.selected, 17, COLOURS[p.selected], True)
        label(c, 31, 534, f"{r.energy}/{p.mission.capacity} PWR", 12, PALE, True, mono=True)
        label(c, 126, 514, r.job, 16, WHITE, True, limit=169)
        label(c, 126, 534, "Load   /   " + r.load, 13, PALE)
        for x in (303, 524):
            rect(c, x, 502, 1, 35, LINE)
        label(c, 322, 514, f"{f.opens} of 6 sites online", 15, MINT, True)
        label(c, 322, 534, f"{f.fitted} panels fitted   /   {f.repairs} repairs", 13, PALE)
        if f.faults:
            title = "OFFLINE   /   " + ", ".join(f.faults)
            detail = f"Repair authorised   /   {f.work} min work left" if f.work else "Waiting for repair authority"
            colour = RED
        elif f.target != "-":
            site = f.sites[f.target]
            title = "NEXT DELIVERY   /   " + f.priority.upper()
            detail = f"{f.target}   ·   {site.built} of {site.need} fitted   ·   {site.stock} on site"
            colour = GOLD
        else:
            title, detail, colour = "QUARTERS", f"{f.larder} food on site   ·   {f.food-f.larder} at the garden", MINT
        label(c, 543, 514, title, 13, colour, True, mono=True, limit=390)
        label(c, 543, 534, detail, 15, WHITE, True, limit=390)

    def controls(self, c):
        p, m = self.p, self.p.mission
        rect(c, 16, 641, 960, 68, PANEL, 8)
        self.button(c, 27, 656, 68, 38, "Pause" if p.playing else "Play", ("play",), True)
        for x, width, text, action in ((101, 34, "−", "prev"), (140, 34, "+", "next"),
                                       (179, 57, f"{p.speed}×", "speed")):
            self.button(c, x, 656, width, 38, text, (action,))
        day = self.drag_day if self.drag_day is not None else p.day
        start, end = m.span(day)
        label(c, 246, 671, f"S{day+1:02}", 14, GOLD, True, mono=True)
        label(c, 246, 689, f"{int(p.now.t-start):04}", 14, WHITE, True, mono=True)
        self.targets.append((TRACK_X-4, 645, TRACK_W+8, 60, ("seek",)))
        pos = lambda n: TRACK_X + TRACK_W*(n-start)/m.sol
        dusk = next((f.t for f in p.frames[start+1:end+1] if not f.daylight), end)
        rect(c, TRACK_X, 670, TRACK_W, 10, LINE, 4)
        rect(c, TRACK_X, 670, pos(dusk)-TRACK_X, 10, GOLD, 4, .35)
        rect(c, TRACK_X, 673, max(0, pos(p.time)-TRACK_X), 4, MINT, 2)
        for t, ch, msg in m.entries(p.branch, start, end):
            if ch in ("Gate", "Lab", "Grid", "Local", "Mars"):
                col = RED if "failed" in msg else SOURCES.get(ch, PALE)
                rect(c, pos(t)-1, 666, 2, 18, col)
        for t, _ in p.settings.inputs:
            if start < t <= end:
                dot(c, pos(t), 675, 4, BLUE)
        dot(c, pos(p.time), 675, 7, WHITE)
        label(c, TRACK_X, 658, "Dawn", 12, GOLD, True)
        label(c, pos(dusk), 658, "Night", 12, BLUE, True, "centre")
        label(c, TRACK_X, 700, f"T{p.now.t}    /    {p.mission.end}", 12, PALE, True, mono=True)
        label(c, 946, 700, "Click a sol below to revisit it", 13, SUB, align="right")
        if self.hover == ("seek",):
            tx = self.cursor[0]
            rect(c, tx-32, 644, 64, 21, BLACK, 4)
            label(c, tx, 659, f"T{self.seek_time(tx)}", 12, WHITE, True, "centre")

    def seek_time(self, x):
        p = self.p
        day = self.drag_day if self.drag_day is not None else p.day
        return day*p.mission.sol + max(1, round(min(1, (x-TRACK_X)/TRACK_W)*p.mission.sol))

    def days(self, c):
        p, m = self.p, self.p.mission
        rect(c, 16, 720, 960, 124, PANEL, 8)
        label(c, 32, 746, "SOL LOG", 13, PALE, True, mono=True)
        label(c, 127, 746, "Panels fitted   /   minutes offline", 13, SUB)
        if m.count < 14:
            self.button(c, 738, 727, 91, 26, "+1 sol", ("extend",), size=13)
        self.button(c, 837, 727, 124, 26, "Next incident", ("incident",), size=13)
        compact = m.count > 7
        for i in range(m.count):
            x, y = 29+134*(i % 7), 761+38*(i//7)
            start, end = m.span(i)
            current = min(p.now.t, end)
            active = i == p.day
            h = 34 if compact else 68
            action = ("day", i)
            self.targets.append((x, y, 127, h, action))
            rect(c, x, y, 127, h, LINE if active or self.hover == action else LIFT, 6)
            if active:
                rect(c, x, y, 4, h, GOLD, 2)
            label(c, x+11, y+22, f"S{i+1}" if compact else f"Sol {i+1:02}",
                  14, GOLD if active else PALE, True)
            if current > start:
                a, b = p.frames[start], p.frames[current]
                details = f"{b.fitted-a.fitted} / {b.lost-a.lost}m"
                colour = RED if b.ration > a.ration or b.hungry > a.hungry else MINT
                if compact:
                    label(c, x+118, y+22, details, 13, colour, True, "right")
                else:
                    label(c, x+11, y+48, details, 15, colour, True)
                    rect(c, x+11, y+57, 103*(current-start)/m.sol, 3, colour)
            elif not compact:
                label(c, x+11, y+48, "Jump ahead", 13, SUB)

    def readings(self, c):
        p, f = self.p, self.p.now
        rect(c, 990, 70, 354, 157, PANEL, 8)
        for i, (name, t) in enumerate((("Mars", f.t), ("HQ", f.seen))):
            self.button(c, 1002+116*i, 80, 111, 27, f"{name}  T{t}", ("telemetry", bool(i)),
                        p.delayed == i, [MINT, BLUE][i], 13)
        label(c, 1328, 99, "Live" if not p.delayed else f"{f.t-f.seen}m old", 13, SUB, True, "right")
        if p.delayed:
            f = p.frames[f.seen]
        for i, (title, value, col) in enumerate([
                ("Water", f.water, BLUE), ("Food", f.food, MINT),
                ("Grid", f.bank, GOLD), ("People", f.residents, WHITE)]):
            x = 1006+83*i
            label(c, x, 131, title, 13, SUB)
            label(c, x, 157, str(value), 21, col, True)
        rect(c, 1006, 167, 322, 1, LINE)
        light = "Daylight" if f.daylight else "Night"
        weather = f"Dust {f.dust}" if f.dust else "Clear"
        label(c, 1006, 188, f"{light}  /  {weather}", 14, PALE, True)
        label(c, 1328, 188, "Blackout" if f.blackout else "Radio online", 14,
              RED if f.blackout else MINT, True, "right")
        label(c, 1006, 213, f"Water cuts   {f.ration}     /     Missed meals   {f.hungry}", 14, PALE)

    def log(self, c):
        p = self.p
        rect(c, 990, 237, 354, 149, PANEL, 8)
        label(c, 1006, 262, "FIELD NOTES", 13, PALE, True, mono=True)
        self.button(c, 1238, 244, 90, 26, "Journal", ("journal",), size=13)
        events = p.mission.entries(p.branch, 0, p.now.t)
        if not events:
            label(c, 1006, 304, "Four settlers. Six building sites.", 16, WHITE, True)
            label(c, 1006, 335, "Run the clock or jump to a sol below.", 15, PALE)
        for i, (t, ch, msg) in enumerate(reversed(events[-2:])):
            y = 289+47*i
            self.targets.append((1006, y-14, 320, 42, ("jump", t)))
            label(c, 1006, y, f"T{t}    /    {ch.upper()}", 12, SOURCES.get(ch, SUB), True, mono=True)
            label(c, 1006, y+19, msg, 14, WHITE, limit=318)

    def orders(self, c):
        p, f = self.p, self.p.now
        rect(c, 990, 396, 354, 110, PANEL, 8)
        label(c, 1006, 420, "SEND FROM EARTH", 13, BLUE, True, mono=True)
        label(c, 1328, 420, "Held" if f.blackout else f"{p.settings.lag} min link", 13, SUB, True, "right")
        if f.t == p.mission.end:
            self.button(c, 1006, 433, 322, 36, "Review the run", ("journal",))
        else:
            for i, (title, cmd) in enumerate((("Stores first", "secure"), ("Grow first", "grow"))):
                self.button(c, 1006+107*i, 432, 101, 32, title, ("order", cmd),
                            f.priority.lower() == cmd, BLUE, 13)
            self.button(c, 1220, 432, 108, 32, "Guard nights",
                        ("order", "normal" if f.guard else "guard"), f.guard, MINT, 13)
        if f.t == p.mission.end:
            hint = "Click a sol below the map to rewind"
        elif self.hover == ("order", "guard"):
            hint = "Save power if water may run out overnight"
        elif self.hover == ("order", "normal"):
            hint = "Send an order to cancel night protection"
        elif f.hold:
            hint = f"Holding {f.hold} power for overnight water"
        elif f.guard:
            hint = "Night protection on. Click again to cancel."
        else:
            hint = "Building orders redirect undelivered panels"
        label(c, 1006, 490, f.mail or hint, 13, BLUE if f.mail else SUB, limit=320)

    def crew(self, c):
        p = self.p
        rect(c, 990, 516, 354, 328, PANEL, 8)
        label(c, 1006, 542, "EXPERIMENT", 13, GOLD, True, mono=True)
        label(c, 1328, 542, "Both crews", 13, SUB, True, "right")
        for i, (key, title, upper) in enumerate((("lag", "One-way delay", 20), ("seed", "Weather seed", 2**32-1))):
            x = 1006+i*168
            val = getattr(p.settings, key)
            label(c, x, 567, title, 14, PALE)
            self.button(c, x, 576, 34, 28, "−", ("adjust", key, max(0, val-1)))
            self.button(c, x+120, 576, 34, 28, "+", ("adjust", key, min(upper, val+1)))
            label(c, x+77, 596, str(val), 13, WHITE, True, "centre", True)
        self.button(c, 1006, 617, 155, 31, "Storms", ("adjust", "calm", False), not p.settings.calm)
        self.button(c, 1174, 617, 155, 31, "Calm", ("adjust", "calm", True), p.settings.calm)
        label(c, 1006, 680, "Worker service", 13, SUB)
        self.button(c, 1233, 661, 94, 26, f"Undo ({len(p.settings.inputs)})", ("undo",), size=13)
        for i, (name, unit) in enumerate(p.now.units.items()):
            y = 700+34*i
            self.button(c, 1006, y, 57, 27, name, ("select", name), name == p.selected, COLOURS[name], 13)
            label(c, 1074, y+19, unit.job, 14, WHITE, limit=150)
            if p.now.t < p.mission.end:
                self.button(c, 1235, y, 93, 27, "Take offline" if unit.online else "Restore",
                            ("service", name), not unit.online, RED, 13)

    def journal(self, c):
        self.targets.clear()
        p, m = self.p, self.p.mission
        rect(c, 0, 0, WIDTH, HEIGHT, BLACK, alpha=.79)
        rect(c, 102, 54, 1156, 752, PANEL, 15)
        label(c, 140, 108, "Kestrel Basin   /   Sol journal", 27, WHITE, True)
        for i, name in enumerate(BRANCHES):
            self.button(c, 786+i*154, 78, 144, 39, name+" control", ("branch", name),
                        p.branch == name, (MINT, BLUE)[i])
        self.button(c, 1124, 78, 97, 39, "Close", ("journal",))
        f = p.now
        title = (f"Through T{f.t}   ·   {f.residents} residents   ·   {f.opens} sites opened   ·   {f.lost} min offline   ·   "
                 f"{f.repairs} repairs   ·   {f.ration} water cuts   ·   {f.hungry} missed meals")
        label(c, 140, 146, title, 16, PALE)
        rect(c, 139, 166, 1082, 1, LINE)
        day = p.journal
        for i, head in enumerate(("SOL", "FITTED", "OFFLINE", "OPENED")):
            label(c, (146, 195, 257, 339)[i], 200, head, 12, SUB, True, mono=True)
        for i in range(p.day+1):
            start, end = m.span(i)
            a, b = p.frames[start], p.frames[min(f.t, end)]
            y = 216+i*35
            action = ("review", i)
            self.targets.append((137, y, 353, 33, action))
            if day == i or self.hover == action:
                rect(c, 137, y, 353, 33, LIFT, 5)
            colour = RED if b.ration > a.ration or b.hungry > a.hungry else MINT
            rect(c, 138, y+4, 3, 25, GOLD if day == i else colour, 2)
            opened = [site for site in b.sites if b.sites[site].active and not a.sites[site].active]
            for x, val in zip((151, 202, 260), (i+1, b.fitted-a.fitted, str(b.lost-a.lost)+"m")):
                label(c, x, y+22, str(val), 15, WHITE if day == i else PALE, True, mono=True)
            label(c, 339, y+22, ", ".join(opened) or "—", 13, MINT if opened else SUB, limit=155)
        rect(c, 519, 188, 1, 530, LINE)
        start, end = m.span(day)
        a, b = p.frames[start], p.frames[min(f.t, end)]
        label(c, 548, 204, f"Sol {day+1}   /   T{start+1} – T{b.t}" if b.t else "Ready to start", 19, WHITE, True)
        self.button(c, 1037, 179, 182, 35, "Watch this sol", ("day", day))
        summary = (f"{b.repairs-a.repairs} fixed   ·   {b.harvested-a.harvested} food grown   ·   "
                   f"{b.ration-a.ration} water cuts   ·   {b.hungry-a.hungry} missed meals")
        label(c, 548, 241, summary, 15, PALE)
        label(c, 548, 270, f"Stored   /   {b.water} water   ·   {b.food} food ({b.larder} at quarters)   ·   {b.panels} panels", 15, PALE)
        entries = m.entries(p.branch, start, b.t)
        offset = min(p.events_offset, max(0, len(entries)-9))
        label(c, 548, 310, "SELECT AN ENTRY TO REVISIT IT", 13, GOLD, True, mono=True)
        label(c, 1072, 310, f"{min(offset+9, len(entries))} / {len(entries)}", 13, SUB, True, "right")
        self.button(c, 1085, 289, 64, 29, "Prev", ("page", -8))
        self.button(c, 1155, 289, 64, 29, "Next", ("page", 8))
        for i, (t, ch, msg) in enumerate(entries[offset:offset+9]):
            y = 329+i*39
            action = ("jump", t)
            self.targets.append((548, y, 672, 36, action))
            if self.hover == action:
                rect(c, 548, y, 672, 36, LIFT, 5)
            label(c, 552, y+23, f"T{t:05}", 13, SUB, True, mono=True)
            label(c, 620, y+23, ch, 14, SOURCES.get(ch, SUB), True)
            label(c, 718, y+23, msg, 14, WHITE, limit=493)
        remaining = ", ".join(b.faults) if b.faults else "None"
        label(c, 548, 708, f"Outstanding faults   /   {remaining}", 15, RED if b.faults else PALE, True)
        rect(c, 139, 727, 1082, 1, LINE)
        other = "Earth" if p.branch == "Local" else "Local"
        alt = m.frames[other][f.t]
        label(c, 140, 766, f"By T{f.t} with {other} control    /    {alt.opens} sites opened, {alt.lost} min offline, "
              f"{alt.ration} water cuts, {alt.hungry} missed meals", 15, PALE)
        if m.count < 14:
            self.button(c, 1020, 742, 199, 40, "Add another sol", ("extend",), True)

    def guide(self, c):
        self.targets.clear()
        rect(c, 0, 0, WIDTH, HEIGHT, BLACK, alpha=.8)
        rect(c, 280, 111, 800, 638, PANEL, 14)
        label(c, 317, 163, "Leave the crew to it", 26, WHITE, True)
        self.button(c, 954, 134, 90, 37, "Close", ("help",))
        p = self.p
        minutes = (p.mission.end-p.time)/p.speed/60
        for i, (title, a, b) in enumerate([
            ("01    The clock",
             f"At {p.speed}×, this run has about {minutes:.1f} minutes left. The journal opens at the end.",
             "Keep the window open. Closing it discards this run. You can add up to 14 sols in all."),
            ("02    Revisit a sol",
             "Click a sol to seek, or press J for a journal up to the current minute.",
             "Pick an entry to jump back. Tab swaps crews. End takes you to the last minute."),
            ("03    Orders expire after 60 minutes in transit",
             "Stores first starts with batteries. Grow first starts with the nursery.",
             "Guard nights saves power for water if stocks look low. Click again to cancel."),
            ("04    Lose contact",
             "Storms cut solar power and can silence the radio until the beacon is ready.",
             "Local can release a spare for Sol at once. Earth waits for a round trip."),
            ("05    Bring people down",
             "At minute 800 two can land with stocked quarters, 100 water, 18 food,",
             "clear weather and no active faults. New arrivals consume supplies too."),
            ("06    Change the experiment",
             "Service changes apply on both branches next minute. Seed, link and weather",
             "edits recalculate both histories. Calm removes storms and equipment failures.")]):
            y = 204+i*85
            label(c, 317, y, title, 16, GOLD, True)
            label(c, 317, y+24, a, 16, PALE)
            label(c, 317, y+46, b, 16, PALE)
