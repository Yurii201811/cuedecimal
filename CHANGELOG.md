# Changelog

## [Unreleased]

### Fixed

- Use “1 flag” in the review progress label when only one number needs attention.

## [0.1.1] - 2026-12-16

### Fixed

- Keep the time period with a price, percentage or measurement. “$15 a month” matches “$15/mo” and flags “$15 a week”, even when the period is in the next cue.
- Keep the scale and unit in compounds such as “two-million-dollar”, “five-hundred-meter” and “five-percentage-point”.
- Recognize hours in `3h`, preserve separate negative signs and read both endpoints in `5-to-10`.
- Display long prices without rounding the underlying decimal digits. Restore only reviews whose inputs and findings still agree.

### Added

- Use `--compare` in the speech evaluation script to check another CLI against the saved audiobook decisions. It reports fixes, regressions and unscored inputs separately.
- Explore all 419 selected passages in the CPU notebook and see which discrepancies the checker missed.

## [0.1.0] - 2026-12-16

### Added

- Compare numbers in an English script with SRT and WebVTT captions. Review prices, percentages, measurements, missing quantities and extra values.
- Jump to a caption in a local recording, add notes and export a CSV edit list or full JSON report. Restore decisions after checking both inputs.
- Run the same comparison from a native command line or a single offline HTML file.
- Replay a 32-clip speech recognition exercise and inspect results from 419 selected LibriSpeech passages, including false alerts and misses.

[Unreleased]: https://github.com/Yurii201811/cuedecimal/compare/v0.1.1...main
[0.1.1]: https://github.com/Yurii201811/cuedecimal/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/Yurii201811/cuedecimal/releases/tag/v0.1.0
