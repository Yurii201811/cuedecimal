# Changelog

## Unreleased

- Keep the time period in a price, percentage or measurement. “$15 a month” agrees with “$15/mo” and flags “$15 a week”. The browser and CLI report both units and the full cue range, even if a caption breaks before “per week”.
- Compare a local CLI against the saved audiobook decisions with `--compare`. The report separates fixes, regressions and unscored inputs and rejects inconsistent CLI output.
- Explore all 419 selected passages in the CPU notebook. Compare both development runs and break down the separate evaluation by reason.
- Keep attached scales and units in phrases such as “two-million-dollar”, “five-hundred-meter” and “five-percentage-point”. Earlier builds could clear a change because they only compared the first number.
- Recognize hours written as `3h`, keep a separate negative sign and read both endpoints in `5-to-10`.
- Group long prices in the browser without rounding the underlying decimal text. A saved review with changed findings will need to be checked again.

## [0.1.0] - 2026-12-16

### Added

- Compare numbers in an English script with SRT and WebVTT captions. Review prices, percentages, measurements, missing quantities and extra values.
- Jump to a caption in a local recording, add notes and export a CSV edit list or full JSON report. Restore decisions after checking both inputs.
- Run the same comparison from a native command line or a single offline HTML file.
- Replay a 32-clip speech recognition exercise and inspect results from 419 selected LibriSpeech passages, including false alerts and misses.

[0.1.0]: https://github.com/Yurii201811/cuedecimal/releases/tag/v0.1.0
