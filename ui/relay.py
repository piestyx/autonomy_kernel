#!/usr/bin/python3
"""Run with /usr/bin/python3 ui/relay.py from a Linux desktop."""
import sys
import time
import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, GLib, Gdk
from console import Console, WIDTH, HEIGHT
from mission import Player, Settings


class Window(Gtk.Window):
    def __init__(self, colony=False):
        super().__init__(title="Red Relay   /   Kestrel Basin")
        self.view = Console(Player(Settings(colony=colony)))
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
            self.view.p.advance(min(now-self.last, .15))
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

    def click(self, widget, e):
        if e.button == 1 and e.type == Gdk.EventType.BUTTON_PRESS:
            self.point(widget, e)
            if self.view.hover:
                self.act(*self.view.hover)

    def scroll(self, widget, e):
        if not (self.view.p.help or self.view.p.trials or self.view.p.rehearsal):
            self.act("older" if e.direction == Gdk.ScrollDirection.UP else "newer")

    def key(self, widget, e):
        action = {"space":"play", "Left":"prev", "Right":"next", "Tab":"switch",
                  "r":"rerun", "question":"help", "h":"help", "Home":"start",
                  "End":"end", "Escape":"escape"}.get(Gdk.keyval_name(e.keyval))
        if action:
            self.act(action)
            return True
        return False

    def act(self, action, *args):
        p = self.view.p
        if p.help:
            if action in ("escape", "help"):
                p.help = False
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
        elif action == "mode":
            self.view.p = Player(Settings(colony=not p.settings.colony))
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
            p.speed = {1:2, 2:4, 4:8, 8:.5, .5:1}[p.speed]
        elif action in ("branch", "switch"):
            p.select(args[0] if args else ("Local" if p.branch == "Earth" else "Earth"))
        elif action in ("prev", "next", "start", "end"):
            p.seek({"prev":p.now.t-1, "next":p.now.t+1, "start":0, "end":p.mission.end}[action])
        elif action == "seek":
            self.drag = True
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
        self.canvas.queue_draw()


if __name__ == "__main__":
    if not Gtk.init_check()[0]:
        sys.exit("No GTK display. For a headless run use cargo run -q -p settlement -- --trace")
    if sys.argv[1:] not in ([], ["--colony"]):
        sys.exit("Usage: ./ui/relay.py [--colony]")
    window = Window(colony="--colony" in sys.argv)
    window.show_all()
    Gtk.main()
