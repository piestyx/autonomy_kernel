"""Playback and a journal indexed by replay minute. All counts come from Rust."""
from bisect import bisect_right
from dataclasses import dataclass, field, replace
from csv import DictReader
from sys import intern
import subprocess

from mission import BRANCHES, ROOT, Player


@dataclass
class Schedule:
    sols: int = 7
    seed: int = 1
    lag: int = 9
    calm: bool = False
    inputs: list = field(default_factory=list)
    colony = False

    def arguments(self, mode="--frames"):
        args = [mode, "--sols", str(self.sols), "--seed", str(self.seed),
                "--lag", str(self.lag)]
        if self.calm:
            args.append("--calm")
        for t, change in self.inputs:
            args.extend(("--at", f"{t}:{change}"))
        return args


@dataclass(slots=True)
class Robot:
    road: str
    offset: int
    load: str
    energy: int
    online: bool
    job: str


@dataclass(slots=True)
class Site:
    stage: int
    built: int
    need: int
    stock: int
    weld: int

    @property
    def active(self):
        return self.stage == 3


@dataclass(slots=True)
class Recovery:
    mode: str
    donor: str
    stage: str
    progress: int
    need: int
    since: int
    taken: int
    missing: int
    removed: int


@dataclass(slots=True)
class Flight:
    helper: str
    victim: str
    method: str
    phase: str
    work: int


@dataclass(slots=True)
class Proposal:
    helper: str
    victim: str
    method: str
    eta: int
    energy: int
    cuts: int
    missed: int
    outage: int
    residents: int
    verdict: str
    delivery: int = 0
    fitted: int = 0
    back: int = 0


@dataclass(slots=True)
class Assessment:
    t: int
    reason: str
    rows: list = field(default_factory=list)


@dataclass(slots=True)
class Freight:
    source: str
    carrier: str
    load: str
    site: str
    since: int


@dataclass(slots=True)
class DriveWear:
    active: int
    care: str
    due: int
    limit: int
    service: int
    completed: int
    failures: int
    spent: int
    bay: str
    progress: int
    used: dict
    reserve: int


class Frame:
    numbers = ("t water food bank capacity ore panels feed kiln daylight dust blackout seen "
               "lost repairs ration hungry harvested tank work residents larder guard hold").split()
    __slots__ = numbers + ["priority", "faults", "target", "mail", "units", "sites", "notes", "recovery", "training",
                           "policy", "sos", "permitted", "saved", "spent", "down", "sortie", "assessment",
                           "wear", "freight", "transfers", "delivered"]

    def __init__(self, fields, previous):
        for name, val in zip(self.numbers, fields[:len(self.numbers)], strict=True):
            setattr(self, name, int(val))
        self.priority, faults, self.target, self.mail, *workers = fields[len(self.numbers):]
        self.faults = () if faults == "-" else tuple(faults.split(","))
        self.units = {}
        for name, data in zip(("Ada", "Dex", "Kit", "Sol"), workers, strict=True):
            road, offset, load, energy, online, job = data.split(":")
            self.units[name] = Robot(intern(road), int(offset), intern(load), int(energy),
                                     online == "1", intern(job))
        self.training = None
        self.recovery = None
        self.policy = "Triage"
        self.sos = self.permitted = ()
        self.saved = self.spent = self.down = 0
        self.sortie = None
        self.wear = self.freight = None
        self.transfers = self.delivered = 0
        self.assessment = previous.assessment if previous else None
        self.notes = []
        self.sites = previous.sites.copy() if previous else {}

    @property
    def handoff(self):
        stage = self.recovery.stage if self.recovery else "Idle"
        if self.sos:
            stage = (stage, self.sos, self.permitted,
                     (self.sortie.helper, self.sortie.victim, self.sortie.phase) if self.sortie else None)
        if self.freight:
            stage = (stage, self.freight.carrier, self.freight.site, self.freight.since)
        if self.wear and self.wear.active:
            stage = (stage, self.wear.bay, tuple(n for n, count in self.wear.used.items() if count >= self.wear.due))
        dex = self.units["Dex"]
        if self.training and self.training[0] == self.training[1]:
            return stage, "Delivering" if dex.load == "Food" else "Trained"
        return stage, "Training" if self.training and dex.load == "Panel" else None

    @property
    def fitted(self):
        return sum(s.built for s in self.sites.values())

    @property
    def installed(self):
        return self.fitted + (self.recovery.removed if self.recovery else 0)

    @property
    def opens(self):
        return sum(s.active for s in self.sites.values())


class Tour:
    start = 0

    def __init__(self, settings):
        stream = subprocess.check_output(
            ["cargo", "run", "-q", "-p", "settlement", "--", *settings.arguments()],
            cwd=ROOT, text=True)
        self.frames, self.lengths, self.fingerprints = {}, {}, {}
        self.log, self.handoffs = {}, {}
        for line in stream.splitlines():
            tag, *values = line.split("\t")
            if tag == "tour":
                self.sol, self.count, self.capacity, self.floor = map(int, values)
                self.end = self.sol * self.count
            elif tag == "road":
                self.lengths[values[0]] = int(values[1])
            elif tag == "branch":
                branch, = values
                frames = self.frames[branch] = []
                self.log[branch] = []
            elif tag == "frame":
                f = Frame(values, frames[-1] if frames else None)
                frames.append(f)
            elif tag == "site":
                f.sites[values[0]] = Site(*map(int, values[1:]))
            elif tag == "training":
                f.training = tuple(map(int, values))
            elif tag == "recovery":
                f.recovery = Recovery(*values[:3], *map(int, values[3:]))
            elif tag == "wear":
                used = dict(zip(f.units, map(int, values[10:14]), strict=True))
                f.wear = DriveWear(int(values[0]), values[1], *map(int, values[2:8]),
                                   values[8], int(values[9]), used, int(values[14]))
            elif tag == "freight":
                f.freight = Freight(*values[:4], int(values[4]))
            elif tag == "loads":
                f.transfers, f.delivered = map(int, values)
            elif tag == "sos":
                f.policy = values[0]
                f.saved, f.spent, f.down = map(int, values[1:4])
                calls = [call.split(":") for call in values[4:]]
                f.sos = tuple(name for name, _, _ in calls)
                f.permitted = tuple(name for name, _, ok in calls if ok == "1")
            elif tag == "sortie":
                f.sortie = Flight(*values[:4], int(values[4]))
            elif tag == "assessment":
                f.assessment = Assessment(f.t, values[0])
            elif tag == "proposal":
                f.assessment.rows.append(Proposal(*values[:3], *map(int, values[3:9]), values[9], *map(int, values[10:14])))
            elif tag == "note":
                source, text = values
                entry = (f.t, source, text)
                f.notes.append(entry)
                if source not in ("Plant", "Crew", "Earth"):
                    self.log[branch].append(entry)
            elif tag == "verified":
                self.fingerprints[branch], = values
            else:
                raise ValueError(f"Unknown campaign record {tag}")
        for name in BRANCHES:
            if (name not in self.fingerprints or len(self.frames[name]) != self.end+1
                    or any(f.t != i or len(f.sites) != 6 or not self.start <= f.seen <= i
                           for i, f in enumerate(self.frames[name]))):
                raise ValueError("Incomplete campaign replay")
            rows = self.frames[name]
            self.handoffs[name] = [b.t for a, b in zip(rows, rows[1:]) if a.handoff != b.handoff]

    def day(self, t):
        return max(0, (t-1)//self.sol)

    def span(self, day):
        return day*self.sol, (day+1)*self.sol

    def entries(self, name, start, end):
        log = self.log[name]
        return log[bisect_right(log, start, key=lambda e: e[0]):
                   bisect_right(log, end, key=lambda e: e[0])]


class TourPlayer(Player):
    loader = Tour

    def __init__(self, settings):
        super().__init__(settings)
        self.speed = 4
        self.journal = None
        self.plans = None
        self.lifeline = False
        self.audit = None
        self.rescue_trials = None
        self.dispatch = None
        self.events_offset = 0

    @property
    def day(self):
        return self.mission.day(self.now.t)

    def advance(self, seconds):
        super().advance(seconds)
        if self.time >= self.mission.end and self.journal is None:
            self.open_journal(self.day)

    def open_journal(self, day):
        self.playing = False
        self.journal = day
        self.events_offset = 0

    def next_incident(self):
        for f in self.frames[self.now.t+1:]:
            if (any(site not in self.frames[f.t-1].faults for site in f.faults)
                    or any(unit not in self.frames[f.t-1].sos for unit in f.sos)):
                self.seek(f.t)
                return
        self.seek(self.mission.end)

    def extend(self):
        t = self.now.t
        self.journal = None
        if self.settings.sols < 14:
            self.adjust("sols", self.settings.sols+1)
            self.seek(t)
            self.playing = True

    def upcoming_handoff(self):
        times = self.mission.handoffs[self.branch]
        i = bisect_right(times, self.now.t)
        return times[i] if i < len(times) else None

    def next_handoff(self):
        t = self.upcoming_handoff()
        if t is not None:
            self.seek(t)

    def compare_dispatch(self, case):
        self.playing = False
        settings = DISPATCH_CASES[case][2] if case else self.settings
        stream = subprocess.check_output(
            ["cargo", "run", "-q", "-p", "settlement", "--", *settings.arguments("--dispatch")],
            cwd=ROOT, text=True)
        rows = {(row["policy"], row["care"], row["crew"]): row
                for row in DictReader(stream.splitlines(), delimiter="\t")}
        wear = any(cmd == "wear" for _, cmd in settings.inputs)
        modes = CARE if wear else ("off",)
        if set(rows) != {(key, mode, crew) for key in ROUTES for mode in modes for crew in BRANCHES}:
            raise ValueError("Incomplete dispatch comparison")
        self.dispatch = case, settings, rows, wear

    def play_dispatch(self, policy, care, crew):
        case, settings, _, _ = self.dispatch
        player = TourPlayer(dispatch_schedule(settings, policy, care))
        player.select(crew)
        if case:
            _, _, _, t, player.selected = DISPATCH_CASES[case]
            player.speed = 4 if care != "off" else 1
            player.seek(t)
            player.play()
        else:
            player.selected, player.speed = self.selected, self.speed
            player.seek(self.now.t)
        return player

    def rehearse(self, case, rescue=False):
        self.playing = False
        cases, keys, kind, flag = ((RESCUES, POLICIES, "policy", "--rescues") if rescue else
                                   (CASES, PLANS, "plan", "--plans"))
        settings = self.settings if case == 0 else cases[case][2]
        stream = subprocess.check_output(
            ["cargo", "run", "-q", "-p", "settlement", "--", *settings.arguments(flag)],
            cwd=ROOT, text=True)
        rows = {(row[kind], row["crew"]): row
                for row in DictReader(stream.splitlines(), delimiter="\t")}
        if set(rows) != {(key, crew) for key in keys for crew in BRANCHES}:
            raise ValueError(f"Incomplete {kind} comparison")
        if rescue:
            self.rescue_trials = case, settings, rows
        else:
            self.plans = case, settings, rows

    def play_rescue(self, policy, crew):
        case, settings, _ = self.rescue_trials
        player = TourPlayer(rescue_schedule(settings, policy))
        player.select(crew)
        player.selected = RESCUES[case][4] if case else self.selected
        player.speed = (8 if settings.sols > 1 else 2) if case else self.speed
        player.seek(RESCUES[case][3] if case else self.now.t)
        if case:
            player.play()
        return player

    def play_plan(self, plan):
        case, settings, _ = self.plans
        player = TourPlayer(with_plan(settings, plan))
        player.select(self.branch)
        player.selected = CASES[case][4] if case else self.selected
        player.speed = 2 if case else self.speed
        player.seek(CASES[case][3] if case else self.now.t)
        if case:
            player.play()
        return player


# Presets are inputs. Each row in the comparison comes from two new Rust runs.
CASES = [
    ("Current run", "Keep your weather, delay, worker changes and later orders.", None, 0, None),
    ("No spares", "Dex is offline until T800. The drill breaks before the first ore delivery.",
     Schedule(seed=2, inputs=[(1, "-dex"), (800, "+dex")]), 584, "Kit"),
    ("Unfinished nursery", "The pump used the last spare. Kit has already fitted panels at the nursery.",
     Schedule(seed=3, inputs=[(2700, "-dex"), (4765, "+dex")]), 4750, "Kit"),
    ("Ada offline", "Ada goes offline at T7200. There’s food at the garden. Who can move it?",
     Schedule(inputs=[(7200, "-ada")]), 7190, "Dex"),
    ("Both outages", "Fix the drill first. On sol five, Ada stops delivering food.",
     Schedule(seed=2, inputs=[(1, "-dex"), (800, "+dex"), (7200, "-ada")]), 584, "Kit"),
]
PLANS = {"protect": "Leave intact", "reuse": "Crew chooses", "standby": "Wait for Dex",
         "garden-only": "Garden only",
         "still-only": "Still only", "train": "Train Dex", "reuse+train": "Crew chooses + train"}


def with_plan(settings, plan):
    # Match the kernel's rehearsal. Leave all other same-minute inputs in order.
    inputs = [(t, cmd) for t, cmd in settings.inputs if t != 1 or cmd not in PLANS]
    if plan != "protect":
        inputs.extend((1, cmd) for cmd in plan.split("+"))
    return replace(settings, inputs=inputs)


# The comparison is for the operator. Neither dispatch nor Mars forecasts
# get the result of these complete runs.
RESCUES = [
    ("Current run", "Keep this schedule, including any later policy changes.", None, 0, None),
    ("Leaking pump", "Kit breaks down as the pump fails at T511. Can the grid cover both jobs?",
     Schedule(sols=1, seed=33, inputs=[(511, "strand-kit")]), 505, "Kit"),
    ("Last spare", "Kit stops at T620 with the garden panel. The drill still needs a spare.",
     Schedule(sols=1, seed=2, inputs=[(1, "reuse"), (1, "-dex"), (800, "+dex"), (620, "strand-kit")]), 614, "Kit"),
    ("Rescuer down", "Same pump leak. At T668 Ada breaks down too. Who can bring them home?",
     Schedule(sols=1, seed=33, inputs=[(511, "strand-kit"), (668, "strand-ada")]), 657, "Ada"),
    ("Food run", "Ada stops with six meals at T7224. Will the quarters be ready for the next landing?",
     Schedule(inputs=[(7224, "strand-ada")]), 7218, "Ada"),
    ("Seven sols", "Eight breakdowns across seven sols. Start with the pump leak and leave them to it.",
     Schedule(seed=33, inputs=[(511, "strand-kit"), (668, "strand-ada"), (1898, "strand-sol"),
                               (3940, "strand-dex"), (5900, "strand-kit"), (7224, "strand-ada"),
                               (8145, "strand-sol"), (9472, "strand-ada")]), 505, "Kit"),
]
POLICIES = {"stand-down": "Stand down", "triage": "Triage", "rapid": "Rapid"}


def rescue_schedule(settings, policy):
    return dispatch_schedule(settings, policy, "off")


# The seek minute is just where playback starts. Rust always runs from T0.
DISPATCH_CASES = [
    ("Current run", "Keep this run’s weather, link, breakdowns and all later orders.", None, 0, None),
    ("Six meals", "Two settlers are due at T8200. Ada has the food. Dex has only just fitted the rack.",
     Schedule(sols=6, inputs=[(7201, "-ada"), (8144, "+ada"), (8147, "train"), (8183, "strand-ada")]),
     8178, "Ada"),
    ("Pump spare", "Sol has the only spare. The pump is leaking and the next water draw is at T1800.",
     Schedule(sols=2, seed=4, inputs=[(1450, "-dex"), (1685, "-sol"), (1785, "+sol"), (1785, "strand-sol")]),
     1781, "Sol"),
    ("First ore", "The drill has broken. Its replacement needs ore from the crate that Dex is carrying.",
     Schedule(sols=1, seed=2, inputs=[(1, "-dex"), (579, "+dex"), (596, "strand-dex")]), 589, "Dex"),
    ("Worn drives", "Seven sols of hauling. Follow the wear on Dex and Ada as the loads change.",
     Schedule(seed=13, inputs=[(1, "wear")]), 1600, "Dex"),
    ("Bad timing", "Should Dex use the service bay before the next storm? Watch the grid at T1673.",
     Schedule(seed=4, inputs=[(1, "wear")]), 1535, "Dex"),
    ("Three down", "Ada and Dex stop together. Try Cargo first and follow the ore when Kit stops too.",
     Schedule(sols=5, inputs=[(6238, "strand-ada"), (6238, "strand-dex"), (6261, "strand-kit")]),
     6233, "Dex"),
]
ROUTES = {"triage": "Robot first", "relay": "Let crew decide", "cargo-first": "Cargo first"}
CARE = {"run-on": "Run on", "prevent": "Prevent", "cover": "Cover pump"}


def dispatch_schedule(settings, policy, care):
    # Only the T1 standing orders are varied, just as in Rust's --dispatch.
    inputs = [(t, cmd) for t, cmd in settings.inputs
              if t != 1 or (cmd not in POLICIES and cmd not in ROUTES
                            and (care == "off" or cmd not in CARE))]
    inputs.append((1, policy))
    if care != "off":
        inputs.append((1, care))
    return replace(settings, inputs=inputs)
