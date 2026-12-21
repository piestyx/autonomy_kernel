"""Run with /usr/bin/python3 -m unittest discover -s ui. GTK needs a display."""
import unittest

import cairo
import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, Gdk, GLib
from console import Console, WIDTH, HEIGHT
from mission import Player, BRANCHES, PRESETS, Settings


class PlaybackTests(unittest.TestCase):
    def test_controls_do_not_resimulate_and_interventions_preserve_prefixes(self):
        p = Player()
        original = p.mission
        p.time = 6.25
        self.assertEqual(p.now.t, 7)
        self.assertTrue(p.now.divert)
        p.time = 0
        p.speed = 8
        p.advance(1)
        p.select("Earth")
        p.seek(5)
        self.assertIs(p.mission, original)
        p.intervene("-sol")
        for name in BRANCHES:
            self.assertEqual(p.mission.frames[name][:6], original.frames[name][:6])
            self.assertFalse(p.mission.frames[name][6].units["Sol"].online)
        p.undo()
        self.assertEqual(original.fingerprints, p.mission.fingerprints)
        p.intervene("shelter")
        self.assertEqual(p.frames[14].priority, "Water")
        self.assertEqual(p.frames[15].priority, "Shelter")

    def test_every_trial_draws_and_matches_its_forecast_at_arrival(self):
        surface = cairo.ImageSurface(cairo.FORMAT_RGB24, WIDTH, HEIGHT)
        p = Player()
        ui = Console(p)
        for _, _, args in PRESETS:
            ui.p = p = Player(Settings(**args))
            m = p.mission
            for name in BRANCHES:
                p.select(name)
                gate = p.frames[m.arrival]
                self.assertEqual(m.trials[name, p.settings.lag],
                                 (gate.landing == "Cleared", str(gate.water), gate.opened))
                for t in (0, 7.5, 13, 31, 73, m.arrival, m.end):
                    p.time = t
                    ui.draw(cairo.Context(surface))
                    self.assertEqual(ui.hit(63, 680), ("play",))
                    self.assertEqual(ui.hit(912, 678), ("seek",))
            self.assertEqual(len(m.trials), 42)
        for panel in ("help", "trials"):
            setattr(p, panel, True)
            ui.draw(cairo.Context(surface))
            self.assertIsNone(ui.hit(63, 680))
            setattr(p, panel, False)


@unittest.skipUnless(Gtk.init_check()[0], "no desktop display")
class DesktopTests(unittest.TestCase):
    def test_window_draw_input_and_replay(self):
        from relay import Window
        window = Window()
        window.show_all()
        context = GLib.MainContext.default()

        def refresh():
            # Use the actual widget's allocation and draw signal.
            while context.pending():
                context.iteration(False)
            area = window.canvas
            surface = cairo.ImageSurface(cairo.FORMAT_RGB24, area.get_allocated_width(),
                                         area.get_allocated_height())
            area.draw(cairo.Context(surface))
            self.assertTrue(window.view.targets)

        def click(x, y):
            refresh()
            k, dx, dy = window.scale()
            event = Gdk.Event.new(Gdk.EventType.BUTTON_PRESS)
            event.window = window.canvas.get_window()
            event.x, event.y, event.button = x*k+dx, y*k+dy, 1
            window.canvas.emit("button-press-event", event)
            window.canvas.emit("button-release-event", Gdk.Event.new(Gdk.EventType.BUTTON_RELEASE))

        try:
            click(48, 673)
            p = window.view.p
            self.assertFalse(p.playing)
            click(337, 673)
            self.assertEqual(p.now.t, 8)
            click(664, 33)
            self.assertEqual(p.branch, "Earth")
            click(1254, 449)
            self.assertEqual(p.now.t, 9)
            self.assertIn("Shelter T18", p.now.mail)
            click(1271, 821)
            self.assertFalse(p.now.units["Sol"].online)
            click(1295, 695)
            self.assertTrue(p.now.units["Sol"].online)
            click(570, 789)
            self.assertEqual(p.settings.lag, 2)
            click(1183, 37)
            self.assertTrue(p.trials)
            click(421, 541)
            self.assertEqual(len(window.view.p.settings.inputs), 4)
            click(1260, 36)
            self.assertTrue(window.view.p.help)
            click(967, 154)
            click(1042, 31)
            self.assertTrue(window.view.p.playing)
            self.assertEqual(window.view.p.now.t, 0)
        finally:
            GLib.source_remove(window.timer)
            window.hide()
            GLib.idle_add(window.destroy)
            Gtk.main()


if __name__ == "__main__":
    unittest.main()
