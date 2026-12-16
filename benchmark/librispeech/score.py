"""Recount the read-speech results or verify predictions against local files."""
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
FIELDS = ["id", "label", "reason", "prediction", "sha256"]
SPLITS = {
    "test-clean": (194, 38, "1fbb4645723a36fd39477e4a027c481bea9b1148bb44ec3e100706ecbd77a143"),
    "test-other": (225, 33, "ce42dd4616afaee8ae5aa015e96167a77a009150e4b9ebede8ac645173018e69"),
}
PREDICTIONS = {"match", "review", "invalid"}


def records(split: str) -> list[dict[str, str]]:
    total, speakers, digest = SPLITS[split]
    with (HERE / (split + ".tsv")).open(encoding="utf-8", newline="") as f:
        reader = csv.DictReader(f, delimiter="\t")
        if reader.fieldnames != FIELDS + (["initial"] if split == "test-clean" else []):
            raise ValueError("Unexpected column names")
        rows = list(reader)
    ids = [row["id"] for row in rows]
    if len(rows) != total or ids != sorted(set(ids)) or len({i.split("-")[0] for i in ids}) != speakers:
        raise ValueError(f"{split}: missing or duplicate clip IDs or wrong reader count")
    labels = ["id\tlabel\treason\n"]
    for row in rows:
        if (None in row or not all(row.values()) or row["prediction"] not in PREDICTIONS
                or row.get("initial", "match") not in PREDICTIONS
                or row["label"] not in {"match", "review", "uncertain"}
                or not re.fullmatch(r"[0-9]+-[0-9]+-[0-9]+", row["id"])
                or not re.fullmatch(r"[a-f0-9]{64}", row["sha256"])):
            raise ValueError(f"{split}: invalid record")
        labels.append("\t".join(row[field] for field in FIELDS[:3]) + "\n")
    if hashlib.sha256("".join(labels).encode()).hexdigest() != digest:
        raise ValueError(f"{split}: reference labels have changed")
    return rows


def score(rows: list[dict[str, str]], field: str = "prediction") -> dict[str, int]:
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


def verify(rows: list[dict[str, str]], recording: Path, binary: Path, field: str) -> None:
    if not binary.is_file():
        raise ValueError(f"Build the CLI first. Missing {binary}")
    ids = {row["id"] for row in rows}
    for suffix in [".txt", ".srt"]:
        if ids != {file.stem for file in recording.glob("*" + suffix)}:
            raise ValueError(f"Local {suffix} selection differs from the published IDs")
    for row in rows:
        key = row["id"]
        script = recording / (key + ".txt")
        captions = recording / (key + ".srt")
        pair = script.read_bytes() + b"\0" + captions.read_bytes()
        if hashlib.sha256(pair).hexdigest() != row["sha256"]:
            raise ValueError(f"Changed input at {key}. Relabel the new transcript before scoring.")
        run = subprocess.run(
            [str(binary.resolve()), "--json", script, captions],
            capture_output=True, timeout=15, check=False, encoding="utf-8",
        )
        if run.returncode in (0, 1):
            report = json.loads(run.stdout)
            if (report["schema_version"] != 1
                    or int(bool(report["flagged"])) != run.returncode
                    or report["flagged"] + report["matched"] != len(report["items"])):
                raise ValueError(f"Inconsistent report at {key}")
            predicted = "review" if run.returncode else "match"
        elif run.returncode == 2 and "No supported numbers" in json.loads(run.stderr)["error"]:
            predicted = "invalid"
        else:
            raise ValueError(f"Unexpected CLI failure at {key}")
        if predicted != row[field]:
            raise ValueError(f"{key}: expected {row[field]}, got {predicted}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--split", choices=list(SPLITS))
    parser.add_argument("--recording", type=Path, help="Verify locally regenerated TXT and SRT files")
    parser.add_argument("--binary", type=Path, default=HERE.parents[1] / "target/debug/cuedecimal")
    parser.add_argument("--initial", action="store_true", help="Replay the first test-clean parser")
    args = parser.parse_args()
    if args.initial and args.split != "test-clean":
        parser.error("--initial applies only to --split test-clean")
    if args.recording and not args.split:
        parser.error("--recording needs --split")
    field = "initial" if args.initial else "prediction"
    try:
        for split in [args.split] if args.split else SPLITS:
            rows = records(split)
            if args.recording:
                verify(rows, args.recording, args.binary, field)
            mode = "local verification" if args.recording else "recorded predictions"
            print(f"{split} ({mode}, {field})")
            print(json.dumps(score(rows, field), indent=2))
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print(f"Evaluation stopped: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
