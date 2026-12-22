"""Paired full replays above, current Mars telemetry and live controls below."""
from basin import COLOURS
from console import HEIGHT, WIDTH
from mission import BRANCHES
from paint import BLACK, BLUE, GOLD, LIFT, LINE, MINT, PALE, PANEL, RED, SUB, WHITE, label, rect
from tour import CARE, DISPATCH_CASES, ROUTES


def draw_dispatch(view, c):
    p = view.p
    case, schedule, rows, wear = p.dispatch
    view.targets.clear()
    rect(c, 0, 0, WIDTH, HEIGHT, BLACK, alpha=.87)
    rect(c, 58, 28, 1244, 804, PANEL, 14)
    label(c, 93, 80, "Dispatch", 28, WHITE, True)
    label(c, 262, 77, "FULL REPLAYS   /   ORDERS SENT AT T1", 14, GOLD, True, mono=True)
    for j, name in enumerate(BRANCHES):
        view.button(c, 848+j*144, 49, 134, 40, name+" control", ("branch", name),
                    p.branch == name, (MINT, BLUE)[j], 15)
    view.button(c, 1142, 49, 122, 40, "Close", ("dispatch",))
    stride = 1176 // len(DISPATCH_CASES)
    for i, (title, *_) in enumerate(DISPATCH_CASES):
        view.button(c, 93+stride*i, 108, stride-7, 36, title, ("compare_dispatch", i), case == i, GOLD, 15)
    label(c, 93, 178, DISPATCH_CASES[case][1], 16, WHITE, True)
    length = str(schedule.sols) + (" sol" if schedule.sols == 1 else " sols")
    label(c, 1264, 178, f"{length}   /   seed {schedule.seed}   /   {schedule.lag}m each way",
          14, PALE, True, "right")
    fields = ("delivered", "saved", "lost", "services", "failures", "power",
              "panels", "residents", "outage", "cuts", "missed")
    headings = ("PRIORITY", "DRIVES" if wear else "CONTROL", "LOADS", "SAVED", "LOST", "SERVICE",
                "FAILS", "POWER", "FITTED", "PEOPLE", "OUTAGE", "CUTS", "MISSED")
    # Use the same columns for the two experiments. Without wear both crews
    # fit on screen, with wear the header switches between them.
    xs = (110, 274, 403, 481, 554, 635, 716, 796, 880, 966, 1054, 1132, 1206)
    for x, title in zip(xs, headings, strict=True):
        label(c, x, 215, title, 12, SUB, True, mono=True, align="left" if x < 400 else "centre")
    options = [(key, p.branch) for key in CARE] if wear else [("off", crew) for crew in BRANCHES]
    step, height, baseline = (27, 25, 18) if wear else (36, 33, 22)
    for i, (policy, title) in enumerate(ROUTES.items()):
        for j, (care, branch) in enumerate(options):
            row = rows[policy, care, branch]
            y = 226 + i*84 + j*step
            action = ("play_dispatch", policy, care, branch)
            view.targets.append((93, y, 1171, height, action))
            rect(c, 93, y, 1171, height, LINE if view.hover == action else LIFT, 5, 1 if not j else .75)
            label(c, xs[0], y+baseline, title, 15, WHITE, True)
            label(c, xs[1], y+baseline, CARE.get(care, branch), 14, (MINT, BLUE, GOLD)[j], True)
            for x, field in zip(xs[2:], fields, strict=True):
                value = int(row["spent"])+int(row["service_power"]) if field == "power" else int(row[field])
                col = RED if field in ("missed", "cuts", "failures") and value else PALE
                text = str(value)+("m" if field in ("lost", "outage") else "")
                if field in ("services", "failures") and not wear:
                    text, col = "—", SUB
                label(c, x, y+baseline, text, 15, col, True, "centre", True)
            label(c, 1251, y+baseline, "›", 17, GOLD, True, "right")
    label(c, 93, 499, "Click to replay. Loads counts deliveries after a handoff. Lost adds up minutes stranded. Power covers rescue, delivery and service.", 14, PALE)
    rect(c, 93, 515, 1171, 1, LINE)
    _current(view, c)


def _current(view, c):
    p, f = view.p, view.p.now
    wear = f.wear
    active = wear and wear.active
    label(c, 93, 550, f"CURRENT RUN   /   MARS T{f.t}", 14, GOLD, True, mono=True)
    summary = "Drive wear is off. Travel, dust and loads add wear when enabled."
    if active:
        summary = (f"{wear.completed} serviced   ·   {wear.failures} failures   ·   due at {wear.due}"
                   f"   ·   grid {f.bank}   ·   routine reserve {wear.reserve}")
    label(c, 385, 550, summary, 15, PALE, True)
    view.button(c, 1090, 527, 174, 32, "View decisions   L", ("lifeline",), size=14)
    for i, (name, unit) in enumerate(f.units.items()):
        x = 93 + 295*i
        rect(c, x, 569, 286, 81, LIFT, 7)
        label(c, x+14, 594, name, 17, COLOURS[name], True)
        job = unit.job
        if name in f.sos:
            job = "Stranded"
        elif active and name == wear.bay:
            job = f"Service  {wear.progress}/{wear.service}"
        label(c, x+272, 594, job, 15, WHITE, True, "right", limit=190)
        if active:
            count = wear.used[name]
            col = RED if count >= wear.limit else GOLD if count >= wear.due else MINT
            rect(c, x+15, 605, 256, 5, LINE, 2)
            if count:
                rect(c, x+15, 605, 256*count/wear.limit, 5, col, 2)
            rect(c, x+15+256*wear.due/wear.limit, 602, 2, 11, GOLD)
            label(c, x+14, 636, f"Wear  {count}/{wear.limit}", 14, col, True)
        else:
            label(c, x+14, 632, f"{unit.energy} power", 14, PALE, True)
        label(c, x+272, 636 if active else 632, unit.load, 14, PALE, True, "right")
    if f.t == p.mission.end:
        label(c, 93, 713, "Run complete. Rewind to change the orders, or replay a row above.", 17, PALE, True)
        return
    label(c, 93, 685, "SEND FROM EARTH", 14, BLUE, True, mono=True)
    label(c, 612, 685, f"{p.settings.lag}m one way   ·   60m expiry", 14, PALE, True, "right")
    for i, (key, title) in enumerate(ROUTES.items()):
        mode = {"triage": "Triage", "relay": "Relay", "cargo-first": "Cargo"}[key]
        view.button(c, 93+i*177, 700, 168, 35, title, ("order", key), f.policy == mode, BLUE, 15)
    label(c, 93, 766, "Robot first uses Triage. Let crew decide weighs both trips.", 15, PALE)
    label(c, 93, 792, "Cargo first prefers an eligible transfer. L shows the forecast.", 15, PALE)
    rect(c, 650, 673, 1, 123, LINE)
    if active:
        label(c, 683, 685, "DRIVE SERVICE   /   SEND FROM EARTH", 14, BLUE, True, mono=True)
        for i, (key, title) in enumerate(CARE.items()):
            view.button(c, 683+i*177, 700, 168, 35, title, ("order", key), wear.care == key, BLUE, 15)
        label(c, 683, 766, f"Prevent uses one bay, {wear.service} minutes and {wear.service} power per drive.", 15, PALE)
        label(c, 683, 792, "Cover pump adds a repair reserve once the accumulator opens.", 15, PALE)
    else:
        label(c, 683, 685, "EXPERIMENT   /   BOTH CREWS", 14, GOLD, True, mono=True)
        view.button(c, 683, 700, 210, 35, "Enable drive wear", ("order", "wear"), True, GOLD, 15)
        label(c, 683, 766, "Start the counters next minute. Reopen Dispatch to order service.", 15, PALE)
        label(c, 683, 792, "Choose Worn drives above to see seven sols with wear from T1.", 15, PALE)
