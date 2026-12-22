"""Headless checks of the handoff, the pinned decision and the full replay."""
import unittest
from unittest.mock import patch

import cairo

from console import HEIGHT, WIDTH
from frontier import exchange, lift
from lifeline import _actual_times
from mission import BRANCHES
from tour import CARE, DISPATCH_CASES, RESCUES, Schedule, TourPlayer, dispatch_schedule
from tour_view import TourView


class DispatchTests(unittest.TestCase):
    def setUp(self):
        self.surface = cairo.ImageSurface(cairo.FORMAT_RGB24, WIDTH, HEIGHT)

    def draw(self, player):
        view = TourView(player)
        view.draw(cairo.Context(self.surface))
        return view

    def check_handoff(self, p, t, holder, carrier, load, destination):
        before, after = p.frames[t-1:t+1]
        self.assertEqual((before.units[holder].load, before.units[carrier].load), (load, "Empty"))
        self.assertEqual((after.freight.site, after.freight.since), (destination, t))
        self.assertEqual(after.transfers, before.transfers + 1)
        self.assertEqual(after.delivered, before.delivered)
        self.assertEqual(exchange(after, p.frames), (holder, carrier))
        self.assertFalse(exchange(p.frames[t+1], p.frames))
        # Interpolation places one case between the crew. It must leave the
        # replay's actual holder untouched, even when scrubbing backwards.
        for fraction in (.75, .25):
            p.time = t-1+fraction
            with patch("frontier.lift", wraps=lift) as draw_load:
                self.draw(p)
            draw_load.assert_called_once()
            _, pair, points, cargo, progress = draw_load.call_args.args
            self.assertEqual((pair, cargo, progress), ((holder, carrier), load, fraction))
            self.assertNotEqual(points[holder], points[carrier])
            self.assertEqual((p.now.units[holder].load, p.now.units[carrier].load), ("Empty", load))

    def test_food_reaches_the_landing_before_ada_is_back(self):
        p = TourPlayer(dispatch_schedule(DISPATCH_CASES[1][2], "relay", "off"))
        choice = next(r for r in p.frames[8183].assessment.rows if r.verdict == "Send")
        self.assertEqual((choice.method, choice.delivery, choice.back), ("Relay", 18, 40))
        self.check_handoff(p, 8192, "Ada", "Dex", "Food", "Quarters")
        for t, back, load in ((8192, "—", "—"), (8199, "—", "—"), (8200, "—", "18m"),
                              (8221, "—", "18m"), (8222, "40m", "18m")):
            self.assertEqual(_actual_times(p.frames, "Ada", 8182, t), (back, load))
        self.assertEqual(p.frames[8200].residents, 10)
        p.select("Earth")
        self.assertFalse(p.frames[8183].permitted)
        self.assertEqual((p.frames[8200].delivered, p.frames[8200].residents), (0, 8))

    def test_breaking_the_carrier_changes_outcome_but_not_the_earlier_forecast(self):
        p = TourPlayer(Schedule(sols=5, inputs=[
            (1, "cargo-first"), (6238, "strand-ada"), (6238, "strand-dex")]))
        decision = p.frames[6238].assessment
        choice = next(r for r in decision.rows if r.verdict == "Send")
        self.assertEqual((choice.helper, choice.victim, choice.delivery), ("Kit", "Dex", 31))
        self.assertEqual(_actual_times(p.frames, "Dex", 6237, 6268)[1], "31m")
        p.seek(6260)
        p.intervene("strand-kit")
        self.assertEqual(p.frames[6238].assessment, decision)
        self.check_handoff(p, 6260, "Dex", "Kit", "Ore", "Foundry")
        self.check_handoff(p, 6284, "Kit", "Sol", "Ore", "Foundry")
        self.assertEqual(p.now.freight.source, "Dex")
        self.assertEqual(_actual_times(p.frames, "Dex", 6237, 6291), ("—", "—"))
        self.assertEqual(_actual_times(p.frames, "Dex", 6237, 6292), ("—", "55m"))
        self.check_handoff(p, 6308, "Ada", "Sol", "Panel", "Beacon")
        p.seek(6397)
        self.assertEqual(_actual_times(p.frames, "Dex", 6237, p.now.t), ("109m", "55m"))
        self.assertEqual((p.now.transfers, p.now.delivered, p.now.saved), (3, 2, 3))
        p.lifeline, p.audit = True, decision.t
        actions = [target[-1] for target in self.draw(p).targets]
        self.assertIn(("jump", decision.t), actions)
        self.assertIn(("dispatch",), actions)

    def test_a_spare_and_a_salvaged_panel_stay_in_transit_until_work_finishes(self):
        for settings, t, holder, carrier, load, site, end in (
                (DISPATCH_CASES[2][2], 1789, "Sol", "Kit", "Fuse", "Pump", 1799),
                (RESCUES[2][2], 625, "Kit", "Sol", "Salvage", "Foundry", 632)):
            with self.subTest(load=load):
                p = TourPlayer(dispatch_schedule(settings, "cargo-first", "off"))
                self.check_handoff(p, t, holder, carrier, load, site)
                self.assertEqual(p.frames[end-1].freight.load, load)
                self.assertIsNone(p.frames[end].freight)
                self.assertEqual(p.frames[end].delivered, 1)

    def test_drive_options_replay_the_selected_orders_and_account_for_the_bay(self):
        p = TourPlayer(Schedule(sols=2, seed=13, inputs=[
            (1, "wear"), (1, "prevent"), (1, "relay"), (2210, "triage")]))
        working = next(f for f in p.frames if f.wear and f.wear.progress == 1)
        start, name = working.t, working.wear.bay
        self.assertGreaterEqual(working.wear.used[name], working.wear.due)
        done = p.frames[start + working.wear.service - 1].wear
        self.assertEqual((done.bay, done.used[name], done.completed, done.spent),
                         ("-", 0, 1, working.wear.service))
        p.time = start + .5
        self.draw(p)
        p.compare_dispatch(0)
        for crew in BRANCHES:
            p.select(crew)
            view = self.draw(p)
            actions = [target[-1] for target in view.targets]
            for care in CARE:
                with self.subTest(crew=crew, care=care):
                    self.assertIn(("play_dispatch", "relay", care, crew), actions)
                    row = p.dispatch[2]["relay", care, crew]
                    trial = p.play_dispatch("relay", care, crew)
                    self.assertIn((2210, "triage"), trial.settings.inputs)
                    self.assertEqual((trial.branch, trial.now.t), (crew, p.now.t))
                    self.assertEqual(trial.now.wear.care, care)
                    f = trial.frames[-1]
                    fields = ("services", "failures", "service_power", "transfers", "delivered", "saved",
                              "spent", "panels", "food", "water", "outage", "cuts", "missed")
                    self.assertEqual([f.wear.completed, f.wear.failures, f.wear.spent, f.transfers, f.delivered,
                                      f.saved, f.spent, f.fitted, f.food, f.water, f.lost, f.ration, f.hungry],
                                     [int(row[k]) for k in fields])
