# From script to cue

CueDecimal compares numeric expressions in order. It makes the same decision in the [command line](../src/main.rs) and the [browser](../web/worker.js) because both call the Rust [compare function](../src/lib.rs).

## 1. Separate timing from spoken text

The [caption reader](../src/captions.rs) reads SRT with comma milliseconds and WebVTT with a `WEBVTT` header, a blank line and period milliseconds. It keeps the original line number and the start and end of each displayed cue. Cue identifiers, timing settings, WebVTT notes, regions and style blocks do not enter the number sequence. Display markup is removed before decoding character references once.

A sentence may run across a line break. The reader also joins adjacent, non-overlapping cues separated by at most 750 ms. If one ends in “twenty” and the next begins with “five cents”, the phrase can cover both cues. Overlaps, longer gaps and blank paragraphs in the script stop a phrase. This timing heuristic cannot distinguish speakers.

## 2. Read a quantity

The [number grammar](../src/number.rs) keeps a signed integer count of millionths. It uses no floating-point tolerance. The unit remains part of the comparison.

| Script | Caption | Result |
| --- | --- | --- |
| twenty-five cents | $0.25 | Both are USD 0.25. |
| 50 pence | 50 pounds | GBP 0.50 became GBP 50. |
| a two-million-dollar project | a two-billion-dollar project | USD 2,000,000 became USD 2,000,000,000. |
| a five-hundred-meter run | a five-hundred-kilometer run | 500 m became 500 km. |
| a five-percentage-point rise | a five percent rise | The units differ. |
| $15 per month | $15/mo | Both mean USD 15 per month. |
| $15 a month | $15 a week | Same amount, different billing interval. |
| 40 km/h | 40 km/s | The time unit changed. |
| 3h | three hours | Both mean 3 h. |
| $5K | $5 | USD 5,000 became USD 5. |
| 5m | five meters | Both are 5 m. A monetary scale needs a currency. |
| minus 10 percent | 10% | The sign changed. |
| 3 percentage points | 3% | A share and a change in points have different units. |
| 1 kg | 1,000 g | Review the unit. Physical conversions are left to the editor. |
| May twenty-second | May 22 | A day next to a named month can use an ordinal. |

The grammar handles English cardinal words, decimal digits, common scales, money and a limited set of time, length, mass, volume and temperature units. Dollar signs and bare cents refer to USD. Pounds and pence refer to GBP. Euros can include a trailing cents amount. A bare “pound” can also mean weight, so use explicit labels. Currency-qualified K, M or MN, and B or BN are interpreted as thousand, million and billion.

A hyphen attached to the end of a value can separate a range, as in `1-3`. A separated minus can be a sign, as in `5% -10%`. Use “to” for ranges and spell out “minus” if ambiguous. Some [month names and spoken years](../src/number/calendar.rs) are recognized in context. A following explicit unit takes priority in a phrase such as “in May 25 cents”.

The grammar cannot establish the meaning of fractions, ratios, scientific notation, product identifiers, phone numbers, Roman numerals, non-English formats or all dates. It does not infer a shared unit for both ends of a range. In “5-to-10-minute” the first value has no explicit unit. Repeat units on both ends when they matter. Unsupported expressions can be split or skipped. Always check these separately.

### Rates

The [development parser](../src/number/rate.rs) includes the time period in the normalized unit. It accepts a supported currency, percentage or measurement followed by `per`, `/`, `a` or `an` and a time unit from seconds to years. For example, “30 miles an hour” and “30 mph” both yield `mi/h`. “£9 an hour before tax” keeps the hourly rate. “It cost £9 an hour ago” describes a past price.

It also recognizes `hourly`, `daily`, `weekly`, `monthly`, `quarterly`, `annual`, `annually` and `yearly` after a labelled amount. A change from `USD/month` to `USD/week` is a `unit_changed` finding when the numeric value stays the same. If an earlier comparison dropped that interval, recheck the affected cue before restoring any decisions.

Repeat the amount, unit and period together. Review ambiguous dates, bare counts (“three a day”), multi-part prices (“per seat per month”), non-time divisors and phrases like “every two weeks” manually. Rates are compared as written. The checker does not convert “60 km/h” to “1 km/min”.

## 3. Align the two sequences

The [aligner](../src/align.rs) minimizes edit cost while preserving order. Exact value and unit pairs cost zero. Inserting a number, removing one, or changing just its unit or value costs three. Changing both costs four. Ties favor the earliest available pair. The costs choose a correspondence. They do not measure the seriousness of a mistake.

For script values `12, 35, 15%` and captions `12, 15%`, the missing 35 gets its own finding. The 15% still matches. Repeated amounts can pair with the wrong sentence because the surrounding words are evidence for a person and are not part of the distance calculation.

For `n` and `m` expressions the algorithm uses `O(n × m)` time and space. At the limit, the table has 2,001 × 2,001 entries of two bytes each, about 7.64 MiB. That excludes inputs, token storage, output and the browser interface.

## Reading the report

`cuedecimal --json SCRIPT.txt CAPTIONS.srt` writes one JSON object to standard output for a completed comparison. For example, this shell snippet distinguishes flags from an unusable input.

```sh
status=0
./cuedecimal --json examples/launch.txt examples/launch.srt > review.json || status=$?
case "$status" in
  0) echo "Recognized values agree" ;;
  1) echo "Inspect review.json before publishing" ;;
  *) echo "Comparison failed" >&2; exit "$status" ;;
esac
```

The CLI writes diagnostics to standard error. In JSON mode an input error has an `error` string. A write failure also exits 2. Read the exit code before consuming the file.

| Field | Interpretation |
| --- | --- |
| `schema_version` | 1 for this format |
| `cues`, `end_ms` | Displayed cue count and largest end time, in milliseconds |
| `script_values`, `caption_values` | Recognized expressions on each side |
| `matched`, `flagged` | Counts of matching and differing rows after alignment |
| `items[].status` | `match`, `changed`, `unit_changed`, `missing` or `extra` |
| `items[].detail` | Short explanation for a person |
| `items[].script`, `items[].caption` | Source evidence, or `null` on the absent side |
| `text`, `value`, `unit` | Displayed phrase, exact signed decimal string and normalized label. An empty unit means none was recognized. |
| `line`, `context`, `context_offset` | One-based line number, nearby text and zero-based UTF-16 offset of the phrase in that text |
| `cue.first`, `cue.last` | One-based positions of the first and last contributing caption blocks, independent of file IDs |
| `cue.start_ms`, `cue.end_ms` | Start of the first contributing cue and end of the last. Absent on the script side. |

### Taking a break or handing work to another editor

In the browser, the CSV lists flags and any matched rows that have notes. Cells with formula-like prefixes are prefixed with an apostrophe. Use JSON if exact text is important.

The browser adds `reviewed` and `note` to each JSON row. With Web Crypto it also records `input_sha256.script` and `input_sha256.captions` over the UTF-8 texts submitted to the worker, after browser text-area line-ending normalization. A byte-order mark can also be removed during text file decoding. File names and media are not part of the comparison.

Restore by comparing the original pair in the app and choosing **Restore review**. The app checks the digests and every finding, then offers to add marks and missing notes. An incompatible row or conflicting note stops the entire import. You can cancel before applying. Restoring the same review again adds nothing. Reports from the command line have no browser decisions and cannot be imported. The digests identify the input pair. They cannot authenticate another editor.

If a parser update changes the findings, keep the original JSON and open your previous HTML version alongside the new comparison. Check the affected cues again before copying notes. This prevents an old approval from silently clearing a new price or unit change.

### Boundaries

- Each input is limited to 2 MiB of UTF-8 text, 100,000 lines, 180,000 tokens and 2,000 recognized values. Split longer material at a sentence boundary.
- Numbers accept up to 15 whole digits and six decimal places. A minor unit must remain representable in millionths of the major unit.
- An empty script, a script with no supported number, a malformed timing block or an invalid numeric separator can stop the comparison. A valid track containing only words can still produce a missing finding for every script value.
- An editor note can contain up to 2,000 UTF-16 code units. A saved browser report must fit within 96 MiB. No recording is included in a report.
- Inputs and reports can contain unpublished material. The HTML includes all code and fonts. Its comparison worker has no network dependency. A downloaded report stays wherever you save it.
