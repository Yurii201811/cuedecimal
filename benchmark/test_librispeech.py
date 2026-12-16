"""Exercise the frozen read-speech scorer without Rust, audio or a model."""
from contextlib import redirect_stderr, redirect_stdout
import hashlib
from io import StringIO
import json
from pathlib import Path
from subprocess import CompletedProcess
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch

from librispeech import prepare, score


def cli(*statuses):
    if not statuses:
        return CompletedProcess([], 2, "", json.dumps({"error": score.NO_NUMBERS}))
    matched = statuses.count("match")
    report = {
        "schema_version": 1, "cues": 1, "end_ms": 1000,
        "matched": matched, "flagged": len(statuses) - matched,
        "script_values": len(statuses) - statuses.count("extra"),
        "caption_values": len(statuses) - statuses.count("missing"),
        "items": [{"status": status, "detail": "private excerpt"} for status in statuses],
    }
    return CompletedProcess([], int(report["flagged"] > 0), json.dumps(report), "")


class ReadSpeechTests(TestCase):
    def test_recorded_scores_and_miss_reasons(self):
        clean = score.records("test-clean")
        self.assertEqual(score.score(clean, "initial")["false_alerts"], 17)
        self.assertEqual(score.score(clean)["false_alerts"], 2)
        other = [dict(row, candidate=row["prediction"]) for row in score.records("test-other")]
        report = score.comparison(other, "prediction")
        self.assertEqual(report["counts"]["changed"], 0)
        self.assertEqual(report["baseline"], report["candidate"])
        self.assertEqual(report["baseline"]["missed"], 8)
        self.assertEqual(report["baseline"]["discrepancies_by_reason"]["changed_unit"],
                         {"caught": 2, "missed": 6, "unscored": 0})

    def test_label_predictions_and_input_hash_are_pinned(self):
        source = score.HERE / "test-clean.tsv"
        header, first, rest = source.read_text().split("\n", 2)
        with TemporaryDirectory() as folder, patch.object(score, "HERE", Path(folder)):
            for field, value in [("label", "review"), ("prediction", "review"),
                                 ("initial", "review"), ("sha256", "0" * 64)]:
                cells = first.split("\t")
                cells[header.split("\t").index(field)] = value
                (Path(folder) / source.name).write_text("\n".join([header, "\t".join(cells), rest]))
                message = "reference labels" if field == "label" else "recorded predictions"
                with self.subTest(field=field), self.assertRaisesRegex(ValueError, message):
                    score.records("test-clean")

    def test_cli_statuses_counts_exit_and_error_must_agree(self):
        self.assertEqual(score.prediction(cli("match"), "clip"), "match")
        mixed = cli("match", "changed", "unit_changed", "extra", "missing")
        self.assertEqual(score.prediction(mixed, "clip"), "review")
        self.assertEqual(score.prediction(cli(), "clip"), "invalid")
        valid = json.loads(cli("match").stdout)
        for edit in ({"items": [], "matched": 0}, {"items": [{"status": "changed"}]},
                     {"items": [None]}, {"items": [{}]}, {"items": [{"status": []}]},
                     {"matched": True}, {"flagged": False}, {"matched": 1.0},
                     {"schema_version": True}, {"script_values": 2}, {"caption_values": -1}):
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                score.prediction(CompletedProcess([], 0, json.dumps(valid | edit), ""), "clip")
        for run in (cli("unknown"), CompletedProcess([], 0, mixed.stdout, ""),
                    CompletedProcess([], 0, "[]", ""), CompletedProcess([], 2, "", "malformed"),
                    CompletedProcess([], 2, "", '{"error":"No supported numbers on disk"}'),
                    CompletedProcess([], 2, "unexpected", cli().stderr),
                    CompletedProcess([], 3, "", cli().stderr)):
            with self.subTest(code=run.returncode), self.assertRaises(ValueError):
                score.prediction(run, "clip")

    def replay(self, cases, *, compare=True, drift=False):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            rows = []
            text, caption = b"PRIVATE SCRIPT\n", b"PRIVATE CAPTION"
            for i, (label, before, _) in enumerate(cases):
                key = f"1-2-{i:04}"
                (root / f"{key}.txt").write_bytes(text)
                (root / f"{key}.srt").write_bytes(caption)
                digest = hashlib.sha256(text + b"\0" + caption).hexdigest()
                rows.append(dict(id=key, label=label, prediction=before, reason="example", sha256=digest))
            if drift:
                (root / f"{key}.srt").write_bytes(b"CHANGED CAPTION")
            args = ["score.py", "--split", "test-clean", "--recording", folder, "--binary", __file__]
            if compare:
                args.append("--compare")
            out, err = StringIO(), StringIO()
            with (patch("sys.argv", args), patch.object(score, "records", return_value=rows),
                  patch.object(score.subprocess, "run", side_effect=[case[2] for case in cases]) as run,
                  redirect_stdout(out), redirect_stderr(err)):
                code = score.main()
            self.assertNotIn("private", (out.getvalue() + err.getvalue()).lower())
            return code, out.getvalue(), err.getvalue(), run.call_count

    def test_compare_lists_all_changes_even_when_errors_and_fixes_cancel(self):
        cases = [
            ("match", "review", cli("match")), ("review", "review", cli("match")),
            ("match", "match", cli()), ("review", "invalid", cli("changed")),
            ("uncertain", "invalid", cli("match")), ("match", "match", cli("match")),
        ]
        code, out, err, calls = self.replay(cases)
        self.assertEqual((code, err, calls), (1, "", len(cases)))
        report = json.loads(out)
        self.assertEqual(report["counts"], dict(changed=5, fixes=1, regressions=1, newly_invalid=1,
                                                recovered=1, uncertain=1))
        self.assertEqual(report["changes"]["regressions"], [
            dict(id="1-2-0001", reason="example", label="review", before="review", after="match")
        ])
        self.assertEqual(self.replay([cases[2]])[0], 1)
        self.assertEqual(self.replay([("uncertain", "review", cli())])[0], 0)
        self.assertEqual(self.replay([cases[0], cases[3], cases[4]])[0], 0)
        self.assertEqual(self.replay([("match", "invalid", cli("changed"))])[0], 1)

    def test_exact_verification_stops_first_and_bad_inputs_never_score(self):
        cases = [("match", "review", cli("match"))] * 2
        code, out, err, calls = self.replay(cases, compare=False)
        self.assertEqual((code, out, calls), (2, "", 1))
        self.assertIn("expected review, got match", err)
        code, out, err, calls = self.replay(cases, drift=True)
        self.assertEqual((code, out, calls), (2, "", 0))
        self.assertIn("Changed input at 1-2-0001", err)
        bad = CompletedProcess([], 2, "", "PRIVATE DIAGNOSTIC")
        self.assertEqual(self.replay([("match", "invalid", bad)])[:2], (2, ""))

    def test_compare_requires_a_split_and_recordings(self):
        for args in (["--split", "test-other"], ["--recording", "."]):
            with (self.subTest(args=args), patch("sys.argv", ["score.py", "--compare", *args]),
                  redirect_stderr(StringIO()), self.assertRaises(SystemExit) as error):
                score.main()
            self.assertEqual(error.exception.code, 2)

    def test_generated_reference_ends_in_lf(self):
        with TemporaryDirectory() as folder, redirect_stdout(StringIO()):
            out = Path(folder) / "references"
            with (patch("sys.argv", ["prepare.py", "archive", "--out", str(out)]),
                  patch.object(prepare, "passages", return_value={"1-2-0003": "FOUR"})):
                prepare.main()
            self.assertEqual((out / "1-2-0003.txt").read_bytes(), b"FOUR\n")
