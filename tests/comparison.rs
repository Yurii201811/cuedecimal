use cuedecimal::{CueRange, Finding, MAX_BYTES, Report, compare, timecode};

fn caption(text: &str) -> String {
    format!("7\n00:00:01,005 --> 00:00:04,120\n{text}\n")
}
fn run(a: &str, b: &str) -> Report {
    compare(a, &caption(b)).unwrap()
}
fn equivalent(a: &str, b: &str, number: &str, unit: &str) {
    for (a, b) in [(a, b), (b, a)] {
        let result = run(a, b);
        assert_eq!(result.matched, 1, "{a} vs {b}: {result:?}");
        assert_eq!(result.flagged, 0);
        let got = result.items[0].caption.as_ref().unwrap();
        assert_eq!(got.value, number);
        assert_eq!(got.unit, unit);
    }
}

#[test]
fn spoken_minor_units_and_money() {
    for a in [
        "25 cents",
        "twenty-five cents",
        "TWENTY FIVE CENTS",
        "25¢",
        "$0.2500",
        "USD .25",
        "twenty‑five cents",
    ] {
        equivalent(a, "$0.25", "0.25", "USD");
    }
    equivalent("a dollar and nine cents", "$1.09", "1.09", "USD");
    equivalent("two dollars five cents", "2.05 USD", "2.05", "USD");
    equivalent("£0.05", "five pence", "0.05", "GBP");
    equivalent("50p", "fifty pence", "0.5", "GBP");
    equivalent("5 pounds and 10 pence", "£5.10", "5.1", "GBP");
    equivalent("€4.75", "four euros and seventy five cents", "4.75", "EUR");
    equivalent(
        "−$1,050.00",
        "minus one thousand and fifty dollars",
        "-1050",
        "USD",
    );
    equivalent("USD -25", "negative twenty-five dollars", "-25", "USD");
}

#[test]
fn dangerous_100_fold_error_is_not_a_match() {
    let result = run("It costs twenty five cents.", "It costs $25.");
    let item = &result.items[0];
    assert_eq!(item.status, Finding::Changed);
    assert_eq!(item.script.as_ref().unwrap().text, "twenty five cents");
    assert_eq!(item.caption.as_ref().unwrap().text, "$25");
    assert!(item.detail.contains("100×"));
    assert_eq!(
        item.caption.as_ref().unwrap().cue.unwrap(),
        CueRange {
            first: 1,
            last: 1,
            start_ms: 1005,
            end_ms: 4120
        }
    );
    assert!(run("$25", "25¢").items[0].detail.contains("1/100"));
    assert_eq!(run("$0", "$0.01").flagged, 1);
    assert!(run("five", "minus five").items[0].detail.contains("sign"));
}

#[test]
fn percentages_and_units_are_meaningful() {
    equivalent("twenty percent", "20%", "20", "%");
    equivalent("two point zero five per cent", "2.05%", "2.05", "%");
    equivalent("point nine percent", ".9%", "0.9", "%");
    equivalent(
        "1 percentage point",
        "one percentage point",
        "1",
        "percentage points",
    );
    equivalent("minus 3 degrees Celsius", "-3°C", "-3", "°C");
    equivalent("four minutes", "4 min", "4", "min");
    equivalent("one point five kilograms", "1.5 kg", "1.5", "kg");
    equivalent("twenty liters", "20L", "20", "L");
    for (a, b) in [
        ("20%", "20"),
        ("3 percentage points", "3%"),
        ("€25", "25 dollars"),
        ("25", "$25"),
        ("2g", "2kg"),
        ("5°C", "5°F"),
        ("5 days", "5 hours"),
        ("3 miles", "3 km"),
    ] {
        assert_eq!(run(a, b).items[0].status, Finding::UnitChanged, "{a}/{b}");
    }
}

#[test]
fn scaled_integers_and_spoken_fraction() {
    for (a, b) in [
        ("two thousand twenty seven", "2027"),
        ("one hundred and fifty seven", "157"),
        (
            "one billion two hundred thirty-four million five hundred and sixty seven thousand eight hundred and ninety",
            "1234567890",
        ),
        ("one point two million", "1200000"),
        ("3.125 billion", "3125000000"),
        ("point zero zero zero zero zero one", "0.000001"),
        ("a hundred", "100"),
    ] {
        equivalent(a, b, b, "");
    }
    equivalent("one million dollars", "$1,000,000.00", "1000000", "USD");
    assert_eq!(run("one and two", "1, then 2").matched, 2);
    assert_eq!(run("First 12. Then 24.", "twelve, twenty-four").matched, 2);
}

#[test]
fn sequence_alignment_retains_matches_on_both_sides_of_an_omission() {
    let r = run("1, 2, 3, 4, 5", "1, 3, 4, 6, 5");
    assert_eq!(r.matched, 4);
    assert_eq!(r.flagged, 2);
    assert_eq!(r.items[1].status, Finding::Missing);
    assert!(r.items[1].caption.is_none());
    assert_eq!(r.items[4].status, Finding::Extra);
    assert!(r.items[4].script.is_none());
    assert_eq!(run("10, 20", "20, 10").flagged, 2);
    assert_eq!(run("5, 5, 6", "5, 6").items[1].status, Finding::Missing);
    assert_eq!(
        run("zero", "costs nothing").items[0].status,
        Finding::Missing
    );
}

#[test]
fn adjacent_cues_and_formatted_text_preserve_locations() {
    let text = "\u{feff}WEBVTT - Review 2026\r\nLanguage: en\r\n\r\nNOTE version 84\r\n23 numbers\r\n\r\nSTYLE\r\n::cue {font-size:20px}\r\n\r\nREGION\r\nwidth:80%\r\n\r\nref-8\r\n00:04.015 --> 00:05.500 align:start position:50%\r\n<v Agent 05><i>twenty</i>\r\n\r\nref-9\r\n00:05.650 --> 00:08.200\r\n<c.note>five&nbsp;cents</c>\r\n";
    let r = compare("\u{feff}Price\r\n$0.25", text).unwrap();
    assert_eq!((r.matched, r.flagged, r.cues), (1, 0, 2));
    let c = r.items[0].caption.as_ref().unwrap();
    assert_eq!(c.text, "twenty five cents");
    assert_eq!(
        c.cue,
        Some(CueRange {
            first: 1,
            last: 2,
            start_ms: 4015,
            end_ms: 8200
        })
    );
    assert_eq!(r.items[0].script.as_ref().unwrap().line, 2);
    assert_eq!(c.line, 15);
}

#[test]
fn do_not_join_through_pause_overlap_or_sentence_boundary() {
    for next in ["00:09.000", "00:03.990"] {
        let captions = format!(
            "WEBVTT\n\n00:01.000 --> 00:04.000\ntwenty\n\n{next} --> 00:10.000\nfive cents"
        );
        let r = compare("$0.25", &captions).unwrap();
        assert_eq!(r.caption_values, 2);
        assert!(r.flagged > 0);
    }
    let r = run("twenty. five cents", "20. 5¢");
    assert_eq!(r.matched, 2);
}

#[test]
fn numbers_in_timing_ids_and_markup_are_not_compared() {
    let r = compare(
        "The 82 items.",
        "551\n00:03:10,700 --> 00:03:12,810\n<font color=\"#550082\">The 82 items.</font>",
    )
    .unwrap();
    assert_eq!((r.caption_values, r.matched), (1, 1));
    let r = compare(
        "The 82 items.",
        "WEBVTT\n\n82\n00:03:10.700 --> 00:03:12.810\n<00:03:10.900>The items.",
    )
    .unwrap();
    assert_eq!((r.caption_values, r.flagged), (0, 1));
}

#[test]
fn invalid_captions_fail_with_actionable_message() {
    let invalid = [
        "",
        "10, test",
        "WEBVTT\n\nNOTE only 2 examples",
        "WEBVTT\n00:01.000 --> 00:02.000\n7",
        "12\nbad --> end\n7",
        "01:01:01,001 --> 01:01:01,001\n7",
        "00:61:02,001 --> 01:03:22,005\n7",
        "00:00:06,001 --> 00:00:05,999\n7",
        "00:00:01,000 --> 00:00:02,000\n<i></i>",
        "WEBVTT\n\n00:07.000 --> 00:08.500\n7\n\n00:03.050 --> 00:04.800\n5",
        "WEBVTT\n\n00:00.000 --> 00:01.000\n7\n00:02.000 --> 00:03.000\n5",
        "000:00:02,000 --> 000:00:03,000 invalid\n7",
        "00:00:02,000 --> 00:00:03,000\n7\0",
    ];
    for text in invalid {
        assert!(compare("7", text).is_err(), "accepted {text:?}");
    }
    assert!(
        compare("7", "1\n00:60:00,000 --> 00:61:00,000\n7")
            .unwrap_err()
            .to_string()
            .contains("line 2")
    );
}

#[test]
fn unsupported_or_ambiguous_numbers_do_not_turn_green() {
    for text in [
        "No numbers in this script.",
        "",
        "$0,25",
        "2.4.7",
        "€5 USD",
        "$25 cents",
        "0.000001 cents",
        "12,34,567",
        "1234567890123456",
        "0.0000001",
        "one point one two three four five six seven",
    ] {
        assert!(compare(text, &caption("7")).is_err(), "accepted {text}");
    }
    assert!(compare("7", &caption("$1,23")).is_err());
}

#[test]
fn input_and_alignment_limits_are_enforced() {
    assert!(compare(&"a".repeat(MAX_BYTES + 1), &caption("7")).is_err());
    assert!(compare("7", &"a".repeat(MAX_BYTES + 1)).is_err());
    assert!(compare(&"7 ".repeat(2001), &caption("7")).is_err());
    assert!(compare("7", &caption(&"7 ".repeat(2001))).is_err());
    assert!(compare("7", &caption(&"x ".repeat(180_002))).is_err());
    let r = run(&"7 ".repeat(2000), &"7 ".repeat(2000));
    assert_eq!((r.matched, r.flagged), (2000, 0));
}

#[test]
fn mixed_unicode_and_timecodes() {
    let r = run("💡 Åsa → $0.25", "🎙️ Åsa <b>25</b>¢ — café");
    assert_eq!(r.matched, 1);
    assert!(
        r.items[0]
            .caption
            .as_ref()
            .unwrap()
            .context
            .contains("café")
    );
    assert_eq!(timecode(360_002_350), "100:00:02.350");
}

#[test]
fn adjacent_amounts_have_their_own_currency() {
    assert_eq!(run("one dollar and five euros", "$1 €5").matched, 2);
    assert_eq!(run("5 items, six dollars", "5 $6").matched, 2);
    assert_eq!(run("one dollar, two dollars", "$1 $2").matched, 2);
}

#[test]
fn dates_require_calendar_context() {
    equivalent("in nineteen ninety-nine", "in 1999", "1999", "");
    equivalent("during eighteen oh five", "during 1805", "1805", "");
    equivalent("by twenty twenty-seven", "by 2027", "2027", "");
    equivalent(
        "the year nineteen hundred and ten",
        "the year 1910",
        "1910",
        "",
    );
    equivalent("July the third", "3rd of July", "3", "July");
    equivalent("March twenty-second", "March 22nd", "22", "March");
    equivalent("the thirty-first of January", "31 January", "31", "January");
    equivalent("on the sixth of April", "April 6", "6", "April");
    let r = run(
        "on August twenty seventh eighteen thirty seven",
        "on August 27, 1837",
    );
    assert_eq!((r.matched, r.flagged), (2, 0));
    let r = run("The twelfth of May eighteen fifty six", "May 12, 1857");
    assert_eq!((r.matched, r.flagged), (1, 1));
    assert_eq!(
        run("July 12", "August 12").items[0].status,
        Finding::UnitChanged
    );
    assert_eq!(run("In twenty seven years", "in 27 years").matched, 1);
    assert_eq!(run("nineteen twenty", "19, then 20").matched, 2);
    assert_eq!(run("after nineteen twenty dollars", "19 or $20").matched, 2);
    assert_eq!(run("during nineteen, thirty", "19 and 30").matched, 2);
}

#[test]
fn attributive_units_keep_the_dimension() {
    equivalent("seven-year lease", "lease for 7 years", "7", "years");
    equivalent("a ten-inch tablet", "10 inches", "10", "in");
    equivalent("a one-hour wait", "1 hr", "1", "h");
    assert_eq!(run("60-minute meeting", "60-second meeting").flagged, 1);
}

#[test]
fn money_compounds_and_ambiguous_date_context() {
    equivalent("a twenty-five-cent refill", "a $0.25 refill", "0.25", "USD");
    equivalent("a two-dollar fee", "a fee of two dollars", "2", "USD");
    equivalent("twelve hundred people", "1,200 people", "1200", "");
    equivalent(
        "In May ten thousand orders",
        "In May 10,000 orders",
        "10000",
        "",
    );
    let r = run("May sixteen nineteen ninety", "May 16, 1990");
    assert_eq!((r.matched, r.flagged), (2, 0));
}

#[test]
fn context_stays_on_its_source_lines() {
    let r=compare("Pay $4 today.\nPay $4 tomorrow.","1\n00:00:00,000 --> 00:00:03,000\nPay $4 today.\n\n2\n00:00:03,100 --> 00:00:06,000\nPay $4 tomorrow.").unwrap();
    assert_eq!(r.items[0].script.as_ref().unwrap().context, "Pay $4 today.");
    assert_eq!(
        r.items[1].caption.as_ref().unwrap().context,
        "Pay $4 tomorrow."
    );
    assert_eq!(r.items[1].caption.as_ref().unwrap().context_offset, 4);
}

#[test]
fn consecutive_values_preserve_a_separate_negative_sign() {
    let s = "1\n00:00:00,000 --> 00:00:01,500\n5%\n\n2\n00:00:01,500 --> 00:00:04,200\n10%";
    let r = compare("5%\n-10%", s).unwrap();
    assert_eq!(r.flagged, 1);
    assert!(r.items[1].detail.contains("sign"));
    assert_eq!(run("5% -10%", "5%, then minus 10%").matched, 2);
    assert_eq!(run("1-3", "1 to 3").matched, 2);
    assert_eq!(run("5%, -10%", "5% -10%").matched, 2);
}

#[test]
fn named_months_do_not_hide_quantity_or_price_changes() {
    for (script, caps) in [
        ("In May 25 cents per unit", "In May 25 dollars per unit"),
        ("In March 5 percent off", "In March 5 dollars off"),
        ("In July five kilograms", "In July five grams"),
        ("In June 5-year bonds", "In June 5-day bonds"),
    ] {
        assert!(run(script, caps).flagged > 0, "{script} / {caps}");
    }
}

#[test]
fn iso_currency_code_keeps_its_amount_before_conjunctions() {
    let r = run("Pay 10 USD plus 5% tax", "Pay 10 USD plus 5 dollars tax");
    assert_eq!(r.flagged, 1);
    assert_eq!(r.items[0].script.as_ref().unwrap().unit, "USD");
    assert_eq!(r.items[1].script.as_ref().unwrap().unit, "%");
    let r = run("5 EUR minus 2 GBP", "€5 minus £2");
    assert_eq!((r.matched, r.flagged), (2, 0));
}

#[test]
fn abbreviated_cash_scales_are_significant() {
    for (price, full) in [
        ("$5K", "$5000"),
        ("$5M", "$5000000"),
        ("€1.2m", "1200000 euros"),
        ("£3bn", "3 billion pounds"),
        ("5k USD", "5000 dollars"),
    ] {
        let r = run(price, full);
        assert_eq!((r.matched, r.flagged), (1, 0), "{price}/{full}");
    }
    assert_eq!(run("$5M", "$5").flagged, 1);
    assert_eq!(run("$5K", "$5").flagged, 1);
    equivalent("5m", "five meters", "5", "m");
}

#[test]
fn subtitle_character_references_are_decoded_exactly_once() {
    let vtt = |s: &str| format!("WEBVTT\n\n00:01.000 --> 00:04.000\n{s}");
    for (a, b) in [
        ("25 cents", "25&cent;"),
        ("$3", "&dollar;&#51;"),
        ("50%", "50&#37;"),
        ("-5", "&minus;5"),
        ("€12", "&euro;&#x31;2"),
        ("£8", "&pound;8"),
    ] {
        let r = compare(a, &vtt(b)).unwrap();
        assert_eq!((r.matched, r.flagged), (1, 0), "{a}/{b}");
    }
    assert_eq!(compare("25", &vtt("25&cent;")).unwrap().flagged, 1);
    assert_eq!(
        compare("25 cents", &vtt("25&amp;cent;")).unwrap().flagged,
        1
    );
}

#[test]
fn scaled_compounds_keep_the_amount_and_dimension() {
    for (phrase, expanded, value, unit) in [
        ("a two-million-dollar project", "$2M", "2000000", "USD"),
        ("a 3.5-million-euro grant", "€3,500,000", "3500000", "EUR"),
        ("a 10-BILLION-POUND bid", "£10B", "10000000000", "GBP"),
        ("a five‑hundred‑meter run", "500 m", "500", "m"),
        ("a 5-hundred-dollar fine", "$500", "500", "USD"),
        (
            "a 5-hundred-million-dollar fund",
            "$500M",
            "500000000",
            "USD",
        ),
        ("a three-hundred-fifty-mile route", "350 miles", "350", "mi"),
        (
            "a one-hundred-and-twenty-five-cent fee",
            "$1.25",
            "1.25",
            "USD",
        ),
        (
            "a two-hundred-and-five-thousand-dollar loan",
            "$205,000",
            "205000",
            "USD",
        ),
    ] {
        equivalent(phrase, expanded, value, unit);
    }
    for (script, caption, status) in [
        (
            "a two-million-dollar project",
            "a two-billion-dollar project",
            Finding::Changed,
        ),
        (
            "a 5-million-dollar project",
            "a 5-million-euro project",
            Finding::UnitChanged,
        ),
        (
            "a five-hundred-meter run",
            "a five-hundred-kilometer run",
            Finding::UnitChanged,
        ),
    ] {
        let r = run(script, caption);
        assert_eq!(
            (r.flagged, r.items[0].status),
            (1, status),
            "{script}/{caption}"
        );
    }
}

#[test]
fn hyphenated_percentage_points_are_distinct_from_rates() {
    for phrase in [
        "a five-percentage-point rise",
        "a 5 percentage-point rise",
        "5-PERCENTAGE-POINTS",
    ] {
        equivalent(phrase, "five percentage points", "5", "percentage points");
        assert_eq!(
            run(phrase, "a five percent rise").items[0].status,
            Finding::UnitChanged
        );
    }
    equivalent("a five-per-cent increase", "a 5% increase", "5", "%");
    equivalent("a 5-percent increase", "a 5% increase", "5", "%");
}

#[test]
fn compound_hyphens_preserve_ranges_and_signs() {
    for (script, caption) in [
        ("The 2019-2020 report", "The 2019 to 2020 report"),
        ("The 5-10 minute interval", "The 5 to 10 minute interval"),
        ("A 5-to-10-minute wait", "A 5 to 10 minute wait"),
        ("A FIVE‑TO‑TEN‑MINUTE wait", "A 5 to 10 minute wait"),
        ("one hundred-two hundred dollars", "100 to 200 dollars"),
        ("five hundred-one thousand dollars", "500 to 1000 dollars"),
        ("twenty -five", "20, minus 5"),
        ("3 to -5°C", "three to minus five degrees Celsius"),
        ("500, minus 10%", "five hundred -ten percent"),
        ("5 million, minus $1", "five million -one dollar"),
        ("$1-$5", "one dollar to five dollars"),
    ] {
        let r = run(script, caption);
        assert_eq!((r.matched, r.flagged), (2, 0), "{script}/{caption}");
    }
    equivalent(
        "There were 5 volunteers at the million-dollar fundraiser.",
        "five",
        "5",
        "",
    );
}

#[test]
fn short_hour_labels_keep_their_unit() {
    equivalent("The trip took 3h", "The trip took three hours", "3", "h");
    equivalent("2 H", "two hours", "2", "h");
    assert_eq!(
        run("The trip took 3h", "The trip took 3").items[0].status,
        Finding::UnitChanged
    );
    equivalent("We saw 3 houses", "three", "3", "");
    equivalent("We saw 3 H&J stores", "three", "3", "");
}

#[test]
fn split_compounds_preserve_text_and_cue_range() {
    let vtt = "WEBVTT\n\n00:00.000 --> 00:01.000\nA <b>two-</b>\n\n00:01.100 --> 00:03.000\nmillion-dollar plan.";
    let report = compare("$2 million", vtt).unwrap();
    assert_eq!((report.matched, report.flagged), (1, 0));
    let found = report.items[0].caption.as_ref().unwrap();
    let cue = found.cue.unwrap();
    assert_eq!(
        (cue.first, cue.last, cue.start_ms, cue.end_ms),
        (1, 2, 0, 3000)
    );
    assert_eq!(found.text, "two- million-dollar");
    let srt = run("5 percentage points", "A five-percentage-\npoint change");
    assert_eq!((srt.matched, srt.flagged), (1, 0));
}

#[test]
fn price_intervals_are_part_of_the_amount() {
    for (script, caption, before, after) in [
        ("$5 per month", "$5 per week", "USD/month", "USD/week"),
        ("ten dollars a day", "$10 a year", "USD/day", "USD/year"),
        ("£90 per hour", "£90", "GBP/h", "GBP"),
        ("twenty-five cents", "$0.25/min", "USD", "USD/min"),
        ("€120 a quarter", "€120 annually", "EUR/quarter", "EUR/year"),
        ("3% monthly", "3% annual", "%/month", "%/year"),
        ("40 km/h", "40 km/s", "km/h", "km/s"),
        ("3 miles per hour", "3 miles per minute", "mi/h", "mi/min"),
        ("2 litres per minute", "2 L/s", "L/min", "L/s"),
        ("eight hours a day", "8 hours a week", "h/day", "h/week"),
    ] {
        let result = run(script, caption);
        assert_eq!(result.items.len(), 1, "{script} vs {caption}");
        assert_eq!(result.flagged, 1, "{script} vs {caption}");
        let row = &result.items[0];
        assert_eq!(row.status, Finding::UnitChanged);
        assert_eq!(row.script.as_ref().unwrap().unit, before);
        assert_eq!(row.caption.as_ref().unwrap().unit, after);
        assert_eq!(row.script.as_ref().unwrap().text, script);
        assert_eq!(row.caption.as_ref().unwrap().text, caption);
    }
}

#[test]
fn aliases_preserve_price_precision_and_period() {
    equivalent("ten dollars a month", "$10/mo", "10", "USD/month");
    equivalent("$15 a month after the trial", "$15/mo", "15", "USD/month");
    equivalent("£9 an hour before tax", "£9/h", "9", "GBP/h");
    equivalent("fifty cents per day", "$.50 daily", "0.5", "USD/day");
    equivalent("25 pence a week", "£0.25/wk", "0.25", "GBP/week");
    equivalent(
        "€5.25 a year",
        "5 euros and 25 cents per year",
        "5.25",
        "EUR/year",
    );
    equivalent(
        "-$100 per hour",
        "minus one hundred dollars hourly",
        "-100",
        "USD/h",
    );
    equivalent("twenty percent per year", "20% annually", "20", "%/year");
    equivalent("30 miles an hour", "30 MPH", "30", "mi/h");
    equivalent("90 kilometres per hour", "90 kph", "90", "km/h");
    equivalent("two meters per second", "2 m/s", "2", "m/s");
    equivalent(
        "$2.000001 per minute",
        "USD 2.000001/min",
        "2.000001",
        "USD/min",
    );
    equivalent(
        "a five-dollar-per-month plan",
        "$5 monthly",
        "5",
        "USD/month",
    );
}

#[test]
fn periods_respect_ordinary_phrases_and_separate_amounts() {
    for price in [
        "$5 a month ago",
        "$5 a year later",
        "$5 an hour earlier",
        "$5 a day before",
        "$5 a second time",
        "$5 a second item",
        "$5 a month from now",
        "$5 a week back",
        "$5 a year previously",
        "$5. An hour went by.",
        "$5 per person",
        "$5 for a month",
    ] {
        equivalent(price, "$5", "5", "USD");
    }
    equivalent("five days earlier", "5 days", "5", "days");
    equivalent("It was 20 in May", "20", "20", "");
    equivalent("3 miles. Per hour is a separate line.", "3 mi", "3", "mi");
    let range = run("$5-$10 per month", "$5 to $10/mo");
    assert_eq!((range.matched, range.flagged), (2, 0));
    let two = run("$10 per hour and $5 per day", "$10/h and $5/day");
    assert_eq!((two.matched, two.flagged), (2, 0));
}

#[test]
fn rate_location_spans_contiguous_cues_only() {
    let captions = "WEBVTT\n\n00:00.000 --> 00:01.000\n$15\n\n00:01.050 --> 00:02.000\nper week\n";
    let result = compare("$15 a month", captions).unwrap();
    assert_eq!(result.flagged, 1);
    let amount = result.items[0].caption.as_ref().unwrap();
    assert_eq!(amount.unit, "USD/week");
    assert_eq!(
        (amount.cue.unwrap().first, amount.cue.unwrap().last),
        (1, 2)
    );
    let gap = captions.replace("01.050 --> 00:02", "04.000 --> 00:05");
    let result = compare("$15", &gap).unwrap();
    assert_eq!(result.flagged, 0);
    assert_eq!(
        result.items[0].caption.as_ref().unwrap().cue.unwrap().last,
        1
    );
}
