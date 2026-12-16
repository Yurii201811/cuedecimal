# Numbers in read speech

The [synthetic price test](../README.md) covers a short list of expected expressions. What happens when an English speech recognizer transcribes a book instead?

I used two separate selections from [LibriSpeech](https://www.openslr.org/12). I selected the passages from the reference text before transcription. The first selection exposed problems with dates and hyphenated units, so I used it for development. I froze the [revised parser](https://github.com/Yurii201811/cuedecimal/commit/73f8eeaf347b09f322fe49ec7d9bad3198a1917e) before scoring the second selection.

## Results

Each row counts whole passages. One or more flagged values sends a passage to review. A passage can receive the correct decision for the wrong reason.

| Selection | Readers | Passages | Caught | False alerts | Missed | Correctly clear | Unscored | Uncertain label |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| test-clean · [first parser](https://github.com/Yurii201811/cuedecimal/commit/549e27e85d863a8164541c4e147280985dfb81aa) | 38 | 194 | 8 | 17 | 1 | 163 | 2 | 3 |
| test-clean · revised | 38 | 194 | 8 | 2 | 1 | 178 | 2 | 3 |
| test-other · separate evaluation | 33 | 225 | 19 | 24 | 8 | 171 | 0 | 3 |

**The separate evaluation found 19 of 27 labelled discrepancies.** Of the 43 alerts with a clear label, 19 warranted review. The other 24 would cost an editor time. Three further passages have ambiguous labels. For those three the parser returned one match and declined two inputs.

- **What improved.** In the first set the recognizer often writes a four-digit year where the reference spells it out. Date context and hyphenated measurements reduced false alerts on those same passages. This is a development result.
- **What escaped.** Six of the eight misses in the second set were labelled `changed_unit`. Some historical monetary units and unfamiliar units of measure were replaced with similar-sounding words. Matching the number alone missed them. Expressions such as a fortnight or an hour may also carry an implicit quantity.
- **What over-triggered.** Roman numerals, ordinals, times and some pronouns were represented differently. A review flag means an editor should listen. It does not mean that the transcript is wrong.
- **Unscored** counts clear labels for which there was no supported reference number. Two first-set references had vague hundreds. **Uncertain** takes precedence when the reference judgement itself is ambiguous.

These numbers describe a small, deliberately selected sample of read English. Vocabulary, genre and the prevalence of discrepancies will differ for a product video, lecture or interview. The labels were assigned by a coding assistant inspecting each reference and generated transcript before seeing the parser predictions. They have no independent human adjudication. No reader was identified or evaluated.

## Recount the published decisions

Use Python 3.11 or newer from the repository root. No network, model or audio is needed for this step.

```bash
python3 benchmark/librispeech/score.py
python3 benchmark/librispeech/score.py --split test-clean --initial
```

The [test-clean](test-clean.tsv) and [test-other](test-other.tsv) tables contain the original clip IDs, a reference label, a short reason code, a file-level prediction and a SHA-256 digest. The development table also records the first prediction. The scorer checks the original label digests and reader counts. A separate digest pins the recorded predictions and input hashes to their clip IDs. An unscorable input is recorded as `invalid` and never counted as a correct match.

## Reproduce with the original inputs

1. Get the [test-clean and test-other archives](https://www.openslr.org/12) and check the [publisher's checksums](https://openslr.trmal.net/resources/12/md5sum.txt). Together the archives are about 645 MiB. Leave them compressed.
2. Follow the [speech tool setup](../README.md#regenerate-speech-separately) for FFmpeg, whisper.cpp and the tiny.en model. No speech synthesizer is needed here. Use a local scratch directory for generated files.
3. From the repository root, build the CLI and run the commands below. Set `DATA` to the directory containing the two archives and `ggml-tiny.en.bin`. Each output directory must be new.

```bash
cargo build --locked
for split in test-clean test-other; do
  python3 benchmark/librispeech/prepare.py "$DATA/$split.tar.gz" \
    --model "$DATA/ggml-tiny.en.bin" --out "$DATA/recordings/$split"
  python3 benchmark/librispeech/score.py --split "$split" \
    --recording "$DATA/recordings/$split"
done
```

Omit `--model` to extract just the selected reference lines. To replay the first parser, build [549e27e](https://github.com/Yurii201811/cuedecimal/tree/549e27e85d863a8164541c4e147280985dfb81aa) separately and pass `--initial --split test-clean --binary /path/to/first/cuedecimal` with the same `--recording` directory to the current scoring script.

### Compare a candidate CLI

Use the same local TXT and SRT files to check a parser change. This step runs only the native CLI. It does not repeat transcription.

```bash
python3 benchmark/librispeech/score.py --split test-other \
  --recording "$DATA/recordings/test-other" --compare --binary /path/to/cuedecimal
```

Omit `--binary` to use the local debug build (`cuedecimal.exe` on Windows). Add `--initial` on `test-clean` to compare with the first parser. Without `--compare`, verification stops at the first changed decision.

The JSON report includes both scorecards and a breakdown of labelled discrepancies by reason. Each changed clip appears once under `changes`, with its ID, label, reason and both decisions. It contains no transcript text. A fix corrects a wrong decision. A recovered clip is now correct after an earlier abstention. A new wrong decision counts as a regression even if other fixes offset it. Uncertain labels always stay separate.

- Exit 0 means no new wrong decisions or abstentions on clear labels. Existing misses may remain.
- Exit 1 means at least one regression or newly invalid reference. The full JSON report is still available.
- Exit 2 means the comparison could not be scored. Check the input hashes and CLI diagnostics. Only the specific unsupported-number error qualifies as an abstention.

### Selection and scoring

[prepare.py](prepare.py) checks the SHA-256 of each archive. It takes every reference containing an exact whitespace-delimited token in `MARKERS`. The list includes zero, two through nineteen, the tens, hundred, thousand, million and billion. The word “one” alone does not trigger selection because it is often a pronoun. The selection omits many phrases, including some ordinals. No recognizer output enters the selection.

I decoded the selected clips on an Apple Silicon CPU with the same [tiny.en settings as the synthetic test](../README.md). Input audio is converted to 16 kHz mono PCM. The short clips have independent clocks. The reference label covers changes to explicit quantities and their units, including numeric omissions or insertions. Equivalent spellings and digits count as matches. Ordinary changes to count nouns or other prose do not count. A pronoun with no numeric meaning does not count.

The digest covers the uppercase reference line with a terminal LF, a zero byte and the exact generated SRT bytes. The local verifier stops on a changed clip or ID set. Different hardware or versions can change the transcription or timestamps. For different inputs, prepare new labels before running comparisons. Never reuse an answer key from different audio or captions.

### Source and attribution

[LibriSpeech ASR corpus](https://doi.org/10.1109/ICASSP.2015.7178964) by Vassil Panayotov, Guoguo Chen, Daniel Povey and Sanjeev Khudanpur, [OpenSLR 12](https://www.openslr.org/12), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The original data were filtered by reference vocabulary, converted to PCM and transcribed locally. The tables here are derived evaluation metadata. This repository does not distribute the audiobook audio, original transcripts or model weights.
