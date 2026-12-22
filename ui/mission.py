"""Synchronous viewer of two in-memory Rust replays. No local simulation."""
from dataclasses import dataclass, field, replace
from pathlib import Path
from math import ceil
import subprocess
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[1]
BRANCHES = ("Local", "Earth")
NUMBERS = ("t water reserve charge bank ore drill feed kiln panels stage weld "
           "repair purge dry vented broken divert").split()
LABELS = "cell power priority trip opened landing mail".split()


@dataclass
class Settings:
    lag: int = 9
    fault: int = 7
    reserve: int = 24
    repair: int = 12
    colony: bool = False
    freeze: int = 195
    silence: int = 55
    adviser: bool = True
    inputs: list = field(default_factory=list)

    def arguments(self):
        args = ["--frames", "--lag", str(self.lag)]
        if self.colony:
            args.extend(("--colony", "--freeze", str(self.freeze or "off"),
                         "--silence", str(self.silence)))
            if not self.adviser:
                args.append("--no-adviser")
        else:
            args.extend(("--fault", str(self.fault or "off"), "--reserve", str(self.reserve),
                         "--repair", str(self.repair)))
        for t, cmd in self.inputs:
            args.extend(("--at", f"{t}:{cmd}"))
        return args


# These are ordinary, editable input schedules for the same Rust reducer.
PRESETS = [
    ("The diversion", "Default. Lose the feeder six minutes into Ada’s delivery.", {}),
    ("A narrow window", "Two minutes each way. Try three, then compare water.", {"lag": 2}),
    ("A fast repair", "A shorter repair can remove the need to turn back.", {"repair": 6}),
    ("One old reply", "Ada receives a stale completion at T7 with no time to spare.",
     {"reserve": 13, "inputs": [(7, "echo")]}),
    ("The cost of caution", "Sol is out T6–20. Kit is out T70–98. Will reserve last?",
     {"reserve": 40, "repair": 3, "inputs": [(6, "-sol"), (21, "+sol"), (70, "-kit"), (99, "+kit")]}),
    ("Clear skies", "No fault. The two crews should land together.", {"fault": 0}),
]


SHIFTS = [
    ("Radio silence", "The intake freezes five minutes into a blackout.", {}),
    ("One more minute", "Six minutes each way. Try seven and follow Ada.", {"lag": 6, "silence": 0}),
    ("An early start", "Earth asks for the still before the pump freezes.",
     {"inputs": [(160, "still/0/190")]}),
    ("A wasted detour?", "No freeze this time. Try sending the still order.", {"freeze": 0}),
    ("Nobody answers", "The plan stays in force unless you change it.", {"adviser": False}),
    ("An old order", "A change of plan is still in transit at T190.",
     {"inputs": [(186, "still/0/216")]}),
]


class Mission:
    def __init__(self, settings):
        # Let Cargo resolve target-dir, profiles and the right executable.
        stream = subprocess.check_output(
            ["cargo", "run", "-q", "-p", "settlement", "--", *settings.arguments()],
            cwd=ROOT, text=True)
        self.start = 0
        self.cases = {}
        self.frames, self.trials, self.fingerprints, self.lengths = {}, {}, {}, {}
        for line in stream.splitlines():
            tag, *fields = line.split("\t")
            if tag == "limits":
                self.arrival, self.end, self.goal, self.capacity, self.ore = map(int, fields)
            elif tag == "colony":
                self.start, self.floor = map(int, fields)
            elif tag == "proposal":
                self.proposal = (int(fields[0]), fields[1])
            elif tag == "case":
                freeze, who, early, met, food, ration = fields
                case = self.cases.setdefault(int(freeze), {})
                case[who, early == "1"] = (met == "1", food, ration)
            elif tag == "shift":
                f.food, f.ration, f.frozen, f.blackout, f.revision, f.known, f.seen = map(int, fields[:7])
                f.priority, f.mail = fields[7:9]
                f.garden, f.still = (
                    SimpleNamespace(stage=stage, stock=stock, weld=weld, active=active)
                    for stage, stock, weld, active in (map(int, fields[9:13]), map(int, fields[13:]))
                )
            elif tag == "road":
                self.lengths[fields[0]] = int(fields[1])
            elif tag == "branch":
                branch, = fields
                self.frames[branch] = []
            elif tag == "frame":
                f = SimpleNamespace(units={}, notes=[])
                for key, val in zip(NUMBERS + LABELS, fields, strict=True):
                    setattr(f, key, int(val) if key in NUMBERS else val)
                self.frames[branch].append(f)
            elif tag == "unit":
                name, road, offset, load, energy, online, job = fields
                f.units[name] = SimpleNamespace(road=road, offset=int(offset), load=load,
                                                energy=int(energy), online=online == "1", job=job)
            elif tag == "note":
                f.notes.append((f.t, *fields))
            elif tag == "verified":
                self.fingerprints[branch], = fields
            elif tag == "trial":
                lag, who, ok, amount, cost = fields
                self.trials[who, int(lag)] = (ok == "1", amount, cost)
            else:
                raise ValueError(f"Unknown replay record {tag}")
        for branch in BRANCHES:
            if (branch not in self.fingerprints or len(self.frames[branch]) != self.end + 1
                    or any(f.t != i or len(f.units) != 4 for i, f in enumerate(self.frames[branch]))):
                raise ValueError("Incomplete settlement replay")


class Player:
    loader = Mission

    def __init__(self, settings=None):
        self.settings = settings or Settings()
        self.settings.inputs = list(self.settings.inputs)
        self.mission = self.loader(self.settings)
        self.branch = "Local"
        self.time = float(self.mission.start)
        self.speed = 2 if self.settings.colony else 1
        self.playing = True
        self.selected = "Ada"
        self.scroll = 0
        self.delayed = False
        self.rehearsal = False
        self.help = False
        self.trials = False
        self.compare = True

    @property
    def presets(self):
        return SHIFTS if self.settings.colony else PRESETS

    @property
    def frames(self):
        return self.mission.frames[self.branch]

    @property
    def now(self):
        # Display the event that authorised the motion as soon as it begins.
        return self.frames[ceil(self.time)]

    def seek(self, t):
        self.playing = False
        self.scroll = 0
        self.time = max(self.mission.start, min(self.mission.end, int(t)))

    def advance(self, seconds):
        if self.playing:
            self.time = min(self.mission.end, self.time + self.speed * seconds)
            if self.time >= self.mission.end:
                self.playing = False

    def play(self):
        if self.time >= self.mission.end:
            self.time = float(self.mission.start)
        self.playing = not self.playing
        self.scroll = 0

    def select(self, branch):
        self.branch = branch
        self.scroll = 0

    def try_case(self, freeze, branch, early):
        inputs = self.settings.inputs.copy()
        if early:
            inputs.append(self.mission.proposal)
        player = Player(replace(self.settings, freeze=freeze, inputs=inputs))
        player.select(branch)
        player.speed = self.speed
        return player

    def adjust(self, key, value):
        setattr(self.settings, key, value)
        self.mission = self.loader(self.settings)
        self.seek(self.now.t)

    def intervene(self, cmd):
        # Fork both branches at the next integer interval. Retain scheduled inputs.
        if self.now.t < self.mission.end:
            t = self.now.t + 1
            if cmd in ("still", "garden"):
                # Both branches receive the same proposal, based only on the
                # revision already reported to Earth on the selected branch.
                cmd = f"{cmd}/{self.now.known}/{t+30}"
            self.settings.inputs.append((t, cmd))
            self.mission = self.loader(self.settings)
            self.seek(t)

    def undo(self):
        if self.settings.inputs:
            t, _ = self.settings.inputs.pop()
            self.mission = self.loader(self.settings)
            self.seek(min(self.now.t, t - 1))
