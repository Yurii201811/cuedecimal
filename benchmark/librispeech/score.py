"""Recount, verify or compare read-speech predictions against frozen inputs."""
from __future__ import annotations

import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
Rows = list[dict[str, str]]
FIELDS = ["id", "label", "reason", "prediction", "sha256"]
SPLITS = {
    "test-clean": (194, 38, "1fbb4645723a36fd39477e4a027c481bea9b1148bb44ec3e100706ecbd77a143"),
    "test-other": (225, 33, "ce42dd4616afaee8ae5aa015e96167a77a009150e4b9ebede8ac645173018e69"),
}
# Independent of the original label digests above. Covers IDs, both prediction
# columns when present, and the SHA-256 of each script/caption pair.
BASELINES = {
    "test-clean": "af66c290a307e5e8afb6eb73f09a9ce4c6f36ebe7f9f4f5b752e4eca02f662e6",
    "test-other": "2d1d53a7f7545f60dddc4b61308aeb19f49a43a70f68fc8da1602d2ff76996d6",
}
PREDICTIONS = {"match", "review", "invalid"}
STATUSES = ("match", "changed", "unit_changed", "missing", "extra")
NO_NUMBERS = "No supported numbers found in the script. Check that the reference contains a quantity."
DEFAULT_BINARY = HERE.parents[1] / "target/debug" / ("cuedecimal.exe" if sys.platform == "win32" else "cuedecimal")


def digest(rows: Rows, columns: list[str]) -> str:
    lines = ["\t".join(columns)]
    lines.extend("\t".join(row[key] for key in columns) for row in rows)
    return hashlib.sha256(("\n".join(lines) + "\n").encode()).hexdigest()


def records(split: str) -> Rows:
    total, speakers, labels = SPLITS[split]
    columns = FIELDS + (["initial"] if split == "test-clean" else [])
    with (HERE / (split + ".tsv")).open(encoding="utf-8", newline="") as f:
        reader = csv.DictReader(f, delimiter="\t", strict=True)
        if reader.fieldnames != columns:
            raise ValueError("Unexpected column names")
        rows = list(reader)
    for row in rows:
        if (None in row or not all(row.values()) or row["prediction"] not in PREDICTIONS
                or row.get("initial", "match") not in PREDICTIONS
                or row["label"] not in {"match", "review", "uncertain"}
                or not re.fullmatch(r"[0-9]+-[0-9]+-[0-9]+", row["id"])
                or not re.fullmatch(r"[a-f0-9]{64}", row["sha256"])):
            raise ValueError(f"{split}: invalid record")
    ids = [row["id"] for row in rows]
    if len(rows) != total or ids != sorted(set(ids)) or len({i.split("-")[0] for i in ids}) != speakers:
        raise ValueError(f"{split}: missing or duplicate clip IDs or wrong reader count")
    if digest(rows, columns[:3]) != labels:
        raise ValueError(f"{split}: reference labels have changed")
    if digest(rows, ["id", *columns[3:]]) != BASELINES[split]:
        raise ValueError(f"{split}: recorded predictions or input digests have changed")
    return rows


def score(rows: Rows, field: str = "prediction") -> dict[str, int]:
    pairs = Counter((row["label"], row[field]) for row in rows)
    return {
        "selected": len(rows),
        "caught": pairs["review", "review"],
        "false_alerts": pairs["match", "review"],
        "missed": pairs["review", "match"],
        "clear": pairs["match", "match"],
        "unscored": pairs["match", "invalid"] + pairs["review", "invalid"],
        "uncertain": sum(pairs["uncertain", state] for state in PREDICTIONS),
    }


def checked_statuses(run: subprocess.CompletedProcess, key: str) -> list[str] | None:
    """Only the CLI's specific unsupported-reference error is a valid abstention."""
    try:
        report = json.loads(run.stderr if run.returncode == 2 else run.stdout)
    except ValueError:
        raise ValueError(f"Invalid CLI JSON at {key}") from None
    if run.returncode == 2 and report == {"error": NO_NUMBERS} and not run.stdout:
        return None
    if run.returncode not in (0, 1) or run.stderr or not isinstance(report, dict) or "error" in report:
        raise ValueError(f"Unexpected CLI failure at {key}")

    items = report.get("items")
    counts = ("schema_version", "matched", "flagged", "script_values", "caption_values", "cues", "end_ms")
    if (any(type(report.get(k)) is not int or report[k] < 0 for k in counts)
            or report["schema_version"] != 1 or not report["cues"] or not report["script_values"]
            or not isinstance(items, list) or not items
            or any(not isinstance(item, dict) or item.get("status") not in STATUSES for item in items)):
        raise ValueError(f"Invalid report at {key}")
    ordered = [item["status"] for item in items]
    statuses = Counter(ordered)
    flagged = len(items) - statuses["match"]
    if (report["matched"] != statuses["match"] or report["flagged"] != flagged
            or report["script_values"] != len(items) - statuses["extra"]
            or report["caption_values"] != len(items) - statuses["missing"]
            or run.returncode != int(flagged > 0)):
        raise ValueError(f"Inconsistent report at {key}")
    return ordered


def prediction(run: subprocess.CompletedProcess, key: str) -> str:
    statuses = checked_statuses(run, key)
    if statuses is None:
        return "invalid"
    return "review" if any(status != "match" for status in statuses) else "match"


def verify(rows: Rows, recording: Path, binary: Path, field: str, *, compare: bool = False) -> Rows:
    if not binary.is_file():
        raise ValueError(f"Build the CLI first. Missing {binary}")
    ids = {row["id"] for row in rows}
    for suffix in [".txt", ".srt"]:
        if ids != {file.stem for file in recording.glob("*" + suffix)}:
            raise ValueError(f"Local {suffix} selection differs from the published IDs")
    inputs = []
    for row in rows:
        key = row["id"]
        script = recording / (key + ".txt")
        captions = recording / (key + ".srt")
        pair = script.read_bytes() + b"\0" + captions.read_bytes()
        if hashlib.sha256(pair).hexdigest() != row["sha256"]:
            raise ValueError(f"Changed input at {key}. Relabel the new transcript before scoring.")
        inputs.append((row, script, captions))

    results = []
    for row, script, captions in inputs:
        key = row["id"]
        run = subprocess.run(
            [str(binary.resolve()), "--json", script, captions],
            capture_output=True, timeout=15, check=False, encoding="utf-8",
        )
        predicted = prediction(run, key)
        if not compare and predicted != row[field]:
            raise ValueError(f"{key}: expected {row[field]}, got {predicted}")
        results.append({**row, "candidate": predicted})
    return results


def comparison(rows: Rows, field: str) -> dict:
    def summary(column: str) -> dict:
        discrepancies = Counter((row["reason"], row[column]) for row in rows if row["label"] == "review")
        reasons = {
            reason: {"caught": discrepancies[reason, "review"], "missed": discrepancies[reason, "match"],
                     "unscored": discrepancies[reason, "invalid"]}
            for reason in sorted({key for key, _ in discrepancies})
        }
        return {**score(rows, column), "discrepancies_by_reason": reasons}

    changes = {name: [] for name in ("fixes", "regressions", "newly_invalid", "recovered", "uncertain")}
    for row in rows:
        before, after = row[field], row["candidate"]
        if before == after:
            continue
        if row["label"] == "uncertain":
            group = "uncertain"
        elif after == "invalid":
            group = "newly_invalid"
        elif after != row["label"]:
            group = "regressions"
        else:
            group = "recovered" if before == "invalid" else "fixes"
        changes[group].append({"id": row["id"], "reason": row["reason"], "label": row["label"],
                               "before": before, "after": after})
    counts = {name: len(group) for name, group in changes.items()}
    return {
        "baseline_field": field,
        "baseline": summary(field),
        "candidate": summary("candidate"),
        "counts": {"changed": sum(counts.values()), **counts},
        "changes": changes,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--split", choices=list(SPLITS))
    parser.add_argument("--recording", type=Path, help="Verify locally regenerated TXT and SRT files")
    parser.add_argument("--binary", type=Path, default=DEFAULT_BINARY)
    parser.add_argument("--initial", action="store_true", help="Replay the first test-clean parser")
    parser.add_argument("--compare", action="store_true", help="Compare all local decisions and print JSON")
    args = parser.parse_args()
    if args.compare and not args.recording:
        parser.error("--compare needs --recording and --split")
    if args.initial and args.split != "test-clean":
        parser.error("--initial applies only to --split test-clean")
    if args.recording and not args.split:
        parser.error("--recording needs --split")
    field = "initial" if args.initial else "prediction"
    try:
        for split in [args.split] if args.split else SPLITS:
            rows = records(split)
            if args.recording:
                rows = verify(rows, args.recording, args.binary, field, compare=args.compare)
            if args.compare:
                report = comparison(rows, field)
                print(json.dumps({"split": split, **report}, indent=2))
                counts = report["counts"]
                return int(counts["regressions"] + counts["newly_invalid"] > 0)
            mode = "local verification" if args.recording else "recorded predictions"
            print(f"{split} ({mode}, {field})")
            print(json.dumps(score(rows, field), indent=2))
    except (OSError, ValueError, csv.Error, subprocess.SubprocessError) as error:
        print(f"Evaluation stopped: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
