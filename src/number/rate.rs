//! Keep explicit time denominators attached to the preceding quantity.
//! A matching price alone cannot settle a comparison of two rates.

use super::{Word, after_hyphen, word};

// “£5 a year ago” dates a purchase. By contrast, in “£9 an hour
// before tax” the qualifier belongs to the rate. Only disambiguate
// familiar constructions. The editor still sees the full sentence.
fn non_rate_phrase(w: &[Word], at: usize) -> bool {
    let tail = word(w, at + 1);
    match tail {
        "ago" | "earlier" | "later" | "prior" | "previously" | "since" | "back" | "hence" => true,
        "from" => word(w, at + 2) == "now",
        "before" | "after" => matches!(word(w, at + 2), "" | "." | "," | "?" | "!" | ";" | ":"),
        "time" | "item" | "chance" | "copy" | "one" | "attempt" => word(w, at) == "second",
        _ => false,
    }
}

fn period(w: &[Word], i: usize) -> Option<(&'static str, usize)> {
    let at = after_hyphen(w, i);
    let marker = word(w, at);
    let article = matches!(marker, "a" | "an");
    let (label, end) = if article || matches!(marker, "per" | "/") {
        let next = after_hyphen(w, at + 1);
        let label = match word(w, next) {
            "second" | "seconds" | "sec" | "secs" | "s" => "s",
            "minute" | "minutes" | "min" | "mins" => "min",
            "hour" | "hours" | "hr" | "hrs" | "h" => "h",
            "day" | "days" | "d" => "day",
            "week" | "weeks" | "wk" | "wks" => "week",
            "month" | "months" | "mo" | "mos" => "month",
            "quarter" | "quarters" | "qtr" => "quarter",
            "year" | "years" | "yr" | "yrs" | "annum" => "year",
            _ => return None,
        };
        if article && non_rate_phrase(w, next) {
            return None;
        }
        (label, next + 1)
    } else {
        let label = match marker {
            "hourly" => "h",
            "daily" => "day",
            "weekly" => "week",
            "monthly" => "month",
            "quarterly" => "quarter",
            "annual" | "annually" | "yearly" => "year",
            _ => return None,
        };
        (label, at + 1)
    };
    Some((label, end))
}

// Keep the borrowed unit label used by the library and the JSON report.
// This finite table avoids heap allocation when parsing each expression.
macro_rules! rates {
    ($base:expr, $period:expr; $($unit:literal),+ $(,)?) => {
        match $base {
            $($unit => match $period {
                "s" => concat!($unit, "/s"),
                "min" => concat!($unit, "/min"),
                "h" => concat!($unit, "/h"),
                "day" => concat!($unit, "/day"),
                "week" => concat!($unit, "/week"),
                "month" => concat!($unit, "/month"),
                "quarter" => concat!($unit, "/quarter"),
                "year" => concat!($unit, "/year"),
                _ => return None,
            },)+
            _ => return None,
        }
    };
}

pub(super) fn rate(base: &str, w: &[Word], i: usize) -> Option<(&'static str, usize)> {
    let (denominator, end) = period(w, i)?;
    let label = rates!(
        base, denominator;
        "USD", "GBP", "EUR", "%", "percentage points",
        "mi", "km", "m", "cm", "mm", "µm", "ft", "yd", "in",
        "mg", "g", "kg", "L", "mL", "s", "min", "h", "days",
        "weeks", "months", "years", "°", "°C", "°F",
    );
    Some((label, end))
}
