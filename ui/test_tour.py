"""Exercise long unattended runs, rewind, extension and delayed observations."""
import unittest
import cairo
from console import WIDTH, HEIGHT
from mission import BRANCHES
from tour import Schedule, TourPlayer
from tour_view import TourView


class TourTests(unittest.TestCase):
    def test_unattended_playback_stops_with_a_reviewable_journal(self):
        p = TourPlayer(Schedule(sols=3))
        view = TourView(p)
        surface = cairo.ImageSurface(cairo.FORMAT_RGB24, WIDTH, HEIGHT)
        mission = p.mission
        p.speed = 128
        for t in (0, 531, 914, 1900, 3104, 4440):
            p.advance((t-p.time)/p.speed)
            self.assertEqual(p.now.t, t)
            self.assertIs(p.mission, mission)
            view.draw(cairo.Context(surface))
        self.assertEqual(p.journal, 2)
        self.assertFalse(p.playing)
        self.assertEqual(view.hit(170, 230), ("review", 0))
        self.assertIsNone(view.hit(54, 670))
        p.open_journal(0)
        view.draw(cairo.Context(surface))
        self.assertIn(("jump", 531), [target[-1] for target in view.targets])
        p.extend()
        self.assertTrue(p.playing)
        self.assertEqual((p.now.t, p.mission.end), (4440, 5920))
        for branch in BRANCHES:
            for a, b in zip(mission.frames[branch], p.mission.frames[branch]):
                self.assertEqual(a.units, b.units)
                self.assertEqual(a.sites, b.sites)
                self.assertEqual(a.notes, b.notes)

    def test_orders_wait_for_the_link_and_do_not_rewrite_history(self):
        p = TourPlayer(Schedule(sols=1))
        p.next_incident()
        self.assertEqual(p.now.t, 531)
        self.assertEqual(p.now.faults, ("Pump",))
        self.assertEqual(p.frames[p.now.seen].faults, ())
        original = p.mission
        p.intervene("grow")
        for branch in BRANCHES:
            p.select(branch)
            self.assertEqual(p.frames[531].units, original.frames[branch][531].units)
            self.assertEqual(p.frames[531].sites, original.frames[branch][531].sites)
            self.assertTrue(any("expired" in note for _, _, note in p.mission.log[branch]))
        p.undo()
        self.assertEqual(p.mission.fingerprints, original.fingerprints)

    def test_full_length_and_overlapping_failures_render(self):
        p = TourPlayer(Schedule(sols=14, inputs=[(509, "-sol"), (1900, "+sol")]))
        ui = TourView(p)
        image = cairo.ImageSurface(cairo.FORMAT_RGB24, WIDTH, HEIGHT)
        for branch in BRANCHES:
            p.select(branch)
            p.seek(1898)
            self.assertEqual(p.now.faults, ("Pump", "Mine"))
            ui.draw(cairo.Context(image))
            p.seek(p.mission.end)
            ui.draw(cairo.Context(image))
            self.assertEqual(ui.hit(904, 811), ("day", 13))
            p.open_journal(p.day)
            ui.draw(cairo.Context(image))
            self.assertEqual(ui.hit(188, 682), ("review", 13))
            self.assertNotIn(("extend",), [target[-1] for target in ui.targets])
            p.journal = None
