"""Immediate mode drawing and hit targets. All times are replay timestamps."""
from basin import Basin, COLOURS
from mission import BRANCHES, PRESETS
from paint import (BLACK, BG, PANEL, LIFT, LINE, WHITE, PALE, SUB, MINT, GOLD,
                   RED, BLUE, dot, line, rect, label)

WIDTH, HEIGHT = 1360, 860
TRACK_X, TRACK_W = 304, 642
SOURCES = {"Risk": RED, "Lab": GOLD, "Local": MINT, "Mars": MINT, "Earth": BLUE, "Gate": GOLD,
           "Grid": GOLD, "Policy": RED, "Link": BLUE, "Mechanical": RED, "Adapter": RED}
KNOBS = (("lag", "One-way delay", 0, 20), ("fault", "Fault minute", 0, 152),
         ("reserve", "Reserve min", 0, 48), ("repair", "Repair work", 1, 32))


class Console:
    def __init__(self, player):
        self.p = player
        self.map = Basin()
        self.targets = []
        self.cursor = (-1, -1)
        self.hover = None

    def hit(self, x, y):
        for a, b, w, h, action in reversed(self.targets):
            if a <= x < a+w and b <= y < b+h:
                return action
        return None

    def button(self, c, x, y, w, h, text, action, active=False, colour=GOLD, size=14):
        self.targets.append((x, y, w, h, action))
        hover = action == self.hover
        rect(c, x, y, w, h, colour if active else (LINE if hover else LIFT), 6)
        label(c, x+w/2, y+h/2+size*.34, text, size, BLACK if active else PALE, True, "centre")

    def draw(self, c):
        self.targets.clear()
        rect(c, 0, 0, WIDTH, HEIGHT, BG)
        self.header(c)
        c.save()
        c.translate(16, 70)
        points = self.map.draw(c, self.p)
        for name, (x, y) in points.items():
            self.targets.append((x-6, y+31, 44, 60, ("select", name)))
        self.map_caption(c)
        c.restore()
        self.button(c, 32, 86, 133, 31, "Compare B1", ("compare",), self.p.compare, GOLD, 14)
        self.controls(c)
        self.comparison(c)
        self.telemetry(c)
        self.log(c)
        self.commands(c)
        self.experiment(c)
        if self.p.help:
            self.guide(c)
        elif self.p.trials:
            self.presets(c)

    def header(self, c):
        p = self.p
        dot(c, 38, 35, 17, 0xEB8049)
        for i in range(3):
            line(c, BG, 2, (19, 43+i*5), (57, 30+i*5))
        dot(c, 55, 17, 3.5, GOLD)
        label(c, 69, 42, "RED RELAY", 24, WHITE, True)
        rect(c, 216, 20, 1, 30, LINE)
        label(c, 235, 33, "Kestrel Basin", 16, WHITE, True)
        label(c, 235, 51, "MARS   /   LANDING TRIAL", 11, SUB, True, mono=True)
        for i, branch in enumerate(BRANCHES):
            self.button(c, 454+157*i, 16, 152, 38, branch+" control", ("branch", branch),
                        p.branch == branch, [MINT, BLUE][i], 15)
        dot(c, 823, 35, 4, MINT)
        label(c, 836, 39, "REPLAY VERIFIED", 12, MINT, True, mono=True)
        self.button(c, 991, 16, 112, 38, "Run again", ("rerun",))
        self.button(c, 1111, 16, 113, 38, "Trials", ("trials",))
        self.button(c, 1232, 16, 112, 38, "Guide   ?", ("help",))

    def map_caption(self, c):
        p, f = self.p, self.p.now
        rect(c, 16, 491, 928, 54, BLACK, 8, .93)
        colour = COLOURS[p.selected]
        label(c, 33, 514, p.selected.upper(), 16, colour, True)
        r = f.units[p.selected]
        label(c, 33, 533, f"{r.energy}/{p.mission.capacity} PWR", 11, PALE, True, mono=True)
        label(c, 131, 514, r.job, 16, WHITE, True)
        label(c, 131, 533, f"Load  /  {r.load}", 13, SUB)
        rect(c, 272, 502, 1, 32, LINE)
        label(c, 292, 514, f"Battery B1   /   {f.cell}", 15, GOLD, True)
        label(c, 292, 533, f"{f.charge} power remaining", 13, PALE)
        rect(c, 483, 502, 1, 32, LINE)
        notes = [(t, ch, s) for frame in p.frames[:f.t+1] for t, ch, s in frame.notes
                 if ch in ("Local", "Risk", "Policy", "Mechanical", "Gate", "Grid", "Lab", "Link", "Adapter", "Mars")]
        if notes:
            t, ch, s = notes[-1]
            label(c, 500, 512, f"T{t:03}   /   {ch.upper()}", 12, SOURCES.get(ch, MINT), True, mono=True)
            label(c, 500, 533, s.split(" Reserve ")[0], 15, WHITE, True, limit=426)
        else:
            label(c, 500, 512, "OBJECTIVE   /   T128", 12, MINT, True, mono=True)
            label(c, 500, 533, "Commission the habitat with 98 water in reserve.", 15, WHITE, True)

    def controls(self, c):
        p, m = self.p, self.p.mission
        rect(c, 16, 641, 960, 68, PANEL, 8)
        self.button(c, 28, 656, 75, 38, "Pause" if p.playing else "Play", ("play",), True)
        for i, text in enumerate(("−1", "+1", f"{p.speed}×")):
            self.button(c, 109+i*45, 656, 40, 38, text, (("prev", "next", "speed")[i],))
        label(c, 254, 680, f"T{p.now.t:03}", 15, WHITE, True, mono=True)
        pos = lambda t: TRACK_X + TRACK_W*t/m.end
        self.targets.append((TRACK_X-5, 645, TRACK_W+10, 61, ("seek",)))
        rect(c, TRACK_X, 673, TRACK_W, 5, LINE, 2)
        rect(c, TRACK_X, 673, pos(p.time)-TRACK_X, 5, MINT, 2)
        for f in p.frames:
            if f.notes:
                rect(c, pos(f.t)-1, 669, 2, 13, SUB)
        for t, cmd in p.settings.inputs:
            dot(c, pos(t), 676, 4, BLUE if cmd in ("water", "shelter") else GOLD)
        if p.settings.fault:
            x = pos(p.settings.fault)
            rect(c, x-1, 664, 2, 21, RED)
            label(c, min(904, max(344, x)), 660, f"Fault T{p.settings.fault}", 12, RED, True, "centre")
        x = pos(m.arrival)
        rect(c, x-1, 668, 2, 20, GOLD)
        label(c, x, 701, f"Arrival T{m.arrival}", 12, GOLD, True, "centre")
        label(c, 946, 701, f"T{m.end}", 12, SUB, True, "right")
        dot(c, pos(p.time), 675, 8, WHITE)
        if self.hover == ("seek",):
            tx = self.cursor[0]
            rect(c, tx-24, 644, 48, 21, BLACK, 4)
            label(c, tx, 659, f"T{self.seek_time(tx)}", 12, WHITE, True, "centre")

    def seek_time(self, x):
        return max(0, min(self.p.mission.end, round((x-TRACK_X)/TRACK_W*self.p.mission.end)))

    def comparison(self, c):
        p, m = self.p, self.p.mission
        rect(c, 16, 720, 960, 124, PANEL, 8)
        lag = self.hover[1] if self.hover and self.hover[0] == "lag" else p.settings.lag
        label(c, 32, 745, f"FORECAST  T{m.arrival}", 13, PALE, True, mono=True)
        label(c, 211, 745, "WATER", 12, SUB, True, mono=True)
        label(c, 290, 745, "HAB LIVE", 12, SUB, True, mono=True)
        label(c, 391, 745, "LANDING", 12, SUB, True, mono=True)
        rect(c, 500, 736, 1, 92, LINE)
        label(c, 520, 745, "LANDING BY LINK DELAY", 13, PALE, True, mono=True)
        label(c, 953, 745, f"Preview   {lag} min each way", 13, GOLD, True, "right")
        for i, name in enumerate(BRANCHES):
            y = 757 + i*33
            ok, water, hab = m.trials[name, lag]
            colour = MINT if ok else RED
            if name == p.branch:
                rect(c, 27, y, 459, 30, LIFT, 5)
                rect(c, 27, y, 4, 30, [MINT, BLUE][i], 2)
            self.targets.append((27, y, 459, 30, ("branch", name)))
            label(c, 41, y+20, name+" control", 15, WHITE, True)
            label(c, 211, y+20, water, 15, PALE, True, mono=True)
            label(c, 290, y+20, "T"+hab if hab != "-" else "—", 15, PALE, True, mono=True)
            label(c, 391, y+20, "Cleared" if ok else "Missed", 15, colour, True)
            for n in range(21):
                x = 520 + 20.7*n
                if n == lag:
                    rect(c, x-2, y+1, 22, 29, WHITE, 3)
                rect(c, x, y+3, 18, 25, MINT if m.trials[name, n][0] else RED, 2,
                     1 if n == lag else .68)
                if i:
                    self.targets.append((x-1, 756, 21, 80, ("lag", n)))
                    if n % 5 == 0:
                        label(c, x+9, 836, str(n), 11, SUB, True, "centre")

    def telemetry(self, c):
        p, f = self.p, self.p.now
        rect(c, 990, 70, 354, 121, PANEL, 8)
        label(c, 1006, 94, "LIVE TELEMETRY", 13, PALE, True, mono=True)
        label(c, 1328, 94, f"T{f.t:03}  /  {p.branch.upper()}", 12, SUB, True, "right", True)
        for i, (title, val, col) in enumerate([
                ("Water", f"{f.water}/{p.mission.goal}", BLUE),
                ("Habitat", f"{f.stage}/4", MINT),
                ("Reserve", f"{f.reserve} min", GOLD)]):
            x = 1006 + 112*i
            label(c, x, 117, title, 13, SUB)
            label(c, x, 143, val, 21, col, True)
        line(c, LINE, 1, (1006, 154), (1328, 154))
        status = f"Purge {f.purge}m" if f.purge else f"Pump on {f.power.lower()}"
        label(c, 1006, 178, status, 14, RED if f.purge else PALE, True)
        label(c, 1328, 178, f"Lost {f.dry} min  /  {f.vented} vented", 13, SUB, False, "right")

    def log(self, c):
        p = self.p
        rect(c, 990, 201, 354, 192, PANEL, 8)
        label(c, 1006, 226, "MISSION LOG", 13, PALE, True, mono=True)
        events = [e for f in p.frames[:p.now.t+1] for e in f.notes][::-1]
        offset = min(p.scroll, max(0, len(events)-1))
        label(c, 1256, 226, f"{offset+1 if events else 0} / {len(events)}", 12, SUB, True, "right", True)
        for i, sym in enumerate(("−", "+")):
            self.button(c, 1265+35*i, 208, 29, 24, sym, (("older", "newer")[i],))
        if not events:
            label(c, 1006, 264, "One battery. Two ways to respond.", 16, WHITE, True)
            for i, s in enumerate(("Ada is delivering power to the habitat.",
                                   "If the feeder fails, the pump may need",
                                   "that battery first. Watch who turns back.",
                                   "Switch crews at any point to compare.")):
                label(c, 1006, 290+22*i, s, 14, PALE)
        y = 251
        for t, source, msg in events[offset:]:
            lines = []
            words = msg.split()
            while words:
                text = words.pop(0)
                while words and len(text) + len(words[0]) < 40:
                    text += " " + words.pop(0)
                lines.append(text)
            if y + 17*len(lines) > 385:
                break
            self.targets.append((1006, y-12, 320, 18*(1+len(lines)), ("jump", t)))
            label(c, 1006, y, f"T{t:03}   /   {source.upper()}", 12, SOURCES.get(source, SUB), True, mono=True)
            for s in lines:
                y += 17
                label(c, 1006, y, s, 14, WHITE)
            y += 23

    def commands(self, c):
        p, f = self.p, self.p.now
        rect(c, 990, 403, 354, 104, PANEL, 8)
        label(c, 1006, 428, "SEND FROM EARTH", 13, BLUE, True, mono=True)
        label(c, 1328, 428, f"ETA T{f.t+1+p.settings.lag}  /  {f.priority}", 13, PALE, True, "right")
        if f.t == p.mission.end:
            self.button(c, 1006, 439, 322, 42, "End of trial   /   Rewind", ("start",))
            return
        self.button(c, 1006, 439, 157, 33, "Protect water", ("order", "water"))
        self.button(c, 1171, 439, 157, 33, "Reserve for hab", ("order", "shelter"))
        label(c, 1006, 494, f.mail or "No orders or alarms in transit", 13,
              BLUE if f.mail else SUB, limit=322)

    def experiment(self, c):
        p = self.p
        rect(c, 990, 517, 354, 327, PANEL, 8)
        label(c, 1006, 542, "EXPERIMENT", 13, GOLD, True, mono=True)
        label(c, 1328, 542, "Both crews   /   instant", 13, SUB, True, "right")
        for i, (key, text, lower, upper) in enumerate(KNOBS):
            x, y = 1006+(i%2)*168, 565+(i//2)*65
            val = getattr(p.settings, key)
            label(c, x, y, text, 14, PALE)
            self.button(c, x, y+7, 36, 29, "−", ("adjust", key, max(val-1, lower)))
            label(c, x+77, y+28, str(val) if val or key != "fault" else "Off", 16, WHITE, True, "centre", True)
            self.button(c, x+118, y+7, 36, 29, "+", ("adjust", key, min(val+1, upper)))
        line(c, LINE, 1, (1006, 681), (1328, 681))
        label(c, 1006, 702, "Select worker   /   toggle service", 13, SUB)
        self.button(c, 1246, 686, 82, 22, f"Undo ({len(p.settings.inputs)})", ("undo",), size=12)
        for i, (name, unit) in enumerate(p.now.units.items()):
            x, y = 1006, 714+i*31
            self.button(c, x, y, 57, 26, name, ("select", name), name==p.selected, COLOURS[name], 13)
            label(c, x+67, y+18, unit.job, 14, PALE, limit=155)
            if p.now.t == p.mission.end:
                continue
            self.button(c, x+229, y, 93, 26, "Take offline" if unit.online else "Restore",
                        ("service", name), not unit.online, RED, 13)

    def presets(self, c):
        self.targets.clear()
        rect(c, 0, 0, WIDTH, HEIGHT, BLACK, alpha=.8)
        rect(c, 304, 120, 752, 620, PANEL, 14)
        label(c, 338, 169, "Choose a trial", 27, WHITE, True)
        label(c, 338, 198, "A new trial replaces the current settings and timed inputs.", 16, PALE)
        self.button(c, 932, 139, 90, 37, "Close", ("trials",))
        for i, (name, description, _) in enumerate(PRESETS):
            y = 220 + 72*i
            self.button(c, 338, y, 220, 57, name, ("preset", i), i == 0, GOLD, 16)
            label(c, 577, y+34, description, 14, WHITE)
        label(c, 338, 682, "CURRENT INPUTS   /   BOTH CREWS", 12, GOLD, True, mono=True)
        s = self.p.settings
        schedule = "    ".join(f"T{t} {cmd}" for t, cmd in sorted(s.inputs, key=lambda e: e[0]))
        label(c, 338, 711, schedule or "No service changes or HQ orders.", 15, PALE, limit=665)

    def guide(self, c):
        self.targets.clear()
        rect(c, 0, 0, WIDTH, HEIGHT, BLACK, alpha=.8)
        rect(c, 320, 117, 720, 626, PANEL, 14)
        label(c, 356, 169, "Before the crew arrives", 27, WHITE, True)
        self.button(c, 918, 139, 88, 37, "Close", ("help",))
        for i, (title, a, b) in enumerate([
            ("01    The landing window",
             "At T128, the feeder and pump must work, the habitat must be live,",
             "and at least 98 water must remain. The clock continues to T152."),
            ("02    Follow battery B1",
             "Kit needs B1 to weld the walls. Dex supplies ore for two panels.",
             "Sol repairs the line. If the pump trips, it vents up to 16 water."),
            ("03    Compare two crews",
             "Both crews repair and shut down safely. Only Local can reroute B1",
             "before Earth hears the alarm and sends the same order back."),
            ("04    Intervene",
             "HQ orders travel one way. A habitat order recalls an uninstalled cell.",
             "Lab edits affect both runs. Service changes start next minute."),
            ("05    Look ahead",
             "The table forecasts arrival. Hover over the bars to preview each",
             "delay. Click to set it. Compare B1 marks the other crew’s battery."),
            ("06    Replay",
             "Space plays or pauses. Arrows step, Tab swaps crews, R restarts.",
             "Drag the timeline. Scroll the log or click an event to revisit it.")]):
            y = 212 + i*84
            label(c, 356, y, title, 16, GOLD, True)
            label(c, 356, y+24, a, 16, PALE)
            label(c, 356, y+46, b, 16, PALE)
