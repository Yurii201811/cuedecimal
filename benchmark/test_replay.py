"""Exercise the checked-in CPU tutorial as plain Python with no local CLI."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest import TestCase


class NotebookTests(TestCase):
    def test_replay_from_parent_with_only_the_saved_files(self):
        bench = Path(__file__).resolve().parent
        notebook = json.loads((bench / "replay.ipynb").read_text(encoding="utf-8"))
        code = []
        for cell in notebook["cells"]:
            if cell["cell_type"] == "code":
                self.assertIsNone(cell["execution_count"])
                self.assertEqual(cell["outputs"], [])
                code.append("".join(cell["source"]))

        with TemporaryDirectory() as folder:
            # Use the sibling checkout layout described in the Colab instructions.
            saved = Path(folder) / "cuedecimal" / "benchmark"
            (saved / "librispeech").mkdir(parents=True)
            for name in ("evaluate.py", "*.tsv", "librispeech/score.py",
                         "librispeech/*.tsv", "transcripts/*/*.srt"):
                for path in bench.glob(name):
                    dest = saved / path.relative_to(bench)
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(path, dest)
            run = subprocess.run(
                [sys.executable, "-X", "utf8", "-"], input="\n\n".join(code),
                cwd=folder, capture_output=True, encoding="utf-8", timeout=30,
            )

        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("8 of 32 pairs", run.stdout)
        self.assertIn("Of 43 alerts with a clear label, 19 warranted review.", run.stdout)
        self.assertIn("This group accounts for 6 of the 8 misses.", run.stdout)
        self.assertIn("No built CLI.", run.stdout)
