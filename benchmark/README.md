# Can a caption change a price without changing the digits?

The script says **Postage costs 50 pence.** Two synthetic recordings produced these captions.

| Caption | Surface word edits | Digit check | CueDecimal | Reference judgement |
| --- | ---: | --- | --- | --- |
| [postage cost 50 pounds.](transcripts/us_155/postage.srt) | 2 of 4 | Clear | Review | The price is 100 times higher. |
| [Postage costs 50p.](transcripts/gb_195/postage.srt) | 2 of 4 | Clear | Clear | The price is unchanged. |

A reviewer needs to inspect the first price even though both captions contain the same digits. The second uses ordinary shorthand.

## Replay the sample

Run from the repository root with Python 3.10 or newer. The scorer uses only the standard library. No speech model or audio is required.

```bash
# Recompute the counts from the recorded v0.1.0 predictions
python3 benchmark/evaluate.py --recorded

# Check the current executable on all 32 script and caption pairs
cargo build --locked
python3 benchmark/evaluate.py --check
```

The first Cargo build may download dependencies. Once the binary exists, scoring works offline. Use `--binary path/to/cuedecimal` for a different build. Add `--json` for the caption text, reference judgement, reason, per-file results and word edit counts.

The [CPU notebook](replay.ipynb) walks through both methods and the [419 selected audiobook passages](librispeech/). Use Python 3.11 or newer in Jupyter or a Colab CPU runtime. The notebook lets you compare false alerts before and after a parser change and count missed unit changes separately from omissions. The final cell tells you whether it also executed Rust on the 32 synthetic pairs.

## Results on the saved captions

Each script and SRT file is **one example**. A positive means a numeric discrepancy warrants review. The [32 original transcripts](transcripts/) come from 16 prompts, each spoken twice. Eight files contain a discrepancy. The [weekly rates example](transcripts/gb_195/rates.srt) contains two wrong amounts, so those eight files contain nine individual findings.

| Pairs | Method | Caught | False alerts | Missed | Correctly clear |
| --- | --- | ---: | ---: | ---: | ---: |
| All 32 | Digit runs | 7 | 6 | 1 | 18 |
| All 32 | CueDecimal v0.1.0 | 8 | 0 | 0 | 24 |
| US voice, speed 155 | Digit runs | 3 | 3 | 1 | 9 |
| US voice, speed 155 | CueDecimal v0.1.0 | 4 | 0 | 0 | 12 |
| GB voice, speed 195 | Digit runs | 4 | 3 | 0 | 9 |
| GB voice, speed 195 | CueDecimal v0.1.0 | 4 | 0 | 0 | 12 |

**Treat this as a regression test.** These examples were available during development. The prompts target features the parser supports. There is no held-out set, independent panel of annotators or evidence of performance across human speakers. Changing the voice and speed together also prevents attributing differences to either one. The counts describe only these files.

## What got counted

- **Reference labels.** A coding assistant compared each [written script](prompts.tsv) and transcript by inspection before seeing the CLI predictions for this evaluation. The [answer key](labels.tsv) gives a reason for every judgement. A missing, extra or changed quantity counts, including a change of unit. Equivalent expressions such as `$0.25` and `25 cents` agree. In [the US margin clip](transcripts/us_155/margin.srt), “free” replaces “three”, leaving no quantity. A mistake elsewhere in the sentence does not affect the numeric label.
- **Digit runs.** This deliberately simple baseline compares the ordered lists returned by `re.findall(r"[0-9]+", text)` on the script and joined cue text. Cue numbers and timestamps are excluded. It ignores units and treats punctuation as a separator. It missed the pounds error. Its six false alerts came from `$0.25` versus `25 cents`, `$13` versus `$13.00` and `2500` versus `2,500` in both voices. A stronger baseline with currency or number normalization could do better.
- **CueDecimal.** The scorer runs `cuedecimal --json script.txt captions.srt`. One or more flagged items means review. A correct file-level alert alone says nothing about exact timing, the number of changed mentions or the quality of the suggested explanation.
- **Surface word edits.** The script and caption text are lowercased, split on whitespace and stripped of `.,:;!?` at word boundaries. The total Levenshtein distance is **62 edits across 202 written reference words**. Each word insertion, deletion and substitution costs one. Formatting differences count here, so this statistic is sensitive to how numbers are written. It is unsuitable for comparing speech models. [“Opens” becoming “opened”](transcripts/us_155/split.srt) and [2027 becoming 2021](transcripts/gb_195/split.srt) each cost one edit. Only the latter changes the year.

## Check the evidence

[Saved predictions](predictions.tsv) contain the ordered item statuses from the v0.1.0 CLI. Each row carries a SHA-256 digest over the UTF-8 script plus a final LF, a zero byte, then the exact SRT bytes. A changed input needs fresh review. The scorer rejects incomplete sets and reports CLI input errors separately from findings.

`--check` is for CI. It exits 0 if the live statuses match the snapshot and all file-level decisions agree with the labels, 1 for a mismatch and 2 if evaluation could not finish. In regular reporting mode an evaluation can finish successfully even when predictions are wrong. Both speech tests check the CLI schema, item statuses, integer totals and exit code before scoring. A synthetic reference without a supported number stops the exercise.

To test both scorers and replay the notebook cells, run `python3 -m unittest discover -s benchmark` with Python 3.11 or newer. The tests use a temporary directory and the Python standard library.

## Regenerate speech separately

[transcribe.py](transcribe.py) uses [eSpeak NG](https://github.com/espeak-ng/espeak-ng) for the `speech` column, [FFmpeg](https://ffmpeg.org/download.html) for 16 kHz mono signed 16-bit PCM and [whisper.cpp](https://github.com/ggml-org/whisper.cpp) for English captions. The original run used eSpeak NG 1.52.0, FFmpeg 9.0.2 and whisper.cpp 1.9.5 (Homebrew revision 2) on an Apple Silicon CPU. Voice and speed settings were `en-us -s 155` and `en-gb -s 195`. Whisper ran with GPU disabled, four threads, beam size five, temperature zero and fallback disabled.

With all three commands on your path and the [tiny.en checkpoint](https://huggingface.co/ggerganov/whisper.cpp/blob/main/ggml-tiny.en.bin) already on disk, choose a new output directory. The script checks the model SHA-256 before generating any audio.

```bash
python3 benchmark/transcribe.py --model /path/to/ggml-tiny.en.bin --out benchmark/recording
diff -ru benchmark/transcripts benchmark/recording
```

Checkpoint SHA-256 is `921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f`. The model and temporary WAVs are excluded from this repository. Different builds or hardware can change text or timestamps. Keep new transcripts separate and label them before comparing predictions. A fresh recording cannot inherit the original answer key.

See the [read-speech study](librispeech/) for 419 passages from public audiobook recordings and a separate evaluation after parser development.
