"""Run with /usr/bin/python3 -m unittest discover -s ui. GTK needs a display."""
import unittest

import cairo
import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, Gdk, GLib
from console import Console, WIDTH, HEIGHT
from mission import Player, BRANCHES, PRESETS, Settings, SHIFTS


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


class ShiftTests(unittest.TestCase):
    def test_presets_replay_to_the_forecast_and_keep_the_landing_out_of_the_timeline(self):
        surface = cairo.ImageSurface(cairo.FORMAT_RGB24, WIDTH, HEIGHT)
        ui = Console(Player(Settings(colony=True)))
        for _, _, args in SHIFTS:
            ui.p = p = Player(Settings(colony=True, **args))
            self.assertEqual((ui.seek_time(0), ui.seek_time(WIDTH)), (152, 392))
            self.assertEqual(p.now.t, 152)
            for branch in BRANCHES:
                p.select(branch)
                for minute in (0, 180, 195, 205.5, 216, 241, 300, 352, 392):
                    p.time = max(p.mission.start, minute)
                    p.delayed = minute > 195
                    ui.draw(cairo.Context(surface))
                    self.assertEqual(ui.hit(885, 100), ("rehearse",))
                    self.assertEqual(ui.hit(1162, 87), ("telemetry", True))
                f = p.now
                self.assertEqual(p.mission.trials[branch, p.settings.lag],
                                 (f.food >= p.mission.goal and not f.ration and
                                  f.garden.stage == f.still.stage == 3, str(f.food), str(f.ration)))
            p.seek(0)
            self.assertEqual(p.now.t, 152)
            p.seek(392)
            p.play()
            self.assertEqual(p.now.t, 152)
        for panel in ("help", "trials", "rehearsal"):
            setattr(p, panel, True)
            ui.draw(cairo.Context(surface))
            self.assertIsNone(ui.hit(63, 680))
            setattr(p, panel, False)

    def test_clicking_a_rehearsal_cell_runs_the_same_schedule(self):
        p = Player(Settings(colony=True, inputs=[(210, "-kit"), (223, "+kit")]))
        self.assertEqual(len(p.mission.cases), 5)
        for freeze, choices in p.mission.cases.items():
            for early in (False, True):
                case = p.try_case(freeze, "Earth", early)
                self.assertEqual(case.branch, "Earth")
                for who in BRANCHES:
                    self.assertEqual(case.mission.trials[who, p.settings.lag], choices[who, early])
        self.assertEqual(len(p.settings.inputs), 2)

    def test_hq_can_only_use_a_revision_it_has_received(self):
        p = Player(Settings(colony=True))
        original = p.mission
        p.seek(225)
        self.assertEqual((p.now.seen, p.now.known, p.now.revision), (180, 0, 1))
        self.assertFalse(p.frames[p.now.seen].frozen)
        self.assertTrue(p.now.frozen)
        p.intervene("garden")
        self.assertEqual(p.settings.inputs, [(226, "garden/0/256")])
        for who in BRANCHES:
            self.assertEqual(p.mission.frames[who][:226], original.frames[who][:226])
        p.undo()
        self.assertEqual(p.mission.fingerprints, original.fingerprints)
        p.seek(254)
        p.intervene("garden")
        self.assertEqual(p.settings.inputs, [(255, "garden/1/285")])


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
            click(870, 35)
            p = window.view.p
            p.seek(225)
            click(1150, 87)
            self.assertTrue(p.delayed)
            self.assertEqual(p.now.seen, 180)
            click(1280, 453)
            self.assertEqual(p.settings.inputs[-1], (226, "still/0/256"))
            click(1295, 695)
            self.assertFalse(p.settings.inputs)
            click(885, 100)
            self.assertTrue(p.rehearsal)
            click(1030, 511)
            p = window.view.p
            self.assertEqual((p.branch, p.settings.freeze, p.settings.inputs),
                             ("Earth", 195, [(153, "still/0/183")]))
            self.assertEqual(p.frames[-1].ration, 0)
            click(1197, 648)
            self.assertFalse(p.settings.adviser)
            click(1310, 558)
            self.assertEqual(p.settings.freeze, 0)
            click(870, 35)
            self.assertFalse(window.view.p.settings.colony)
            click(400, 32)
            p = window.view.p
            click(905, 739)
            self.assertEqual(p.now.t, 531)
            self.assertTrue(p.now.blackout)
            click(1175, 88)
            self.assertTrue(p.delayed)
            click(1157, 447)
            self.assertEqual(p.settings.inputs, [(532, "grow")])
            click(1283, 670)
            self.assertEqual(p.settings.inputs, [])
            click(1268, 447)
            self.assertEqual(p.settings.inputs, [(532, "guard")])
            self.assertFalse(p.frames[639].guard)
            click(1283, 670)
            p.play()
            p.advance(3000)
            self.assertEqual(p.journal, 6)
            click(196, 236)
            self.assertEqual(p.journal, 0)
            click(724, 582)
            self.assertIsNone(p.journal)
            self.assertEqual(p.now.t, 531)
            click(1174, 34)
            click(1094, 195)
            self.assertTrue(p.playing)
            self.assertEqual(p.now.t, 1)
            click(1277, 636)
            self.assertTrue(p.settings.calm)
            click(904, 736)
            self.assertEqual(p.now.t, p.mission.end)
            click(1146, 34)
            click(1106, 761)
            self.assertEqual(p.settings.sols, 8)
            self.assertTrue(p.playing)
            click(625, 735)
            self.assertIsNotNone(p.plans)
            click(409, 136)
            self.assertEqual(p.plans[0], 1)
            click(271, 316)
            p = window.view.p
            self.assertEqual((p.now.t, p.selected), (584, "Kit"))
            click(454, 738)
            self.assertEqual(p.now.recovery.stage, "Removing")
            click(452, 738)
            self.assertEqual(p.now.recovery.stage, "Carrying")
            click(574, 738)
            click(200, 687)
            self.assertEqual(p.settings.inputs[-1], (617, "protect"))
            self.assertEqual(p.frames[-1].recovery.stage, "Restored")
            click(1250, 258)
            self.assertTrue(p.lifeline)
            click(715, 80)
            click(754, 144)
            self.assertEqual(p.rescue_trials[0], 3)
            click(248, 406)
            p = window.view.p
            p.seek(665)
            click(1250, 258)
            self.assertEqual(p.now.sortie.phase, "Coupled")
            refresh()
            x, y, _, _, _ = next(t for t in window.view.targets if t[-1] == ("audit", 643))
            click(x+20, y+12)
            self.assertEqual((p.now.t, p.audit, p.now.saved), (802, 643, 2))
            click(1037, 79)
            self.assertIsNone(p.audit)
            self.assertEqual(p.branch, "Earth")
            click(810, 698)
            self.assertIn("Ada", p.now.sos)
            click(607, 695)
            self.assertEqual(p.settings.inputs[-1], (804, "rapid"))
            self.assertEqual(p.now.policy, "Triage")
            self.assertEqual(p.frames[813].policy, "Rapid")
            click(1192, 87)
            self.assertFalse(p.lifeline)
            click(1160, 257)
            click(332, 122)  # Six meals
            click(217, 324)  # Let crew decide, Local
            p = window.view.p
            self.assertEqual((p.now.t, p.speed, p.selected), (8178, 1, "Ada"))
            p.seek(8192)
            self.assertEqual(p.now.freight.carrier, "Dex")
            click(1250, 258)
            refresh()
            x, y, _, _, _ = next(t for t in window.view.targets if t[-1] == ("audit", 8183))
            click(x+20, y+12)
            self.assertEqual((p.audit, p.now.delivered, p.now.saved), (8183, 1, 1))
            click(328, 645)  # Dispatch from the pinned decision
            click(844, 121)  # Worn drives
            click(210, 347)  # Let crew decide, Prevent
            p = window.view.p
            p.seek(1618)
            self.assertEqual((p.now.wear.bay, p.now.wear.progress), ("Dex", 6))
            click(1160, 257)
            click(1102, 716)  # Cover pump travels on the radio
            self.assertEqual(p.settings.inputs[-1], (1619, "cover"))
            self.assertEqual(p.frames[1627].wear.care, "prevent")
            self.assertEqual(p.frames[1628].wear.care, "cover")
            self.assertEqual(p.frames[1624].wear.completed, 1)
        finally:
            GLib.source_remove(window.timer)
            window.hide()
            GLib.idle_add(window.destroy)
            Gtk.main()


if __name__ == "__main__":
    unittest.main()
