# Contributing to CueDecimal

A short example that a second person can reproduce is the most useful starting point.

## Report a comparison problem

[Open an issue](https://github.com/Yurii201811/cuedecimal/issues/new) with the app version, browser or operating system, the expected outcome and what appeared. Replace the original material with an invented sentence and one or two timed cues. Here is a complete example.

```text
The badge costs twenty-five cents.
```

```srt
1
00:00:01,000 --> 00:00:03,000
The badge costs $25.
```

The expected result is one price difference at 00:00:01.000. Include how you obtained the actual result. Keep real scripts, exported reports, unpublished video and personal details out of public issues.

## Change the parser

Add a failing case to [tests/comparison.rs](tests/comparison.rs) before changing the grammar. Include a nearby phrase that should keep its existing meaning. For example, a monetary scale change should leave `5m` as a length when a currency is absent.

```sh
cargo fmt --check
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo build --locked
python3 -m unittest discover -s benchmark
python3 benchmark/evaluate.py --check
python3 benchmark/librispeech/score.py
```

The final command recounts the published read-speech decisions. [Reproducing the transcriptions](benchmark/librispeech/README.md#reproduce-with-the-original-inputs) is a separate, optional test. If you already have the frozen inputs, [compare your CLI](benchmark/librispeech/README.md#compare-a-candidate-cli) and explain the changed clip IDs. Do not relabel recordings to make a check pass.

## Change the browser app

Follow the [build instructions](README.md#build-and-test). Edit `web/` and `tools/build.mjs`, then rebuild the single file. Tests open that file with networking disabled, compare results against the native CLI and exercise media seeking, note export and restore, resizing and automated accessibility checks. Also check the feature by keyboard at a narrow width. Use invented input and a local recording you have permission to use.

```sh
cargo clippy --lib --target wasm32-unknown-unknown --locked -- -D warnings
npm run build
npm test
```

The web build maps Rust source directories to stable names before compiling. It checks the module for remaining package paths. CI builds twice with separate target directories and compares the HTML digests. To verify your download, compare its SHA-256 with the entry for `CueDecimal.html` in `SHA256SUMS.txt` on the release page.

## Prepare a change

Describe the reader-visible behavior, the example that exercises it, the checks you ran and anything they leave unresolved. Keep the Rust lockfile and third-party notices aligned with dependency changes. The [verification workflow](.github/workflows/ci.yml) builds a CLI ZIP for each supported platform, unpacks the executable and runs the included cases. To repeat the packaging check locally, use Python 3.11 or newer.

```sh
cargo build --locked --release
python3 tools/package.py
```

Keep `target/`, `dist/`, local media and model weights out of commits.
