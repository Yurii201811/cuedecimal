//! Calendar phrases need local context. "Twenty second" can be a duration
//! outside a date, and "nineteen, twenty" should remain two separate values.
use super::{Amount, ONE, Word, currency, minor, pair, small, unit, word};

fn month(s: &str) -> Option<&'static str> {
    Some(match s {
        "january" | "jan" => "January",
        "february" | "feb" => "February",
        "march" | "mar" => "March",
        "april" | "apr" => "April",
        "may" => "May",
        "june" | "jun" => "June",
        "july" | "jul" => "July",
        "august" | "aug" => "August",
        "september" | "sept" | "sep" => "September",
        "october" | "oct" => "October",
        "november" | "nov" => "November",
        "december" | "dec" => "December",
        _ => return None,
    })
}

fn ordinal(s: &str) -> Option<i128> {
    Some(match s {
        "first" => 1,
        "second" => 2,
        "third" => 3,
        "fourth" => 4,
        "fifth" => 5,
        "sixth" => 6,
        "seventh" => 7,
        "eighth" => 8,
        "ninth" => 9,
        "tenth" => 10,
        "eleventh" => 11,
        "twelfth" => 12,
        "thirteenth" => 13,
        "fourteenth" => 14,
        "fifteenth" => 15,
        "sixteenth" => 16,
        "seventeenth" => 17,
        "eighteenth" => 18,
        "nineteenth" => 19,
        "twentieth" => 20,
        "thirtieth" => 30,
        _ => return None,
    })
}

fn day(w: &[Word]) -> Option<(i128, usize)> {
    if let Some(d) = ordinal(word(w, 0)) {
        return Some((d, 1));
    }
    if let Ok(d @ 1..=31) = word(w, 0).parse::<u8>() {
        let expected = match d {
            1 | 21 | 31 => "st",
            2 | 22 => "nd",
            3 | 23 => "rd",
            _ => "th",
        };
        return Some((
            d as i128,
            1 + usize::from(word(w, 1) == expected && w[0].end == w[1].start),
        ));
    }
    if let Some(tens @ (20 | 30)) = small(word(w, 0)) {
        let unit = 1 + usize::from(word(w, 1) == "-");
        if let Some(ones @ 1..=9) = ordinal(word(w, unit)) {
            return (tens + ones <= 31).then_some((tens + ones, unit + 1));
        }
    }
    pair(w, 0).filter(|(d, _)| (1..=31).contains(d))
}

fn explicit_quantity(tail: &[Word], end: usize) -> bool {
    let at = end + usize::from(word(tail, end) == "-");
    let next = word(tail, at);
    unit(tail, at).is_some()
        || currency(next).is_some()
        || minor(next).is_some()
        || super::scale(next).is_some()
        || next == "hundred"
        || (super::money_scale(next).is_some() && currency(word(tail, at + 1)).is_some())
}

fn day_in_month(w: &[Word], i: usize) -> Option<Amount> {
    let tail = &w[i..];
    let (d, end) = day(tail)?;
    if explicit_quantity(tail, end) {
        return None;
    }
    let before = i.checked_sub(1).and_then(|j| {
        if word(w, j) == "the" {
            j.checked_sub(1).and_then(|k| month(word(w, k)))
        } else {
            month(word(w, j))
        }
    });
    let after = month(word(tail, end + usize::from(word(tail, end) == "of")));
    let label = before.or(after)?;
    Some(Amount {
        millionths: d * ONE,
        unit: label,
        end,
    })
}

fn year(w: &[Word], i: usize) -> Option<Amount> {
    let tail = &w[i..];
    let century @ 10..=20 = small(word(tail, 0))? else {
        return None;
    };
    let previous = &w[i.saturating_sub(5)..i];
    let direct = previous.last()?.text.as_str();
    let location = matches!(
        direct,
        "in" | "by"
            | "until"
            | "during"
            | "since"
            | "from"
            | "before"
            | "after"
            | "around"
            | "year"
            | "circa"
            | "of"
            | "through"
    );
    let near_month = previous
        .iter()
        .rev()
        .take_while(|t| !matches!(t.text.as_str(), "." | "!" | "?" | "\u{2029}"))
        .any(|t| month(&t.text).is_some());
    if !location && !near_month {
        return None;
    }
    // May sixteen nineteen ninety = 16 May 1990, not 1619 followed by 90.
    if near_month
        && matches!(small(word(tail, 1)), Some(10..=20))
        && matches!(small(word(tail, 2)), Some(10..=90))
    {
        return None;
    }
    let (rest, end) = match word(tail, 1) {
        "oh" | "zero" => {
            let d @ 1..=9 = small(word(tail, 2))? else {
                return None;
            };
            (d, 3)
        }
        "hundred" => {
            let j = 2 + usize::from(word(tail, 2) == "and");
            pair(tail, j).unwrap_or((0, 2))
        }
        _ => pair(tail, 1).filter(|(n, _)| *n >= 10)?,
    };
    if explicit_quantity(tail, end) {
        return None;
    }
    Some(Amount {
        millionths: (century * 100 + rest) * ONE,
        unit: "",
        end,
    })
}

pub(super) fn date(w: &[Word], i: usize) -> Option<Amount> {
    // Prefer a spoken year after a named month ("in March nineteen ninety").
    year(w, i).or_else(|| day_in_month(w, i))
}
