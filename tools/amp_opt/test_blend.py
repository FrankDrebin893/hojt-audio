"""Tests of blend.py on fixtures. Run: python -m unittest discover -s tools/amp_opt -p 'test_*.py'"""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import blend as bl

BASE = {
    "stage_count": "2",
    "mud_cut": "300, 1.0, -2.0",
    "focus": "900, 1.0, 0.0",
    "air_shelf": "6000, 3.0",
    "cab.bite": "3000, 1.0, 4.0",
    "makeup_db": "0, 0, 0, 0, 0",
    "fizz_hz": "none",
    "stage0.gain_db": "10, 16, 22",
    "stage1.gain_db": "8, 12, 16",
    "stage2.gain_db": "1, 2, 3",
    "stage0.bias_shift": "0.1",
}


def mix(a, b, f):
    return a + f * (b - a)


class BlendTests(unittest.TestCase):
    def test_off_filter_keeps_its_frequency_and_q(self):
        tuned = {"mud_cut": "420, 2.0, 0.0"}
        out, notes = bl.blend(BASE, tuned, 0.5)
        self.assertEqual(out["mud_cut"][:2], [300.0, 1.0])
        self.assertAlmostEqual(out["mud_cut"][2], -1.0)
        self.assertTrue(any("frequency and Q kept" in n for n in notes))

    def test_filter_off_in_both_is_unchanged(self):
        out, _ = bl.blend(BASE, {"focus": "1500, 1.5, 0.0"}, 0.5)
        self.assertEqual(out["focus"], [900.0, 1.0, 0.0])

    def test_filter_off_in_base_takes_tuned_frequency(self):
        out, _ = bl.blend(BASE, {"focus": "1500, 1.5, 4.0"}, 0.25)
        self.assertEqual(out["focus"][:2], [1500.0, 1.5])
        self.assertAlmostEqual(out["focus"][2], 1.0)

    def test_on_filter_is_blended(self):
        out, _ = bl.blend(BASE, {"cab.bite": "3400, 1.2, 6.0"}, 0.5)
        self.assertEqual([round(v, 6) for v in out["cab.bite"]], [3200.0, 1.1, 5.0])

    def test_off_shelf_keeps_its_frequency(self):
        out, _ = bl.blend(BASE, {"air_shelf": "8000, 0.0"}, 0.5)
        self.assertEqual(out["air_shelf"][0], 6000.0)
        self.assertAlmostEqual(out["air_shelf"][1], 1.5)

    def test_non_monotonic_gain_is_refused(self):
        # 22 -> 4 at the top and 16 -> 30 in the middle: the blend's g5 passes g10
        tuned = {"stage0.gain_db": "10, 30, 4"}
        with self.assertRaises(bl.BlendError):
            bl.blend(BASE, tuned, 0.5)

    def test_monotonic_gain_is_blended(self):
        out, _ = bl.blend(BASE, {"stage0.gain_db": "12, 18, 24"}, 0.5)
        self.assertEqual(out["stage0.gain_db"], [11.0, 17.0, 23.0])

    def test_a_field_the_amp_does_not_read_is_skipped_with_a_line(self):
        out, notes = bl.blend(BASE, {"stage2.gain_db": "5, 6, 7", "stage0.bias_shift": "0.3"}, 0.5, {"stage0.bias_shift"})
        self.assertEqual(out, {})
        self.assertTrue(any(n.startswith("stage2.gain_db: skipped") for n in notes))
        self.assertTrue(any(n.startswith("stage0.bias_shift: skipped") for n in notes))

    def test_none_is_left_alone(self):
        out, notes = bl.blend(BASE, {"fizz_hz": "9000"}, 0.5)
        self.assertEqual(out, {})
        self.assertTrue(any("none" in n for n in notes))

    def test_repeat_array_is_read_and_written_back(self):
        self.assertEqual(bl.parse_values("[0.0; 5]"), [0.0] * 5)
        out, _ = bl.blend(BASE, {"makeup_db": "[0.5; 5]"}, 0.5)
        self.assertEqual(out["makeup_db"], [0.25] * 5)
        text = bl.overrides_text(out)
        self.assertIn("makeup_db = 0.25, 0.25, 0.25, 0.25, 0.25", text)
        self.assertEqual(bl.parse_values("[1, 2, 3]"), [1.0, 2.0, 3.0])

    def test_fraction_zero_equals_the_baked_set(self):
        tuned = {k: v for k, v in BASE.items() if k not in ("stage_count", "fizz_hz", "stage2.gain_db")}
        tuned["mud_cut"] = "420, 2.0, -6.0"
        out, _ = bl.blend(BASE, tuned, 0.0)
        for key, vals in out.items():
            self.assertEqual(vals, bl.parse_values(BASE[key]), key)
        # And through the text a run writes
        written = bl.parse_overrides(bl.overrides_text(out))
        for key, raw in written.items():
            self.assertEqual(bl.parse_values(raw), bl.parse_values(BASE[key]), key)

    def test_an_unknown_key_is_refused(self):
        with self.assertRaises(bl.BlendError):
            bl.blend(BASE, {"nope": "1"}, 0.5)


def report(rows):
    lines = ["Spectrum of the chords in octave bands, dB relative to the whole signal", "Hz from            100     200     400"]
    lines.append("dry               -10.0   -12.0   -14.0")
    for name, gain, bands in rows:
        lines.append(f"{name:<8}{gain:>4}  " + "".join(f"{b:>8.1f}" for b in bands))
    lines.append("")
    lines.append("Tightness: next section")
    return "\n".join(lines)


class LimitTests(unittest.TestCase):
    BEFORE = report([("Clear", "0.0", [-10, -12, -14]), ("Glow", "0.0", [-8, -12, -14]), ("Song", "0.0", [-4, -12, -14])])

    def test_parse(self):
        edges, amps = bl.parse_spectrum(self.BEFORE)
        self.assertEqual(edges, ["100", "200", "400"])
        self.assertEqual(amps["Glow"]["0.0"], [-8.0, -12.0, -14.0])
        self.assertNotIn("dry", amps)

    def test_a_blend_that_keeps_the_differences_passes(self):
        after = report([("Clear", "0.0", [-10, -12, -14]), ("Glow", "0.0", [-8.5, -12, -14]), ("Song", "0.0", [-4, -12, -14])])
        self.assertEqual(bl.check_limit(self.BEFORE, after), [])

    def test_a_pair_that_comes_a_dB_closer_fails_and_is_named(self):
        # Glow moves 1.5 dB towards Song in the first band: Glow-Song 4 -> 2.5 dB
        after = report([("Clear", "0.0", [-10, -12, -14]), ("Glow", "0.0", [-5.5, -12, -14]), ("Song", "0.0", [-4, -12, -14])])
        broken = bl.check_limit(self.BEFORE, after)
        self.assertEqual(len(broken), 1)
        self.assertIn("Glow and Song", broken[0])
        self.assertIn("from 100 Hz", broken[0])

    def test_a_report_without_the_section_is_an_error(self):
        with self.assertRaises(bl.BlendError):
            bl.check_limit("nothing", self.BEFORE)


class StepTests(unittest.TestCase):
    def test_the_first_failed_step_stops_the_chain(self):
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "ran"
            failed = bl.run_steps(["true", "exit 3", f"touch {marker}"], echo=lambda _: None)
            self.assertEqual(failed, ("exit 3", 3))
            self.assertFalse(marker.exists())

    def test_all_passing_steps_return_none(self):
        self.assertIsNone(bl.run_steps(["true", "true"], echo=lambda _: None))


if __name__ == "__main__":
    unittest.main()
