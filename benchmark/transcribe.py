"""Reproduce the two synthetic speech conditions locally without network access."""
from __future__ import annotations

import argparse
import csv
from hashlib import sha256
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
MODEL_DIGEST = "921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f"
CONDITIONS = {"us_155": ("en-us", "155"), "gb_195": ("en-gb", "195")}


def run(*args: object) -> None:
    subprocess.run([str(arg) for arg in args], check=True, stdout=subprocess.DEVNULL)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", type=Path, required=True, help="ggml-tiny.en.bin")
    parser.add_argument("--out", type=Path, required=True, help="A new output directory")
    args = parser.parse_args()
    with args.model.open("rb") as model:
        digest = sha256()
        for block in iter(lambda: model.read(1024 * 1024), b""):
            digest.update(block)
    if digest.hexdigest() != MODEL_DIGEST:
        parser.error("model SHA-256 does not match the documented tiny.en checkpoint")
    with (HERE / "prompts.tsv").open(encoding="utf-8", newline="") as stream:
        prompts = list(csv.DictReader(stream, delimiter="\t"))
    args.out.mkdir(parents=True, exist_ok=False)
    with TemporaryDirectory() as temp:
        raw = Path(temp) / "voice.wav"
        audio = Path(temp) / "mono.wav"
        for condition, (voice, speed) in CONDITIONS.items():
            folder = args.out / condition
            folder.mkdir()
            for row in prompts:
                run("espeak-ng", "-v", voice, "-s", speed, "-w", raw, row["speech"])
                run("ffmpeg", "-nostdin", "-y", "-v", "error", "-i", raw,
                    "-ar", "16000", "-ac", "1", "-c:a", "pcm_s16le", audio)
                run("whisper-cli", "-ng", "-t", "4", "-l", "en", "-bs", "5",
                    "-tp", "0", "-nf", "-m", args.model, "-f", audio, "-osrt",
                    "-of", folder / row["id"])
                print(condition, row["id"], flush=True)


if __name__ == "__main__":
    main()
