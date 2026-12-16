"""Select reference passages independently of the recognizer and caption checker.

The corpus archive and model are user-supplied. No network calls, no audio or
transcript data in the repository. Run with Python 3.11 or newer.
"""
import argparse
from hashlib import file_digest
from pathlib import Path
import re
import subprocess
import tarfile
from tempfile import TemporaryDirectory

ARCHIVES = {
    "39fde525e59672dc6d1551919b1478f724438a95aa55f874b576be21967e6c23": "test-clean",
    "d09c181bba5cf717b3dee7d4d592af11a3ee3a09e08ae025c5506f6ebe961c29": "test-other",
}
MODEL = "921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f"
MARKERS = set("""
ZERO TWO THREE FOUR FIVE SIX SEVEN EIGHT NINE TEN ELEVEN TWELVE THIRTEEN
FOURTEEN FIFTEEN SIXTEEN SEVENTEEN EIGHTEEN NINETEEN TWENTY THIRTY FORTY
FIFTY SIXTY SEVENTY EIGHTY NINETY HUNDRED THOUSAND MILLION BILLION
""".split())
UTTERANCE = re.compile(r"[0-9]+-[0-9]+-[0-9]+\Z")


def sha256(path: Path) -> str:
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def passages(archive: Path) -> dict[str, str]:
    if sha256(archive) not in ARCHIVES:
        raise ValueError("Unexpected SHA-256 for LibriSpeech test-clean or test-other")
    selected = {}
    with tarfile.open(archive, "r|gz") as corpus:
        for member in corpus:
            if not member.isfile() or not member.name.endswith(".trans.txt"):
                continue
            with corpus.extractfile(member) as stream:
                for row in stream.read().decode("utf-8").splitlines():
                    key, reference = row.split(" ", 1)
                    if not UTTERANCE.fullmatch(key) or key in selected:
                        raise ValueError("Unexpected or duplicate ID")
                    if MARKERS.intersection(reference.upper().split()):
                        selected[key] = reference
    return dict(sorted(selected.items()))


def transcribe(archive: Path, model: Path, out: Path, keys: set[str]) -> None:
    if sha256(model) != MODEL:
        raise ValueError("Unexpected SHA-256 for tiny.en")
    seen = set()
    with tarfile.open(archive, "r|gz") as corpus, TemporaryDirectory() as temp:
        audio = Path(temp) / "read.wav"
        for member in corpus:
            if not member.isfile() or not member.name.endswith(".flac"):
                continue
            key = Path(member.name).stem
            if key not in keys:
                continue
            with corpus.extractfile(member) as clip:
                subprocess.run(
                    ["ffmpeg", "-v", "error", "-nostdin", "-y", "-i", "pipe:0",
                     "-ar", "16000", "-ac", "1", "-c:a", "pcm_s16le", str(audio)],
                    input=clip.read(), check=True,
                )
            result = subprocess.run(
                ["whisper-cli", "-ng", "-t", "4", "-l", "en", "-bs", "5",
                 "-tp", "0", "-nf", "-m", str(model), "-f", str(audio),
                 "-osrt", "-of", str(out / key)], capture_output=True,
            )
            if result.returncode or not (out / f"{key}.srt").exists():
                raise ValueError(f"Transcription failed for {key}")
            seen.add(key)
            if len(seen) % 20 == 0:
                print(f"Transcribed {len(seen)} of {len(keys)}", flush=True)
    if keys != seen:
        raise ValueError("Some selected clips were missing")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--model", type=Path, help="Run whisper-cli after selection")
    parser.add_argument("--out", required=True, type=Path, help="A new local directory")
    args = parser.parse_args()
    chosen = passages(args.archive)
    print(f"{len(chosen)} selected references, {len({k.split('-')[0] for k in chosen})} readers", flush=True)
    args.out.mkdir(parents=True, exist_ok=False)
    for key, text in chosen.items():
        (args.out / f"{key}.txt").write_text(text + "\n", encoding="utf-8", newline="\n")
    if args.model:
        transcribe(args.archive, args.model, args.out, set(chosen))
        print("Complete")


if __name__ == "__main__":
    main()
