"""Regression tests for the scorer, independent of a Rust installation."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch
import json
import shutil
import subprocess

import evaluate


class EvaluationTests(TestCase):
    def test_recorded_scores_are_counted_per_pair_without_executing_rust(self):
        with patch.object(evaluate, "predict", side_effect=AssertionError):
            pairs = evaluate.evaluate(None)
        summary = evaluate.summarize(pairs)
        self.assertEqual(summary["pairs"], 32)
        self.assertEqual(summary["discrepancies"], 8)
        self.assertEqual(summary["digits"], {"tp": 7, "fp": 6, "fn": 1, "tn": 18})
        self.assertEqual(summary["cuedecimal"], {"tp": 8, "fp": 0, "fn": 0, "tn": 24})
        self.assertEqual((summary["word_edits"], summary["reference_words"]), (62, 202))
        self.assertEqual(sum(s != "match" for r in pairs for s in r["statuses"]), 9)

    def test_filenames_cue_numbers_and_times_are_excluded_from_digits(self):
        rows = evaluate.evaluate(None)
        batch = next(r for r in rows if r["id"] == "batch" and r["condition"] == "gb_195")
        self.assertEqual(batch["caption"], "The first touch has 60 parts. The second has 16.")
        self.assertFalse(batch["digits"])

    def test_word_distance_counts_insertions_deletions_and_substitutions(self):
        words = evaluate.surface_words("One, two 2,500? $1.50!")
        self.assertEqual(words, ["one", "two", "2,500", "$1.50"])
        self.assertEqual(evaluate.word_edits(words, words), 0)
        self.assertEqual(evaluate.word_edits(words, []), 4)
        self.assertEqual(evaluate.word_edits([], words), 4)
        self.assertEqual(evaluate.word_edits(words, ["one", "two", "2500", "$1.50"]), 1)

    def test_changed_caption_cannot_silently_reuse_its_label(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            for path in evaluate.HERE.glob("*.tsv"):
                shutil.copy(path, root)
            shutil.copytree(evaluate.HERE / "transcripts", root / "transcripts")
            caption = root / "transcripts/us_155/postage.srt"
            caption.write_bytes(caption.read_bytes().replace(b"pounds", b"pence"))
            with patch.object(evaluate, "HERE", root), self.assertRaisesRegex(ValueError, "changed"):
                evaluate.evaluate(None)
            caption.unlink()
            with patch.object(evaluate, "HERE", root), self.assertRaisesRegex(ValueError, "exactly two"):
                evaluate.evaluate(None)

    def test_exit_status_one_is_a_finding_and_two_stops_scoring(self):
        report = json.dumps({
            "schema_version": 1, "cues": 1, "end_ms": 1500,
            "script_values": 1, "caption_values": 0,
            "matched": 0, "flagged": 1, "items": [{"status": "missing"}],
        })
        with patch("evaluate.subprocess.run") as run:
            run.return_value = subprocess.CompletedProcess([], 1, report, "")
            self.assertEqual(evaluate.predict(Path(), Path(), Path()), ["missing"])
            for code in (0, 2):
                run.return_value = subprocess.CompletedProcess([], code, report, "")
                with self.assertRaises(ValueError):
                    evaluate.predict(Path(), Path(), Path())

    def test_partial_and_contradictory_reports_cannot_pass_as_matches(self):
        valid = {
            "schema_version": 1, "cues": 1, "end_ms": 1500,
            "script_values": 1, "caption_values": 1,
            "matched": 1, "flagged": 0, "items": [{"status": "match"}],
        }
        with patch("evaluate.subprocess.run") as run:
            for edit in ({"schema_version": True}, {"matched": True}, {"flagged": 0.0},
                         {"script_values": 2}, {"caption_values": 12}, {"cues": 0},
                         {"error": "other"}, {"items": [{"status": "changed"}]}):
                run.return_value = subprocess.CompletedProcess([], 0, json.dumps(valid | edit), "")
                with self.subTest(edit=edit), self.assertRaises(ValueError):
                    evaluate.predict(Path(), Path(), Path("sample.srt"))

    def test_synthetic_inputs_must_all_be_scorable(self):
        with (patch("evaluate.subprocess.run"), patch("evaluate.checked_statuses", return_value=None),
              self.assertRaisesRegex(ValueError, "no supported reference")):
            evaluate.predict(Path(), Path(), Path("sample.srt"))

    def test_check_rejects_changed_status_even_if_pair_decision_is_still_correct(self):
        rows = evaluate.evaluate(None)
        row = next(r for r in rows if r["id"] == "margin" and r["condition"] == "us_155")
        self.assertTrue(row["cuedecimal"])
        row["statuses"] = ["changed"]
        errors = StringIO()
        with (patch.object(evaluate, "evaluate", return_value=rows),
              patch("sys.argv", ["evaluate.py", "--check"]),
              redirect_stdout(StringIO()), redirect_stderr(errors)):
            self.assertEqual(evaluate.main(), 1)
        self.assertIn("us_155/margin", errors.getvalue())
