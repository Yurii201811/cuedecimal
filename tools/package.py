"""Create a small, timestamp-stable CLI ZIP, then run the unpacked executable."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import platform
from stat import S_IFREG
import subprocess
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
PROGRAM = "cuedecimal.exe" if platform.system() == "Windows" else "cuedecimal"
PLATFORMS = {"Darwin": "macos", "Linux": "linux", "Windows": "windows"}
ARCHES = {"amd64": "x64", "x86_64": "x64", "arm64": "arm64", "aarch64": "arm64"}


def target() -> str:
    return f"{PLATFORMS[platform.system()]}-{ARCHES[platform.machine().lower()]}"


def assets() -> dict[str, bytes]:
    command = r".\cuedecimal.exe" if PROGRAM.endswith(".exe") else "./cuedecimal"
    guide = f"""CueDecimal v{VERSION} for {target()}

Unpack the whole folder. Open a terminal here and try the two examples.

{command} examples/launch.txt examples/launch.srt
{command} examples/launch.txt examples/corrected.vtt

The first comparison reports two changes and exits 1. The second exits 0.
Use --json for machine-readable reports. Use --help for input and exit codes.
Review the recording before relying on a match. Reports contain excerpts.

These builds have no publisher signature or notarization. If your computer
does not allow the executable, use the browser edition or build from source.

https://github.com/Yurii201811/cuedecimal/tree/v{VERSION}
"""
    files = {
        PROGRAM: (ROOT / "target" / "release" / PROGRAM).read_bytes(),
        "START-HERE.txt": guide.encode("utf-8"),
    }
    for name in ("LICENSE", "THIRD_PARTY.txt", "examples/launch.txt",
                 "examples/launch.srt", "examples/corrected.vtt"):
        files[name] = (ROOT / name).read_bytes()
    return files


def package() -> Path:
    name = f"CueDecimal-v{VERSION}-{target()}"
    out = ROOT / "dist" / (name + ".zip")
    out.parent.mkdir(exist_ok=True)
    contents = assets()
    with zipfile.ZipFile(out, "w") as archive:
        for path, data in sorted(contents.items()):
            entry = zipfile.ZipInfo(f"{name}/{path}")
            entry.create_system = 3  # Unix mode bits, including executable status
            entry.compress_type = zipfile.ZIP_DEFLATED
            entry.external_attr = (S_IFREG | (0o755 if path == PROGRAM else 0o644)) << 16
            archive.writestr(entry, data)

    with tempfile.TemporaryDirectory() as tmp, zipfile.ZipFile(out) as archive:
        if set(archive.namelist()) != {f"{name}/{path}" for path in contents}:
            raise RuntimeError("Unexpected package contents")
        archive.extractall(tmp)
        folder = Path(tmp) / name
        for path, original in contents.items():
            if (folder / path).read_bytes() != original:
                raise RuntimeError(f"Archive corrupt at {path}")
        exe = folder / PROGRAM
        mode = (archive.getinfo(f"{name}/{PROGRAM}").external_attr >> 16) & 0o777
        if mode != 0o755:
            raise RuntimeError("Missing executable bit")
        exe.chmod(mode)  # Python's extractall ignores the saved Unix mode.
        check_examples(folder, exe)
    return out


def check_examples(folder: Path, exe: Path) -> None:
    def run(*args: str, code: int = 0) -> bytes:
        result = subprocess.run([str(exe), *args], capture_output=True, cwd=folder,
                                timeout=15, check=False)
        if result.returncode != code:
            raise RuntimeError(f"{args} returned {result.returncode}, expected {code}")
        return result.stdout

    if run("--version").decode().strip() != f"cuedecimal {VERSION}":
        raise RuntimeError("Mismatched CLI version")
    for filename, flags in [("launch.srt", 2), ("corrected.vtt", 0)]:
        report = json.loads(run("--json", "examples/launch.txt", "examples/" + filename,
                                code=int(flags > 0)))
        if (report["matched"], report["flagged"]) != (5 - flags, flags):
            raise RuntimeError(f"Unexpected comparison for {filename}")
    run("examples/launch.txt", "missing.vtt", code=2)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--expect-target", help="Fail if this platform differs from the selected runner")
    expected = parser.parse_args().expect_target
    if expected and expected != target():
        raise SystemExit(f"Expected {expected}, running on {target()}")
    output = package()
    print(hashlib.sha256(output.read_bytes()).hexdigest(), " ", output.name, sep="")
