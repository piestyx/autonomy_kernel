"""Playback and a journal indexed by replay minute. All counts come from Rust."""
from bisect import bisect_right
from dataclasses import dataclass, field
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

    def arguments(self):
        args = ["--frames", "--sols", str(self.sols), "--seed", str(self.seed),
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


class Frame:
    numbers = ("t water food bank capacity ore panels feed kiln daylight dust blackout seen "
               "lost repairs ration hungry harvested tank work residents larder guard hold").split()
    __slots__ = numbers + ["priority", "faults", "target", "mail", "units", "sites", "notes"]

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
        self.notes = []
        self.sites = previous.sites.copy() if previous else {}

    @property
    def fitted(self):
        return sum(s.built for s in self.sites.values())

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
        self.log = {}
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
