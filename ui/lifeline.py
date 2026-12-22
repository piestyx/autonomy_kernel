"""Rescue decisions and their consequences, drawn from the current replay."""
from basin import COLOURS, robot
from console import HEIGHT, WIDTH
from mission import BRANCHES
from paint import (BLACK, BLUE, GOLD, LIFT, LINE, MINT, PALE, PANEL, RED,
                   SUB, WHITE, label, rect)
from tour import POLICIES


def _crew(c, f):
    flight = f.sortie
    for i, (name, unit) in enumerate(f.units.items()):
        x = 105 + i*290
        title, colour = unit.job, WHITE if unit.online else SUB
        if name in f.sos:
            if name not in f.permitted:
                title = "Waiting for HQ"
            elif f.policy == "StandDown":
                title = "Rescue on hold"
            else:
                title = "Stranded"
            colour = RED
        if flight and name == flight.helper:
            title, colour = f"{flight.method} for {flight.victim}", MINT
        if flight and name == flight.victim:
            title = {"Outbound": "Help on the way", "Coupled": "Under tow",
                     "Bench": f"Drive reset   {flight.work}/3",
                     "Jump": f"Restarting   {flight.work}/4"}[flight.phase]
            colour = GOLD
        rect(c, x, 109, 279, 90, LIFT, 7)
        c.save()
        c.translate(x+41, 163)
        c.scale(1.23, 1.23)
        robot(c, 0, 0, name, unit, 1, 0, False)
        c.restore()
        place = f"{unit.road}  +{unit.offset}" if unit.offset else "Foundry"
        label(c, x+83, 135, title, 16, colour, True, limit=184)
        label(c, x+83, 158, place, 15, PALE)
        label(c, x+83, 181, f"{unit.load}   ·   {unit.energy} power", 14, SUB)


def _reviews(view, c):
    p = view.p
    frames, now = p.frames, p.audit or p.now.t
    for x, title, steps in ((923, "Previous decision", range(now-1, -1, -1)),
                            (1094, "Next decision", range(now+1, len(frames)))):
        t = next((i for i in steps if frames[i].assessment and frames[i].assessment.t == i), None)
        if t is None:
            label(c, x+80, 239, title, 14, SUB, True, "centre")
        else:
            view.button(c, x, 218, 160, 32, title, ("jump", t))


def _standby(c, p):
    label(c, 105, 239, "RESCUE   /   NO DECISION YET", 14, GOLD, True, mono=True)
    if p.now.sos and p.now.policy == "StandDown":
        title = "Stand down is in force. Send Triage or Rapid to start a rescue."
    elif p.now.sos:
        title = f"Waiting for rescue authority for {', '.join(p.now.sos)}."
    else:
        title = "What happens if a worker breaks down on the way home?"
    label(c, 105, 282, title, 20, WHITE, True)
    for i, (head, a, b, d) in enumerate((
            ("Wait", "Local control can act immediately.",
             "Earth control needs a reply first.", "A blackout stops the radio clock."),
            ("Tow", "An empty worker can hitch up",
             "and pull the robot to the foundry.", "The load stays with the robot."),
            ("Boost", "A qualified worker can restart",
             "the robot in the field, using power", "from their own pack."))):
        x = 105 + 389*i
        rect(c, x, 313, 371, 174, LIFT, 8)
        label(c, x+21, 354, head, 21, (GOLD, BLUE, MINT)[i], True)
        for j, text in enumerate((a, b, d)):
            label(c, x+21, 392+28*j, text, 16, PALE)
    label(c, 105, 534, "When a call comes in, compare each rescue with leaving the robot where it stopped.", 17, WHITE, True)
    label(c, 105, 566, "Open Compare policies to see what pulling a worker off a repair or a delivery can cost.", 16, PALE)


def _forecast(view, c, a):
    p = view.p
    heading = "PINNED" if p.audit else "LATEST"
    label(c, 105, 239, f"{heading} DECISION   /   T{a.t}", 14, GOLD, True, mono=True)
    label(c, 356, 239, f"160 min forecast to T{a.t+159}. Dust held steady. No new incidents or orders.", 14, PALE)
    # New alarms and orders arrive before dispatch. The resource balances
    # available for the decision are those at the end of the previous tick.
    at, stores = p.frames[a.t], p.frames[a.t-1]
    label(c, 105, 277, f"{at.policy}   /   {a.reason}", 17, WHITE, True, limit=670)
    status = ", ".join(at.faults)+" offline" if at.faults else "No site faults"
    label(c, 1254, 277, f"{status}   ·   {stores.water} water   ·   {stores.food} food   ·   {stores.bank} grid power",
          14, PALE, True, "right", limit=455)
    xs = (393, 502, 633, 770, 889, 1000)
    label(c, 120, 310, "HELPER  /  SOS", 13, SUB, True, mono=True)
    label(c, 274, 310, "METHOD", 13, SUB, True, mono=True)
    for x, head in zip(xs, ("BACK IN", "POWER USED", "WATER CUTS", "MEALS SHORT", "OUTAGE", "PEOPLE")):
        label(c, x, 310, head, 13, SUB, True, "centre", True)
    label(c, 1084, 310, "DECISION", 13, SUB, True, mono=True)
    wait = a.rows[0]
    # Up to nine rows if Sol and a workshop-trained Kit can each help two robots.
    step = min(44, (216 if p.audit else 249)//len(a.rows))
    for i, row in enumerate(a.rows):
        y = 320 + step*i
        baseline = y + step//2 + 4
        chosen = row.verdict in ("Wait", "Send")
        colour = GOLD if row is wait else MINT
        rect(c, 105, y, 1149, step-3, colour if chosen else LIFT, 5,
             .12 if chosen else (1 if i % 2 == 0 else .72))
        if chosen:
            rect(c, 105, y, 4, step-3, colour, 2)
        if row is wait:
            label(c, 120, baseline, "No dispatch", 15, PALE, True)
        else:
            label(c, 120, baseline, row.helper, 15, COLOURS[row.helper], True)
            label(c, 166, baseline, "→", 16, PALE, mono=True)
            label(c, 198, baseline, row.victim, 15, COLOURS[row.victim], True)
        label(c, 274, baseline, row.method, 15, WHITE, True)
        figures = (f"{row.eta}m" if row.eta else "—", row.energy, row.cuts, row.missed,
                   f"{row.outage}m", row.residents)
        # Compare projected harm with waiting. More residents reverses the sign.
        changes = (0, 0, row.cuts-wait.cuts, row.missed-wait.missed,
                   row.outage-wait.outage, wait.residents-row.residents)
        for x, value, change in zip(xs, figures, changes):
            col = RED if change > 0 else MINT if change < 0 else PALE
            label(c, x, baseline, str(value), 15, col, True, "centre", True)
        verdict = colour if chosen else SUB if row is wait or row.verdict == "Safe" else RED
        text = "Baseline" if row is wait and not chosen else row.verdict
        label(c, 1084, baseline, text, 15, verdict, True, limit=157)
    _outcome(view, c, a, 324 + step*len(a.rows), xs)
    if len(a.rows) == 1:
        label(c, 105, 461, "Rescuers need an empty cargo bay. Workers already carrying a load stay on their route.", 16, WHITE, True)
    if len(a.rows) <= 3:
        label(c, 105, 534, "A tow brings the robot and its cargo back to the foundry for a three-minute drive reset.", 15, PALE)
        label(c, 105, 562, "A boost costs 16 power on site and passes up to 12 to the stranded robot. Sol can do it. Kit needs the workshop.", 15, PALE)
    if len(a.rows) <= 4 and not p.audit:
        label(c, 105, 590, "Green and red mark improvements and losses against waiting. The replay includes later events.", 15, SUB)


def _milestones(frames, start, end):
    """Show what happened after the decision, even if another call took priority."""
    for t in range(start+1, end+1):
        before, after = frames[t-1], frames[t]
        for name in after.sos:
            if name not in before.sos:
                yield f"T{t}  SOS from {name}"
        old, new = before.sortie, after.sortie
        if after.saved > before.saved and old:
            yield f"T{t}  {old.victim} back"
        if new and (not old or old.helper != new.helper or old.victim != new.victim):
            yield f"T{t}  {new.helper} to {new.victim}"


def _outcome(view, c, a, y, xs):
    # Stop at the replay clock, including any later rescue or manual intervention.
    p = view.p
    start = p.frames[a.t-1]
    end = p.frames[min(p.now.t, a.t+159)]
    target = next((row.victim for row in a.rows if row.verdict == "Send"), None)
    back = "—"
    if target:
        back = next((f"{t-start.t}m" for t in range(a.t, end.t+1)
                     if p.frames[t].units[target].online), "—")
    rect(c, 105, y, 1149, 1, LINE)
    label(c, 120, y+27, f"REPLAY  {end.t-start.t}/160m  ·  {end.saved-start.saved} SAVED", 14, BLUE, True, mono=True)
    actual = (back, end.spent-start.spent, end.ration-start.ration, end.hungry-start.hungry,
              f"{end.lost-start.lost}m", end.residents)
    for x, value in zip(xs, actual):
        label(c, x, y+27, str(value), 15, BLUE, True, "centre", True)
    if p.audit:
        view.button(c, 1075, y+6, 179, 32, f"Back to T{a.t}", ("jump", a.t))
        changes = "     /     ".join(_milestones(p.frames, a.t, end.t))
        label(c, 105, 601, "IN REPLAY", 14, BLUE, True, mono=True)
        label(c, 208, 601, changes or "No further calls, dispatches or rescues in this window.",
              15, PALE, True, limit=1046)
    else:
        title = "Check to end" if p.mission.end < a.t+159 else "Check outcome"
        view.button(c, 1075, y+6, 179, 32, title, ("audit", a.t), True, BLUE)


def _controls(view, c):
    p, f = view.p, view.p.now
    rect(c, 105, 620, 1149, 1, LINE)
    if f.t == p.mission.end:
        label(c, 105, 682, "Run complete", 20, WHITE, True)
        label(c, 105, 722, "Revisit a decision or rewind to send an order or simulate a breakdown.", 16, PALE)
        return
    label(c, 105, 655, "SEND FROM EARTH", 14, BLUE, True, mono=True)
    delay = "Blackout" if f.blackout else f"{p.settings.lag} min one way"
    label(c, 700, 655, f"{delay}   ·   Orders expire in 60 min", 14, PALE, align="right")
    for i, (cmd, title) in enumerate(POLICIES.items()):
        active = f.policy.lower() == cmd.replace("-", "")
        view.button(c, 105+i*202, 673, 191, 39, title, ("order", cmd), active, BLUE, 15)
    label(c, 105, 746, "Triage protects supplies, repairs and arrivals. Rapid picks the fastest rescue.", 15, PALE)
    label(c, 105, 774, "Stand down stops new rescues. The highlighted policy is in force on Mars.", 15, PALE)
    sent = next((msg for _, ch, msg in reversed(f.notes) if ch == "Link" and msg.startswith("HQ sent")), None)
    if sent or f.mail:
        label(c, 105, 800, sent or f.mail, 14, BLUE, True, limit=595)
    rect(c, 733, 644, 1, 139, LINE)
    label(c, 768, 655, "SIMULATE A BREAKDOWN", 14, GOLD, True, mono=True)
    label(c, 1254, 655, f"T{f.t+1}   ·   Both crews", 14, PALE, align="right")
    for i, (name, unit) in enumerate(f.units.items()):
        x = 768 + i*124
        if unit.online:
            view.button(c, x, 673, 114, 39, name, ("order", "strand-"+name.lower()), size=15)
        else:
            label(c, x+57, 698, f"{name} off", 14, SUB, True, "centre")
    label(c, 768, 746, "Strand a worker with their current load and charge.", 15, PALE)
    label(c, 768, 774, "Use Undo in the experiment panel to try a different call.", 15, PALE)


def draw_lifeline(view, c):
    view.targets.clear()
    p, f = view.p, view.p.now
    rect(c, 0, 0, WIDTH, HEIGHT, BLACK, alpha=.87)
    rect(c, 65, 38, 1230, 784, PANEL, 14)
    label(c, 105, 91, "Lifeline", 27, WHITE, True)
    label(c, 229, 88, f"MARS  T{f.t}  ·  {f.saved} SAVED  ·  {f.spent} POWER USED",
          14, GOLD, True, mono=True)
    view.button(c, 623, 61, 172, 40, "Compare policies", ("rescue_trials",), True, GOLD)
    for i, name in enumerate(BRANCHES):
        view.button(c, 815+154*i, 61, 145, 40, name+" control", ("branch", name),
                    p.branch == name, (MINT, BLUE)[i])
    view.button(c, 1140, 61, 114, 40, "Close", ("lifeline",))
    _crew(c, f)
    _reviews(view, c)
    decision = p.frames[p.audit].assessment if p.audit else f.assessment
    if decision:
        _forecast(view, c, decision)
    else:
        _standby(c, p)
    _controls(view, c)
