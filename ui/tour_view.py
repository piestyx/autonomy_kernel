"""Long runs use a per-sol timeline. Journal entries link back to replay frames."""
from console import Console, WIDTH, HEIGHT, SOURCES, TRACK_X, TRACK_W
from basin import COLOURS
from frontier import Frontier
from mission import BRANCHES
from tour import CASES, PLANS, POLICIES, RESCUES
from lifeline import draw_lifeline
from dispatch import draw_dispatch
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
        elif self.p.dispatch is not None:
            draw_dispatch(self, c)
        elif self.p.rescue_trials is not None:
            self.rescues(c)
        elif self.p.lifeline:
            draw_lifeline(self, c)
        elif self.p.plans is not None:
            self.plans(c)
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
        op = f.recovery
        if f.freight and f.units[f.freight.carrier].online and not f.sortie:
            load = f.freight
            title, colour = f"{load.source}’s {load.load}   /   {load.carrier} to {load.site}".upper(), MINT
            state = "SOS   " + ", ".join(f.sos) if f.sos else "Load in transit"
            detail = f"{state}   ·   taken at T{load.since}   ·   L for decisions"
        elif f.sos:
            flight = f.sortie
            title, colour = "SOS   /   " + ", ".join(f.sos).upper(), RED
            if flight:
                title = f"{flight.helper} → {flight.victim}   /   {flight.method}   ·   {flight.phase}".upper()
                detail = f"{f.units[flight.helper].job}   ·   {f.spent} power used   ·   L for decisions"
                colour = GOLD
            elif f.policy == "StandDown":
                detail = "Rescues on hold   ·   L for orders"
            elif not f.permitted:
                detail = "Waiting for clearance from Earth"
            else:
                detail = f.assessment.reason if f.assessment else "Waiting for a helper"
        elif f.wear and f.wear.bay != "-":
            title, colour = f"FOUNDRY   /   {f.wear.bay.upper()} IN SERVICE", BLUE
            detail = f"{f.wear.progress} of {f.wear.service} min   ·   {f.wear.completed} serviced   ·   D for wear"
        elif op and op.stage not in ("Idle", "Restored"):
            title = "DRILL RECOVERY   /   " + op.stage.upper()
            detail = {
                "Blocked": "No safe source or qualified technician",
                "Ready": f"Kit waiting for Dex   ·   {op.donor} still running",
                "Removing": f"Kit   ·   {op.donor} panel   ·   {op.progress}/{op.need} bolts",
                "Carrying": f"Kit   ·   {op.donor} panel to the foundry",
                "Refitting": f"Kit   ·   making a spare   ·   {op.progress}/{op.need}",
                "Spare": "Spare ready at the foundry",
                "Repairing": f"{op.donor} panel for drill   ·   {f.work} min work left",
                "Replacing": f"Ada   ·   replace {op.donor} panel   ·   {f.t-op.since}m out",
                "Welding": f"Kit   ·   rebuild {op.donor}   ·   {op.progress}/{op.need} welds",
                "Starting": f"Sol   ·   restart {op.donor}",
            }[op.stage]
            colour = RED if op.stage == "Blocked" else GOLD
        elif f.faults:
            title = "OFFLINE   /   " + ", ".join(f.faults)
            detail = f"Repair authorised   /   {f.work} min work left" if f.work else "Waiting for repair authority"
            colour = RED
        elif p.selected == "Dex" and f.training:
            done, need = f.training
            title = "BACKUP CARRIER   /   DEX"
            detail = ("Ready for food deliveries" if f.units["Ada"].online else "Covering Ada’s food route") if done == need else f"Workshop training   ·   {done}/{need} min complete"
            colour = MINT if done == need else GOLD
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
        for t in m.handoffs[p.branch]:
            if start < t <= end:
                dot(c, pos(t), 666, 3, GOLD)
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
        if p.upcoming_handoff() is not None:
            self.button(c, 395, 727, 139, 26, "Next handover", ("handoff",), size=13)
        self.button(c, 542, 727, 188, 26, "Recovery plans   P", ("plans",), True, BLUE, 13)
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
                details = f"{b.installed-a.installed} / {b.lost-a.lost}m"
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
        self.button(c, 1110, 244, 108, 26, "Dispatch  D", ("dispatch",),
                    bool(p.now.freight or p.now.wear), MINT, 13)
        self.button(c, 1224, 244, 104, 26, "Lifeline   L", ("lifeline",), bool(p.now.sos), GOLD, 13)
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
            for x, val in zip((151, 202, 260), (i+1, b.installed-a.installed, str(b.lost-a.lost)+"m")):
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
        if b.down > a.down:
            summary = f"{b.saved-a.saved} rescued   ·   {b.down-a.down} robot min lost   ·   {b.spent-a.spent} power used"
            if b.sos:
                summary += "   ·   SOS " + ", ".join(b.sos)
            label(c, 548, 270, summary, 15, GOLD)
        else:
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
        label(c, 548, 708, f"Outstanding faults   /   {remaining}", 15, RED if b.faults else PALE, True, limit=340)
        if b.wear or b.transfers > a.transfers:
            status = f"{b.transfers-a.transfers} transfers"
            if b.wear:
                done = b.wear.completed - (a.wear.completed if a.wear else 0)
                failed = b.wear.failures - (a.wear.failures if a.wear else 0)
                status += f"   ·   {done} services   ·   {failed} failures"
            label(c, 1218, 708, status, 14, GOLD, True, "right", limit=318)
        elif b.recovery and b.recovery.donor != "-":
            lost = b.recovery.missing - (a.recovery.missing if a.recovery else 0)
            if lost or b.recovery.stage not in ("Restored", "Idle"):
                label(c, 1218, 708, f"{b.recovery.donor}   /   {b.recovery.stage}   ·   {lost}m missing this sol",
                      14, GOLD, True, "right", limit=318)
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
            ("06    Recovery   /   P      ·      Lifeline   /   L      ·      Dispatch   /   D",
             "P compares salvage and food training. L lets you strand a robot or review rescues.",
             "D compares moving cargo and rescuing the robot. You can enable drive wear there too.")]):
            y = 204+i*85
            label(c, 317, y, title, 16, GOLD, True)
            label(c, 317, y+24, a, 16, PALE)
            label(c, 317, y+46, b, 16, PALE)

    def plans(self, c):
        self.targets.clear()
        p = self.p
        case, settings, rows = p.plans
        rect(c, 0, 0, WIDTH, HEIGHT, BLACK, alpha=.87)
        rect(c, 65, 38, 1230, 784, PANEL, 14)
        label(c, 105, 91, "Recovery plans", 27, WHITE, True)
        label(c, 345, 89, "REHEARSAL    /    ORDERS AT T1", 14, GOLD, True, mono=True)
        for i, name in enumerate(BRANCHES):
            self.button(c, 815+154*i, 61, 145, 40, name+" control", ("branch", name),
                        p.branch == name, (MINT, BLUE)[i])
        self.button(c, 1140, 61, 114, 40, "Close", ("plans",))
        for i, (title, *_) in enumerate(CASES):
            self.button(c, 105+232*i, 123, 221, 39, title, ("scenario", i), i == case, GOLD, 15)
        label(c, 105, 194, CASES[case][1], 16, WHITE, True)
        label(c, 1254, 194, f"{settings.sols} sol{'s' if settings.sols != 1 else ''}   /   seed {settings.seed}   /   {settings.lag}m each way",
              14, SUB, True, "right")
        xs = (119, 362, 491, 609, 723, 802, 886, 980, 1086, 1163)
        titles = ("ORDER", "DONOR", "RESTORED", "FITTED", "PEOPLE", "FOOD", "WATER", "OFFLINE", "CUTS", "MISSED")
        fields = ("donor", "restored", "panels", "residents", "food", "water", "outage", "cuts", "missed")
        for x, title in zip(xs, titles):
            label(c, x, 236, title, 13, SUB, True, mono=True, align="left" if x < 400 else "centre")
        for i, (key, title) in enumerate(PLANS.items()):
            y = 249+39*i
            row = rows[key, p.branch]
            action = ("plan", key)
            self.targets.append((105, y, 1149, 36, action))
            rect(c, 105, y, 1149, 36, LINE if self.hover == action else LIFT, 6, 1 if i%2 == 0 else .73)
            label(c, xs[0], y+24, title, 16, WHITE, True)
            for x, field in zip(xs[1:], fields):
                value = row[field]
                col = PALE
                if field in ("missed", "cuts"):
                    col = RED if int(value) else MINT
                if field == "restored" and value != "-":
                    value, col = "T"+value, MINT
                if field == "outage":
                    value += "m"
                if field == "donor" and value != "-":
                    col = GOLD
                label(c, x, y+24, "—" if value == "-" else value, 15, col, True,
                      "left" if field == "donor" else "centre", field != "donor")
            label(c, 1235, y+24, "›", 20, GOLD, True, "right")
        label(c, 105, 556, "Select a row to replay it. Fitted counts expansion panels. Cuts and missed meals cover the whole run.", 15, PALE)
        label(c, 105, 583, "The crew try unfinished work first. Training Dex at the workshop costs one panel and lets him move food if Ada stops.", 15, PALE)
        rect(c, 104, 609, 1150, 1, LINE)
        f = p.now
        label(c, 105, 645, "SEND TO CURRENT RUN", 15, BLUE, True, mono=True)
        label(c, 341, 645, f"T{f.t}    /    {p.branch} view", 15, PALE, True)
        state = f.recovery.mode if f.recovery else "Protect"
        policy = {"Protect":"Leave intact", "Reuse":"Crew chooses", "Standby":"Wait for Dex", "GardenOnly":"Garden only", "StillOnly":"Still only"}[state]
        skill = "Not trained" if not f.training else ("Ready" if f.training[0] == f.training[1] else "Training ordered")
        label(c, 1254, 645, f"On Mars    /    {policy}     ·     Dex    /    {skill}", 15, WHITE, True, "right")
        if f.t < p.mission.end:
            for i, (key, title) in enumerate(list(PLANS.items())[:6]):
                self.button(c, 105+193*i, 668, 184, 40, title, ("order", key), False, BLUE, 15)
            label(c, 105, 741, f"Send at T{f.t+1} on both runs. Orders expire after 60 minutes in transit. Leave intact stops new removals.", 15, PALE)
            label(c, 105, 770, "Once a panel is off, the crew keep working on the repair and replacement.", 15, SUB)
        else:
            label(c, 105, 700, "Run complete. Rewind to send an order, or choose a rehearsal above.", 17, PALE)

    def rescues(self, c):
        self.targets.clear()
        case, settings, rows = self.p.rescue_trials
        rect(c, 0, 0, WIDTH, HEIGHT, BLACK, alpha=.87)
        rect(c, 65, 38, 1230, 784, PANEL, 14)
        label(c, 105, 91, "Compare rescue policies", 27, WHITE, True)
        label(c, 520, 89, "FULL REPLAYS    /    ORDERS SENT AT T1", 14, GOLD, True, mono=True)
        self.button(c, 1105, 61, 149, 40, "Back to Lifeline", ("rescue_trials",), size=15)
        for i, (title, *_) in enumerate(RESCUES):
            self.button(c, 105+193*i, 123, 184, 39, title, ("scenario", i), i == case, GOLD, 15)
        label(c, 105, 202, RESCUES[case][1], 16, WHITE, True)
        length = f"{settings.sols} sol{'s' if settings.sols > 1 else ''}"
        label(c, 1254, 202, f"{length}   /   seed {settings.seed}   /   {settings.lag}m each way", 14, SUB, True, "right")
        xs = (120, 280, 408, 492, 587, 674, 762, 860, 962, 1056, 1155)
        titles = ("POLICY", "CONTROL", "SAVED", "OPEN", "LOST", "PACK", "FITTED", "PEOPLE", "OUTAGE", "CUTS", "MISSED")
        fields = ("saved", "open", "lost", "spent", "panels", "residents", "outage", "cuts", "missed")
        for x, title in zip(xs, titles):
            label(c, x, 253, title, 13, SUB, True, mono=True, align="left" if x < 400 else "centre")
        for i, (key, title) in enumerate(POLICIES.items()):
            for j, branch in enumerate(BRANCHES):
                y = 267+122*i+51*j
                row = rows[key, branch]
                action = ("rescue_run", key, branch)
                self.targets.append((105, y, 1149, 47, action))
                rect(c, 105, y, 1149, 47, LINE if self.hover == action else LIFT, 6, 1 if j == 0 else .73)
                label(c, xs[0], y+30, title, 16, WHITE, True)
                label(c, xs[1], y+30, branch, 16, (MINT, BLUE)[j], True)
                for x, field in zip(xs[2:], fields):
                    value, colour = row[field], PALE
                    if field in ("missed", "cuts", "open"):
                        colour = RED if int(value) else MINT
                    if field in ("lost", "outage"):
                        value += "m"
                    label(c, x, y+30, value, 16, colour, True, "centre", True)
                label(c, 1232, y+30, "›", 20, GOLD, True, "right")
        label(c, 105, 663, "Select a row to watch that run. Press L to inspect what the crew knew at each decision.", 17, WHITE, True)
        label(c, 105, 703, "Lost adds up the minutes each robot spent stranded. Pack counts charge spent by rescuers. Outage counts site downtime.", 15, PALE)
        label(c, 105, 733, "Every row keeps the same weather and timed inputs, apart from the T1 rescue order. These results are hidden from the crew.", 15, PALE)
        if not any(cmd.startswith("strand-") for _, cmd in settings.inputs):
            label(c, 105, 779, "No breakdowns scheduled. Choose a case above or strand a worker in Lifeline.", 15, GOLD, True)
