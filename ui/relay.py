#!/usr/bin/python3
"""Run with /usr/bin/python3 ui/relay.py from a Linux desktop."""
import argparse
from copy import deepcopy
import subprocess
import sys
import time
import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, GLib, Gdk
from console import Console, WIDTH, HEIGHT
from mission import Player, Settings
from tour import CASES, RESCUES, DISPATCH_CASES, dispatch_schedule, Schedule, TourPlayer, with_plan
from tour_view import TourView


class Window(Gtk.Window):
    def __init__(self, colony=False, schedule=None):
        super().__init__(title="Red Relay   /   Kestrel Basin")
        self.view = TourView(TourPlayer(schedule)) if schedule else Console(Player(Settings(colony=colony)))
        self.drag = False
        self.set_default_size(WIDTH, HEIGHT)
        self.set_size_request(900, 570)
        self.canvas = Gtk.DrawingArea()
        self.add(self.canvas)
        self.canvas.add_events(Gdk.EventMask.POINTER_MOTION_MASK | Gdk.EventMask.BUTTON_PRESS_MASK |
                               Gdk.EventMask.BUTTON_RELEASE_MASK | Gdk.EventMask.SCROLL_MASK)
        self.canvas.connect("draw", self.draw)
        self.canvas.connect("motion-notify-event", self.point)
        self.canvas.connect("button-press-event", self.click)
        self.canvas.connect("button-release-event", self.release)
        self.canvas.connect("scroll-event", self.scroll)
        self.connect("key-press-event", self.key)
        self.connect("destroy", Gtk.main_quit)
        self.last = time.monotonic()
        self.timer = GLib.timeout_add(33, self.tick)

    def scale(self):
        w, h = self.canvas.get_allocated_width(), self.canvas.get_allocated_height()
        k = min(w/WIDTH, h/HEIGHT)
        return k, (w-WIDTH*k)/2, (h-HEIGHT*k)/2

    def draw(self, widget, cr):
        cr.set_source_rgb(.06, .08, .10)
        cr.paint()
        k, x, y = self.scale()
        cr.translate(x, y)
        cr.scale(k, k)
        self.view.draw(cr)

    def tick(self):
        now = time.monotonic()
        if self.view.p.playing:
            elapsed = now-self.last
            self.view.p.advance(elapsed if isinstance(self.view, TourView) else min(elapsed, .15))
            self.canvas.queue_draw()
        self.last = now
        return True

    def point(self, widget, e):
        k, dx, dy = self.scale()
        x, y = (e.x-dx)/k, (e.y-dy)/k
        self.view.cursor = (x, y)
        self.view.hover = self.view.hit(x, y)
        if self.drag:
            self.view.p.seek(self.view.seek_time(x))
        self.canvas.queue_draw()

    def release(self, widget, event):
        self.drag = False
        if isinstance(self.view, TourView):
            self.view.drag_day = None

    def click(self, widget, e):
        if e.button == 1 and e.type == Gdk.EventType.BUTTON_PRESS:
            self.point(widget, e)
            if self.view.hover:
                self.act(*self.view.hover)

    def scroll(self, widget, e):
        if isinstance(self.view, TourView):
            if self.view.p.journal is not None:
                self.act("page", -1 if e.direction == Gdk.ScrollDirection.UP else 1)
        elif not (self.view.p.help or self.view.p.trials or self.view.p.rehearsal):
            self.act("older" if e.direction == Gdk.ScrollDirection.UP else "newer")

    def key(self, widget, e):
        action = {"space":"play", "Left":"prev", "Right":"next", "Tab":"switch",
                  "r":"rerun", "question":"help", "h":"help", "Home":"start",
                  "End":"end", "Escape":"escape", "j":"journal", "p":"plans", "l":"lifeline", "d":"dispatch"}.get(Gdk.keyval_name(e.keyval))
        if action:
            self.act(action)
            return True
        return False

    def act(self, action, *args):
        p = self.view.p
        tour = isinstance(self.view, TourView)
        if p.help:
            if action in ("escape", "help"):
                p.help = False
        elif tour and p.dispatch is not None:
            if action in ("escape", "dispatch"):
                p.dispatch = None
            elif action == "lifeline":
                p.dispatch, p.lifeline = None, True
            elif action == "compare_dispatch":
                p.compare_dispatch(args[0])
            elif action == "play_dispatch":
                self.view.p = p.play_dispatch(*args)
            elif action == "order":
                p.intervene(args[0])
                p.dispatch = None
            elif action in ("branch", "switch"):
                p.select(args[0] if args else ("Local" if p.branch == "Earth" else "Earth"))
        elif tour and p.rescue_trials is not None:
            if action in ("escape", "rescue_trials"):
                p.rescue_trials = None
            elif action == "scenario":
                p.rehearse(args[0], rescue=True)
            elif action == "rescue_run":
                self.view.p = p.play_rescue(*args)
        elif tour and action == "dispatch" and p.journal is None and p.plans is None:
            p.audit, p.lifeline = None, False
            p.compare_dispatch(0 if p.settings.inputs else 1)
        elif tour and p.lifeline:
            if action in ("escape", "lifeline", "branch", "switch", "order", "jump"):
                p.audit = None
            if action == "audit":
                p.audit = args[0]
                p.seek(p.audit + 159)
            elif action in ("escape", "lifeline"):
                p.lifeline = False
            elif action == "rescue_trials":
                p.rehearse(0 if any(cmd.startswith("strand-") for _, cmd in p.settings.inputs) else 1,
                           rescue=True)
            elif action == "order":
                p.intervene(args[0])
                if args[0].startswith("strand-"):
                    p.selected = args[0][7:].title()
            elif action in ("branch", "switch"):
                p.select(args[0] if args else ("Local" if p.branch == "Earth" else "Earth"))
            elif action == "jump":
                p.seek(args[0])
        elif tour and p.plans is not None:
            if action in ("escape", "plans"):
                p.plans = None
            elif action == "scenario":
                p.rehearse(args[0])
            elif action == "plan":
                self.view.p = p.play_plan(args[0])
            elif action == "order":
                p.plans = None
                p.intervene(args[0])
            elif action in ("branch", "switch"):
                p.select(args[0] if args else ("Local" if p.branch == "Earth" else "Earth"))
        elif tour and p.journal is not None:
            if action in ("escape", "journal"):
                p.journal = None
            elif action in ("day", "jump"):
                p.journal = None
                p.seek(args[0]*p.mission.sol+1 if action == "day" else args[0])
                if action == "day":
                    p.play()
            elif action == "review":
                p.open_journal(args[0])
            elif action == "extend":
                p.extend()
            elif action == "page":
                start, end = p.mission.span(p.journal)
                n = len(p.mission.entries(p.branch, start, min(p.now.t, end)))
                p.events_offset = max(0, min(n-9, p.events_offset+args[0]))
            elif action in ("branch", "switch"):
                p.select(args[0] if args else ("Local" if p.branch == "Earth" else "Earth"))
                p.events_offset = 0
        elif p.rehearsal:
            if action == "case":
                self.view.p = p.try_case(*args)
            elif action in ("rehearse", "escape"):
                p.rehearsal = False
        elif p.trials:
            if action == "preset":
                settings = Settings(colony=p.settings.colony, **p.presets[args[0]][2])
                self.view.p = Player(settings)
            elif action in ("trials", "escape"):
                p.trials = False
        elif action == "rehearse":
            p.rehearsal, p.playing = True, False
        elif action == "tour":
            if not tour:
                self.view = TourView(TourPlayer(Schedule()))
        elif action == "mode":
            self.view = Console(Player(Settings(colony=not (tour or p.settings.colony))))
        elif tour and action == "lifeline":
            p.lifeline, p.playing = True, False
        elif tour and action == "plans":
            p.rehearse(0 if p.settings.inputs else 1)
        elif tour and action == "handoff":
            p.next_handoff()
        elif tour and action == "extend":
            p.extend()
        elif tour and action == "journal":
            p.open_journal(p.day)
        elif tour and action == "day":
            p.seek(args[0]*p.mission.sol+1)
        elif tour and action == "incident":
            p.next_incident()
        elif action == "trials":
            p.trials, p.playing = True, False
        elif action == "help":
            p.help, p.playing = True, False
        elif action == "telemetry":
            p.delayed = args[0]
        elif action == "compare":
            p.compare = not p.compare
        elif action == "play":
            p.play()
        elif action == "rerun":
            p.seek(0)
            p.play()
        elif action == "speed":
            if tour:
                p.speed = p.speed*2 if p.speed < 128 else 1
            else:
                p.speed = {1:2, 2:4, 4:8, 8:.5, .5:1}[p.speed]
        elif action in ("branch", "switch"):
            p.select(args[0] if args else ("Local" if p.branch == "Earth" else "Earth"))
        elif action in ("prev", "next", "start", "end"):
            p.seek({"prev":p.now.t-1, "next":p.now.t+1, "start":0, "end":p.mission.end}[action])
        elif action == "seek":
            self.drag = True
            if tour:
                self.view.drag_day = p.day
            p.seek(self.view.seek_time(self.view.cursor[0]))
        elif action == "jump":
            p.seek(args[0])
        elif action == "select":
            p.selected = args[0]
        elif action == "service":
            name = args[0]
            p.intervene(("-" if p.now.units[name].online else "+") + name.lower())
        elif action == "order":
            p.intervene(args[0])
        elif action == "adjust":
            p.adjust(*args)
        elif action == "lag":
            p.adjust("lag", args[0])
        elif action == "undo":
            p.undo()
        elif action in ("older", "newer"):
            count = sum(len(f.notes) for f in p.frames[p.mission.start:p.now.t+1])
            p.scroll = max(0, min(count-1, p.scroll + (1 if action == "older" else -1)))
            p.playing = False
        self.view.hover = None
        self.last = time.monotonic()
        self.canvas.queue_draw()


def timed_input(value):
    minute, _, order = value.partition(":")
    if not order:
        raise argparse.ArgumentTypeError("expected MINUTE:COMMAND")
    return int(minute), order


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--colony", action="store_true")
    mode.add_argument("--dispatch", action="store_true", help="catch the last food delivery before a landing")
    mode.add_argument("--lifeline", action="store_true", help="watch a rescue go wrong on the workshop road")
    mode.add_argument("--rescue", action="store_true", help="watch Kit recover the first drill spare")
    mode.add_argument("--sols", type=int, choices=range(1, 15))
    parser.add_argument("--seed", type=int, help="weather seed for --sols")
    parser.add_argument("--at", type=timed_input, action="append", default=[], metavar="MINUTE:COMMAND",
                        help="repeatable timed input for --sols, e.g. 1:grow or 1800:-sol")
    args = parser.parse_args()
    if (args.at or args.seed is not None) and not args.sols:
        parser.error("--seed and --at require --sols")
    if not Gtk.init_check()[0]:
        sys.exit("No GTK display. For a headless run use cargo run -q -p settlement -- --trace")
    settings = Schedule(sols=args.sols, inputs=args.at) if args.sols else None
    if args.dispatch:
        settings = dispatch_schedule(DISPATCH_CASES[1][2], "relay", "off")
    if args.lifeline:
        settings = deepcopy(RESCUES[3][2])
    if args.rescue:
        settings = with_plan(CASES[1][2], "reuse")
    if args.seed is not None:
        settings.seed = args.seed
    try:
        window = Window(colony=args.colony, schedule=settings)
    except subprocess.CalledProcessError as exc:
        sys.exit(exc.returncode)
    if args.lifeline or args.dispatch:
        case = DISPATCH_CASES[1] if args.dispatch else RESCUES[3]
        p = window.view.p
        p.selected, p.speed = case[4], 1
        p.seek(case[3])
        p.play()
    if args.rescue:
        p = window.view.p
        p.selected, p.speed = "Kit", 2
        p.seek(CASES[1][3])
        p.play()
    window.show_all()
    Gtk.main()
