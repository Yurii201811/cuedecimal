# CueDecimal

[![Build and test](https://github.com/Yurii201811/cuedecimal/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Yurii201811/cuedecimal/actions/workflows/ci.yml)
[![MIT](https://img.shields.io/badge/license-MIT-14675b)](LICENSE)

**The script says “twenty-five cents.” The caption says “$25.”** CueDecimal flags the hundredfold change and shows the editor where to listen. It accepts `$0.25` and `25¢` as the same price.

Compare an approved English script with SRT or WebVTT captions. The offline browser app and the command-line tool use the same Rust code. No account, upload, model or API key is needed.

[**Try the example**](https://yurii201811.github.io/demos/cuedecimal/) · [Download CueDecimal.html](https://github.com/Yurii201811/cuedecimal/releases/download/v0.1.1/CueDecimal.html) · [CLI and checksums](https://github.com/Yurii201811/cuedecimal/releases/tag/v0.1.1) · [Comparison rules](docs/comparison.md) · [Speech evaluation](benchmark/librispeech/README.md)

**New in v0.1.1** · The checker flags “$15 a month” becoming “$15 a week” and accepts “$15/mo” as the same monthly price. It also distinguishes “two-million-dollar” from “two-billion-dollar”. [Compare both releases](https://yurii201811.github.io/projects/cuedecimal/#compare) or [check which intervals are supported](docs/comparison.md#rates).

[![CueDecimal shows two changes on a 15-second timeline. The selected cue at one second compares twenty-five cents to $25.](docs/review.png)](https://yurii201811.github.io/demos/cuedecimal/)

## Review a track

1. Open the example or download **CueDecimal.html** from the release. The downloaded file works offline in a current browser with JavaScript, WebAssembly and local workers enabled.
2. Choose **Compare files**. Use an English text file and its captions, or paste both. Each side accepts up to 2 MiB of UTF-8 text and 2,000 recognized values.
3. Select a difference. Choose **Open recording** to seek a local audio or video file to the start of the cue. A missing value has no invented timestamp. Check the surrounding words before deciding.
4. Add a note or mark the flag reviewed. **Export report** gives you a CSV edit list or a full JSON comparison. CueDecimal leaves the original captions untouched.
5. To continue later, compare the same inputs, choose **Restore review** and open your saved JSON. Check the preview before adding the notes and marks. A changed input, changed finding or conflicting note stops the import.

If an older review has different findings, keep its JSON and [original app](https://github.com/Yurii201811/cuedecimal/releases/tag/v0.1.0) together. Compare the inputs again before carrying decisions over.

Closing the page clears the session. Exports include excerpts and notes. Keep them with the original files. Restoring needs a browser with Web Crypto. It checks the input pair and cannot identify who made the edits.

## Use the command line

[Download a CLI archive](https://github.com/Yurii201811/cuedecimal/releases/tag/v0.1.1) for Linux or macOS on x64 or ARM64, or Windows on x64. Unpack the whole folder and open a terminal there. On Windows, use `.\cuedecimal.exe` in place of `./cuedecimal`. The builds have no publisher signature or notarization. You can also build from source.

```sh
./cuedecimal examples/launch.txt examples/launch.srt
```

```text
5 cues · 3 matched · 2 to review
00:00:01.000  script line 1  twenty-five cents → $25  The caption value is 100× the script value.
00:00:09.650  script line 4  15 percent → 50%  The value changed from 15 to 50.
```

This example exits **1** so a publishing job can stop for review. Try the corrected track to get **0**.

```sh
./cuedecimal examples/launch.txt examples/corrected.vtt
./cuedecimal --json examples/launch.txt examples/corrected.vtt > review.json
```

| Exit | Meaning |
| ---: | --- |
| 0 | The recognized values and units agree in order. |
| 1 | At least one value changed, changed unit, disappeared or appeared only in the captions. |
| 2 | Usage, input, comparison or output error. Fix the problem and rerun. |

Use `-` for one input from standard input. JSON includes line numbers, exact decimal strings, cue ranges and excerpts. See [report fields and limits](docs/comparison.md#reading-the-report).

## What the check can miss

A number can match in the wrong sentence. The parser can miss an unsupported unit, read a pronoun as a count or confuse a date with a quantity. It assumes English number formatting, USD for bare dollars and cents, and GBP for pounds and pence. It does not transcribe audio, assess translation, check timing or correct a track. Listen to the recording before publishing.

### Results on speech recognition output

In a [32-clip synthetic exercise](benchmark/README.md), Whisper wrote **50 pounds** in one take and **50p** in another. The approved script said **50 pence**. Both contained the same digits. Only the first needed a price correction.

A [separate set of 225 read passages](benchmark/librispeech/README.md) was harder. The frozen parser flagged **19 of 27** labelled discrepancies, missed **8** and produced **24** false alerts. Three labels were uncertain. A coding assistant assigned the labels before seeing the predictions. They have no independent human review. The counts describe these samples only.

**Six of the eight misses involved changed units.** [Run the CPU notebook](benchmark/replay.ipynb) to compare the first and revised parsers, then explore those misses by reason. You can also [inspect the 225 decisions](benchmark/librispeech/test-other.tsv) or [compare another build](benchmark/librispeech/README.md#compare-a-candidate-cli). The application itself uses deterministic rules.

## Related tools

- [DiffALL](https://diff-all.com/compare-subtitles) compares two subtitle files, including word error and timing drift.
- [PixelOkay](https://pixelokay.com/video-tools/video-localization-quality-studio) checks localization across tracks, including changed numerals.
- [AccuSubtitles](https://www.accusubtitles.com/correct-srt) corrects subtitle text with a glossary.

Use CueDecimal when you have a plain-text script, a timed track and an editor who needs to check the meaning of a price, percentage or measurement. The same comparison can run in a build without sending the material away.

## Build and test

Use Rust 1.88 or later. The release workflow uses Rust 1.100.1, Node.js 24 and Python 3.13. From the repository root, build the CLI with Cargo.

```sh
cargo test --locked
cargo build --locked --release
./target/release/cuedecimal examples/launch.txt examples/corrected.vtt
```

For the single HTML file and browser tests, install the WebAssembly target and Chromium.

```sh
rustup target add wasm32-unknown-unknown
npm ci --ignore-scripts
npx playwright install --only-shell chromium
npm run build
npm test
```

Open `dist/CueDecimal.html`. [Contributing](CONTRIBUTING.md) covers the cross-platform checks and how to report a missed number with a made-up example.

## License

CueDecimal is available under the [MIT License](LICENSE). [Rust dependency notices](THIRD_PARTY.txt), [Manrope](web/fonts/manrope-OFL.txt), [IBM Plex Mono](web/fonts/plex-mono-OFL.txt) and [LibriSpeech attribution](benchmark/librispeech/README.md#source-and-attribution) are included.
