"""Evaluate numeric review decisions on the 32 frozen English caption pairs."""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
DEFAULT_BINARY = HERE.parent / "target" / "debug" / ("cuedecimal.exe" if sys.platform == "win32" else "cuedecimal")
CONDITIONS = ("us_155", "gb_195")
STATUSES = {"match", "changed", "unit_changed", "missing", "extra"}


def table(filename: str, *keys: str) -> dict:
    rows = {}
    with (HERE / filename).open(encoding="utf-8", newline="") as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            key = tuple(row[field] for field in keys)
            if key in rows or None in row or not all(row.values()):
                raise ValueError(f"{filename}: duplicate or incomplete row {key}")
            rows[key] = row
    return rows


def caption_text(data: bytes) -> str:
    """Read the simple whisper-cli SRT output, excluding indexes and timestamps."""
    cues = []
    for block in data.decode("utf-8-sig").strip().split("\n\n"):
        lines = block.splitlines()
        if len(lines) < 3 or not lines[0].isdigit() or " --> " not in lines[1]:
            raise ValueError("expected a whisper-cli SRT block")
        cues.extend(line.strip() for line in lines[2:])
    return " ".join(cues)


def surface_words(text: str) -> list[str]:
    return [word for token in text.lower().split() if (word := token.strip(".,:;!?"))]


def word_edits(reference: list[str], hypothesis: list[str]) -> int:
    """Levenshtein distance with unit cost per word insertion, deletion or substitution."""
    previous = list(range(len(hypothesis) + 1))
    for i, left in enumerate(reference, 1):
        row = [i]
        for j, right in enumerate(hypothesis, 1):
            row.append(min(row[-1] + 1, previous[j] + 1, previous[j - 1] + (left != right)))
        previous = row
    return previous[-1]


def predict(binary: Path, script: Path, captions: Path) -> list[str]:
    run = subprocess.run(
        [binary, "--json", script, captions], capture_output=True,
        encoding="utf-8", timeout=15, check=False,
    )
    if run.returncode not in (0, 1):
        raise ValueError(f"{captions.name}: CLI exit {run.returncode}. {run.stderr.strip()}")
    report = json.loads(run.stdout)
    statuses = [item["status"] for item in report["items"]]
    marked = len(statuses) - statuses.count("match")
    if (report["schema_version"] != 1 or not statuses or not set(statuses) <= STATUSES
            or report["flagged"] != marked or report["matched"] != len(statuses) - marked
            or run.returncode != int(marked > 0)):
        raise ValueError(f"{captions.name}: inconsistent CLI report or exit code")
    return statuses


def evaluate(binary: Path | None) -> list[dict]:
    prompts = table("prompts.tsv", "id")
    labels = table("labels.tsv", "condition", "id")
    saved = table("predictions.tsv", "condition", "id")
    keys = [(voice, name) for name, in prompts for voice in CONDITIONS]
    files = set((HERE / "transcripts").rglob("*.srt"))
    paths = {key: HERE / "transcripts" / key[0] / (key[1] + ".srt") for key in keys}
    if len(keys) != 32 or labels.keys() != paths.keys() or saved.keys() != paths.keys() or files != set(paths.values()):
        raise ValueError("expected 16 prompts with exactly two labelled captions and predictions each")

    pairs = []
    with TemporaryDirectory() as temp:
        script_file = Path(temp) / "script.txt"
        for key, captions in paths.items():
            voice, name = key
            script = prompts[(name,)]["script"]
            script_bytes = (script + "\n").encode("utf-8")
            data = captions.read_bytes()
            digest = hashlib.sha256(script_bytes + b"\0" + data).hexdigest()
            label = labels[key]["discrepancy"]
            recorded = saved[key]["statuses"].split(",")
            if digest != saved[key]["pair_sha256"]:
                raise ValueError(f"{key}: script or transcript changed. Relabel new inputs separately.")
            if label not in {"yes", "no"} or not set(recorded) <= STATUSES:
                raise ValueError(f"{key}: invalid label or saved statuses")

            text = caption_text(data)
            words = surface_words(script)
            statuses = recorded
            if binary is not None:
                script_file.write_bytes(script_bytes)
                statuses = predict(binary, script_file, captions)
            pairs.append({
                "condition": voice, "id": name, "script": script, "caption": text,
                "expected": label == "yes", "reason": labels[key]["reason"],
                "digits": re.findall(r"[0-9]+", script) != re.findall(r"[0-9]+", text),
                "cuedecimal": any(status != "match" for status in statuses),
                "statuses": statuses, "recorded_statuses": recorded,
                "word_edits": word_edits(words, surface_words(text)), "reference_words": len(words),
            })
    return pairs


def summarize(pairs: list[dict]) -> dict:
    summary = {
        "pairs": len(pairs),
        "discrepancies": sum(row["expected"] for row in pairs),
        "word_edits": sum(row["word_edits"] for row in pairs),
        "reference_words": sum(row["reference_words"] for row in pairs),
    }
    for method in ("digits", "cuedecimal"):
        counts = {"tp": 0, "fp": 0, "fn": 0, "tn": 0}
        for row in pairs:
            correct = row[method] == row["expected"]
            counts[("t" if correct else "f") + ("p" if row[method] else "n")] += 1
        summary[method] = counts
    return summary


def print_report(report: dict) -> None:
    print(f"CueDecimal · {report['source']} · each script/caption pair counts once")
    print("Sample    Method         TP   FP   FN   TN")
    for group, summary in report["summary"].items():
        for method in ("digits", "cuedecimal"):
            values = summary[method]
            print(f"{group:9} {method:12} {values['tp']:4} {values['fp']:4} {values['fn']:4} {values['tn']:4}")
    totals = report["summary"]["all"]
    print(f"\nSurface word edits: {totals['word_edits']} / {totals['reference_words']} reference words")
    print("\nFalse alerts and misses")
    for row in report["pairs"]:
        for method in ("digits", "cuedecimal"):
            if row[method] != row["expected"]:
                error = "false alert" if row[method] else "miss"
                print(f"{method} {error} · {row['condition']}/{row['id']} · {row['reason']}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, help="Path to the built CLI (default: target/debug/cuedecimal)")
    parser.add_argument("--json", action="store_true", help="Include every pair and its adjudication")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--recorded", action="store_true", help="Score the saved v0.1.0 statuses without running Rust")
    mode.add_argument("--check", action="store_true", help="Fail on changed statuses or a wrong review decision")
    args = parser.parse_args()
    if args.recorded and args.binary:
        parser.error("--recorded does not run a binary")
    try:
        binary = None if args.recorded else (args.binary or DEFAULT_BINARY).resolve()
        pairs = evaluate(binary)
    except (ValueError, OSError, KeyError, TypeError, csv.Error, subprocess.TimeoutExpired) as exc:
        print(f"Evaluation stopped: {exc}", file=sys.stderr)
        return 2
    summary = {"all": summarize(pairs)}
    for voice in CONDITIONS:
        summary[voice] = summarize([row for row in pairs if row["condition"] == voice])
    report = {"source": "saved v0.1.0" if args.recorded else "live CLI", "summary": summary, "pairs": pairs}
    if args.json:
        print(json.dumps(report, indent=2, ensure_ascii=False))
    else:
        print_report(report)
    if args.check:
        failures = [f"{r['condition']}/{r['id']}" for r in pairs
                    if r["statuses"] != r["recorded_statuses"] or r["cuedecimal"] != r["expected"]]
        if failures:
            print(f"Check failed for {', '.join(failures)}", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
