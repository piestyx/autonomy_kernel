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


class Frame:
    numbers = ("t water food bank capacity ore panels feed kiln daylight dust blackout seen "
               "lost repairs ration hungry harvested tank work residents larder guard hold").split()
    __slots__ = numbers + ["priority", "faults", "target", "mail", "units", "sites", "notes", "recovery", "training"]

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
        self.notes = []
        self.sites = previous.sites.copy() if previous else {}

    @property
    def handoff(self):
        stage = self.recovery.stage if self.recovery else "Idle"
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
            if any(site not in self.frames[f.t-1].faults for site in f.faults):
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

    def rehearse(self, case):
        self.playing = False
        settings = self.settings if case == 0 else CASES[case][2]
        stream = subprocess.check_output(
            ["cargo", "run", "-q", "-p", "settlement", "--", *settings.arguments("--plans")],
            cwd=ROOT, text=True)
        rows = {(row["plan"], row["crew"]): row
                for row in DictReader(stream.splitlines(), delimiter="\t")}
        if set(rows) != {(plan, crew) for plan in PLANS for crew in BRANCHES}:
            raise ValueError("Incomplete recovery plans")
        self.plans = case, settings, rows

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
