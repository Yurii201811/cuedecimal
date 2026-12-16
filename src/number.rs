//! A deliberately bounded English number grammar. All arithmetic uses
//! millionths of a displayed unit. No floating point or fuzzy money matching.

use crate::captions::{BREAK, Document};
use crate::{Error, Mention};
mod calendar;
mod rate;

const ONE: i128 = 1_000_000;
const MAX_INTEGER: i128 = 999_999_999_999_999;
const MAX_TOKENS: usize = 180_000;
pub(super) const MAX_ITEMS: usize = 2_000;

struct Word {
    text: String,
    start: usize,
    end: usize,
}

fn lex(text: &str) -> Result<Vec<Word>, Error> {
    let mut words = Vec::new();
    let mut stream = text.char_indices().peekable();
    while let Some((start, ch)) = stream.next() {
        if ch.is_whitespace() && ch != BREAK {
            continue;
        }
        if words.len() == MAX_TOKENS {
            return Err(Error::new("Too many words. Check a shorter section."));
        }
        if ch.is_ascii_digit()
            || ch == '.' && stream.peek().is_some_and(|(_, c)| c.is_ascii_digit())
        {
            while let Some(&(i, c)) = stream.peek() {
                if c.is_ascii_digit()
                    || matches!(c, '.' | ',')
                        && text.as_bytes().get(i + 1).is_some_and(u8::is_ascii_digit)
                {
                    stream.next();
                } else {
                    break;
                }
            }
        } else if ch.is_alphabetic() {
            while stream.peek().is_some_and(|(_, c)| c.is_alphabetic()) {
                stream.next();
            }
        }
        let end = stream.peek().map_or(text.len(), |(i, _)| *i);
        let raw = &text[start..end];
        let token = match raw {
            "−" => "minus".into(),
            "‐" | "‑" => "-".into(),
            _ => raw.to_ascii_lowercase(),
        };
        words.push(Word {
            text: token,
            start,
            end,
        });
    }
    Ok(words)
}

fn word(w: &[Word], i: usize) -> &str {
    w.get(i).map_or("", |t| t.text.as_str())
}

fn small(s: &str) -> Option<i128> {
    Some(match s {
        "zero" => 0,
        "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        "twenty" => 20,
        "thirty" => 30,
        "forty" => 40,
        "fifty" => 50,
        "sixty" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        _ => return None,
    })
}

fn scale(s: &str) -> Option<i128> {
    Some(match s {
        "thousand" => 1_000,
        "million" => 1_000_000,
        "billion" => 1_000_000_000,
        _ => return None,
    })
}

fn money_scale(s: &str) -> Option<i128> {
    Some(match s {
        "k" => 1_000,
        "m" | "mn" => 1_000_000,
        "b" | "bn" => 1_000_000_000,
        _ => return None,
    })
}

fn pair(w: &[Word], i: usize) -> Option<(i128, usize)> {
    let n = small(word(w, i))?;
    if n >= 20 {
        let j = after_hyphen(w, i + 1);
        if let Some(m @ 1..=9) = small(word(w, j)) {
            return Some((n + m, j + 1));
        }
    }
    Some((n, i + 1))
}

// Only consume a connector as part of a recognized compound. The hyphen
// can end a caption line, but a separated "-five" starts a signed amount.
fn after_hyphen(w: &[Word], at: usize) -> usize {
    at + usize::from(at > 0 && word(w, at) == "-" && w[at - 1].end == w[at].start)
}

fn following_group(w: &[Word], at: usize) -> usize {
    let next = after_hyphen(w, at);
    if word(w, next) == "and" {
        after_hyphen(w, next + 1)
    } else if at >= 2 && word(w, at - 2) == "-" {
        // "one-hundred-five" has hyphens throughout. Keep the endpoints
        // of "one hundred-two hundred" separate.
        next
    } else {
        at
    }
}

// Return the whole group and the first word after it. "and" only connects
// to a smaller group, so "five and nine" stays two separate mentions.
fn group(w: &[Word], i: usize) -> Option<(i128, usize)> {
    let (n, at) = if matches!(word(w, i), "a" | "an")
        && (word(w, i + 1) == "hundred" || scale(word(w, i + 1)).is_some())
    {
        (1, i + 1)
    } else {
        pair(w, i)?
    };
    let hundred = after_hyphen(w, at);
    if word(w, hundred) != "hundred" || !(1..=99).contains(&n) {
        return Some((n, at));
    }
    let next = following_group(w, hundred + 1);
    Some(match pair(w, next) {
        Some((m, end)) if word(w, after_hyphen(w, end)) != "hundred" => (n * 100 + m, end),
        _ => (n * 100, hundred + 1),
    })
}

fn spoken(w: &[Word]) -> Option<(i128, usize)> {
    let mut total = 0;
    let mut at = 0;
    let mut largest = i128::MAX;
    let mut end = 0;
    while let Some((n, j)) = group(w, at) {
        let marker = after_hyphen(w, j);
        match scale(word(w, marker)) {
            Some(s) if s < largest => {
                largest = s;
                total += n * s;
                end = marker + 1;
                at = following_group(w, end);
            }
            Some(_) => break,
            None => {
                total += n;
                end = j;
                break;
            }
        }
    }
    (end > 0).then_some((total, end))
}

fn digits(s: &str) -> Result<i128, &'static str> {
    let bad =
        "Use English number formatting, such as 1,250.50. Check separators and digit grouping.";
    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    if !frac.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad);
    }
    if frac.len() > 6 {
        return Err("Use at most six decimal places.");
    }
    if whole.contains(',') {
        let mut parts = whole.split(',');
        if !(1..=3).contains(&parts.next().unwrap_or("").len()) || parts.any(|p| p.len() != 3) {
            return Err(bad);
        }
    }
    let integer = if whole.is_empty() {
        0
    } else {
        whole
            .replace(',', "")
            .parse::<i128>()
            .ok()
            .filter(|n| *n <= MAX_INTEGER)
            .ok_or("Use at most 15 whole-number digits.")?
    };
    let fraction = frac.parse::<i128>().unwrap_or(0) * 10_i128.pow((6 - frac.len()) as u32);
    Ok(integer * ONE + fraction)
}

type Parse<T> = Result<Option<T>, &'static str>;
fn magnitude(w: &[Word]) -> Parse<(i128, usize)> {
    let first = word(w, 0);
    let (mut value, mut at) = if first.as_bytes().first().is_some_and(u8::is_ascii_digit)
        || first.starts_with('.') && first.len() > 1
    {
        (digits(first)?, 1)
    } else if let Some((n, end)) = spoken(w) {
        (n * ONE, end)
    } else if first == "point" && matches!(small(word(w, 1)), Some(0..=9)) {
        (0, 0)
    } else if matches!(first, "a" | "an")
        && matches!(word(w, 1), "dollar" | "cent" | "euro" | "penny" | "pound")
    {
        (ONE, 1)
    } else {
        return Ok(None);
    };
    if word(w, at) == "point" && value % ONE == 0 {
        let mut i = at + 1;
        let mut factor = ONE;
        while let Some(digit @ 0..=9) = small(word(w, i)) {
            factor /= 10;
            if factor == 0 {
                return Err("Use at most six spoken decimal places.");
            }
            value += factor * digit;
            i += 1;
        }
        if i > at + 1 {
            at = i;
        }
    }
    let mut marker = after_hyphen(w, at);
    if word(w, marker) == "hundred" && at == 1 && (ONE..100 * ONE).contains(&value) {
        value *= 100;
        at = marker + 1;
        marker = after_hyphen(w, at);
    }
    if let Some(s) = scale(word(w, marker)) {
        value *= s;
        at = marker + 1;
    }
    if value >= (MAX_INTEGER + 1) * ONE {
        return Err("Quantity exceeds 15 whole-number digits.");
    }
    Ok(Some((value, at)))
}

fn currency(s: &str) -> Option<&'static str> {
    Some(match s {
        "$" | "usd" | "dollars" | "dollar" => "USD",
        "£" | "gbp" | "pounds" | "pound" => "GBP",
        "€" | "eur" | "euros" | "euro" => "EUR",
        _ => return None,
    })
}
fn minor(s: &str) -> Option<&'static str> {
    Some(match s {
        "¢" | "cent" | "cents" => "USD",
        "pence" | "penny" | "pennies" | "p" => "GBP",
        _ => return None,
    })
}

fn unit(w: &[Word], i: usize) -> Option<(&'static str, usize)> {
    let second = after_hyphen(w, i + 1);
    match (word(w, i), word(w, second)) {
        ("percentage", "point" | "points") => return Some(("percentage points", second - i + 1)),
        ("per", "cent") => return Some(("%", second - i + 1)),
        _ => (),
    }
    Some((
        match word(w, i) {
            "percent" | "%" | "percentage" => "%",
            "second" | "seconds" | "sec" | "secs" | "s" => "s",
            "minutes" | "minute" | "min" | "mins" => "min",
            "hour" | "hours" | "hr" | "hrs" => "h",
            "h" if word(w, i + 1) != "&" || w[i].end != w[i + 1].start => "h",
            "day" | "days" => "days",
            "week" | "weeks" => "weeks",
            "month" | "months" => "months",
            "year" | "years" => "years",
            "kg" | "kilogram" | "kilograms" | "kilos" => "kg",
            "g" | "gram" | "grams" => "g",
            "mg" | "milligram" | "milligrams" => "mg",
            "liter" | "liters" | "litre" | "litres" | "l" => "L",
            "milliliter" | "milliliters" | "millilitre" | "millilitres" | "ml" => "mL",
            "kilometer" | "kilometers" | "kilometre" | "kilometres" | "km" => "km",
            "meter" | "meters" | "metre" | "metres" | "m" => "m",
            "micrometer" | "micrometers" | "µm" => "µm",
            "centimeter" | "centimeters" | "centimetre" | "centimetres" | "cm" => "cm",
            "millimeter" | "millimeters" | "millimetre" | "millimetres" | "mm" => "mm",
            "mile" | "miles" | "mi" => "mi",
            "mph" => "mi/h",
            "kph" | "kmph" => "km/h",
            "foot" | "feet" | "ft" => "ft",
            "yard" | "yards" | "yd" => "yd",
            "inch" | "inches" => "in",
            "degree" | "degrees" | "°" => match word(w, i + 1) {
                "c" | "celsius" => return Some(("°C", 2)),
                "f" | "fahrenheit" => return Some(("°F", 2)),
                _ => "°",
            },
            _ => return None,
        },
        1,
    ))
}

struct Amount {
    millionths: i128,
    unit: &'static str,
    end: usize,
}

fn parse(w: &[Word], touches_number: bool) -> Parse<Amount> {
    let mut i = 0;
    let sign = |s: &str| match s {
        "-" | "negative" | "minus" => Some(-1),
        "+" | "plus" => Some(1),
        _ => None,
    };
    let mut polarity = if touches_number && word(w, i) == "-" {
        None
    } else {
        sign(word(w, i))
    };
    i += usize::from(polarity.is_some());
    let prefix = match word(w, i) {
        "$" | "£" | "€" | "usd" | "gbp" | "eur" => currency(word(w, i)),
        _ => None,
    };
    if prefix.is_some() {
        i += 1;
        if polarity.is_none() {
            polarity = sign(word(w, i));
            i += usize::from(polarity.is_some());
        }
    }
    let Some((mut value, len)) = magnitude(&w[i..])? else {
        return Ok(None);
    };
    i += len;
    let mut label = "";
    // "$5m" and "5m USD" mean millions. Without a currency, "5m" is a
    // measurement. Keep the same upper limit as for spelled-out scales.
    if let Some(s) = money_scale(word(w, i))
        && (prefix.is_some() || currency(word(w, i + 1)).is_some())
    {
        if scale(word(w, i - 1)).is_some() {
            return Err("Use just one monetary scale.");
        }
        value *= s;
        if value >= (MAX_INTEGER + 1) * ONE {
            return Err("Quantity exceeds 15 whole-number digits.");
        }
        i += 1;
    }
    // In "a twenty-five-cent refill", keep the attributive unit with its
    // number. A hyphen followed by a new price ("$2-$5") starts a range.
    if word(w, i) == "-"
        && (minor(word(w, i + 1)).is_some()
            || matches!(
                word(w, i + 1),
                "dollar" | "dollars" | "pound" | "pounds" | "euro" | "euros"
            )
            || unit(w, i + 1).is_some())
    {
        i += 1;
    }
    // In an English price list "$1 €5", the euro sign belongs to the next
    // number. A trailing marker ("5 EUR") instead qualifies the current one.
    // An ISO code in "10 USD plus 5%" closes the first amount. A symbol
    // in a list such as "$1 €-5" starts the next amount instead.
    let symbol = matches!(word(w, i), "$" | "€" | "£");
    let code = matches!(word(w, i), "usd" | "gbp" | "eur");
    let suffix = if (symbol && sign(word(w, i + 1)).is_some())
        || ((symbol || code) && magnitude(&w[i + 1..])?.is_some())
    {
        None
    } else {
        currency(word(w, i))
    };
    if let Some(sub) = minor(word(w, i)) {
        if prefix.is_some() {
            return Err("Ambiguous currency symbol and minor unit. Spell out the amount.");
        }
        if value % 100 != 0 {
            return Err("Minor unit has too many decimal places.");
        }
        label = sub;
        value /= 100;
        i += 1;
    } else if let Some(main) = prefix.or(suffix) {
        label = main;
        if let Some(suffix) = suffix {
            if suffix != main {
                return Err("Conflicting currency markers. Check the caption or script.");
            }
            i += 1;
        }
        // Recognize a trailing number only if it has an explicit minor unit.
        let mut next = i + usize::from(word(w, i) == "and");
        if value % ONE == 0
            && next < w.len()
            && let Some((change, len)) = magnitude(&w[next..])?
        {
            next += len;
            if let Some(sub) = minor(word(w, next))
                && (sub == main || main == "EUR" && sub == "USD")
                && change < 100 * ONE
                && change % ONE == 0
            {
                value += change / 100;
                i = next + 1;
            }
        }
    } else if let Some((kind, count)) = unit(w, i) {
        label = kind;
        i += count;
    }
    if let Some((rate, end)) = rate::rate(label, w, i) {
        label = rate;
        i = end;
    }
    Ok(Some(Amount {
        millionths: polarity.unwrap_or(1) * value,
        unit: label,
        end: i,
    }))
}

fn decimal(value: i128) -> String {
    let whole = value.abs() / ONE;
    let fraction = value.abs() % ONE;
    let sign = if value < 0 { "-" } else { "" };
    if fraction == 0 {
        return format!("{sign}{whole}");
    }
    format!("{sign}{whole}.{fraction:06}")
        .trim_end_matches('0')
        .to_string()
}

fn excerpt(text: &str, start: usize, end: usize) -> (String, usize) {
    let left = &text[..start];
    let a = left
        .char_indices()
        .rev()
        .take_while(|(_, c)| *c != BREAK)
        .take(44)
        .last()
        .map_or(start, |(i, _)| i);
    let b = text[end..]
        .char_indices()
        .take_while(|(_, c)| *c != BREAK)
        .take(44)
        .last()
        .map_or(end, |(i, c)| end + i + c.len_utf8());
    let prefix = if a != 0 && !text[..a].ends_with(BREAK) {
        "…"
    } else {
        ""
    };
    let suffix = if b != text.len() && !text[b..].starts_with(BREAK) {
        "…"
    } else {
        ""
    };
    let offset = prefix.encode_utf16().count() + text[a..start].trim_start().encode_utf16().count();
    (format!("{prefix}{}{suffix}", text[a..b].trim()), offset)
}

pub(super) fn extract(doc: &Document, source: &str) -> Result<Vec<Mention>, Error> {
    let words = lex(&doc.text)?;
    let mut results = Vec::new();
    let mut i = 0;
    let mut last_end = None;
    while i < words.len() {
        let start = words[i].start;
        let parsed = if let Some(date) = calendar::date(&words, i) {
            Some(date)
        } else {
            // Preserve the minus on a separated value or a new cue. Only an
            // attached hyphen, as in "1-3" or "5-to-10", separates a range.
            let touches_number = last_end.is_some_and(|at: usize| {
                let join = &doc.text[words[at - 1].end..start];
                join.is_empty()
                    || join
                        .strip_prefix(['-', '‐', '‑'])
                        .is_some_and(|s| s.eq_ignore_ascii_case("to"))
            });
            parse(&words[i..], touches_number).map_err(|message| {
                let (line, _) = doc.locate(start, words[i].end);
                Error::new(format!("{source} line {line}: {message}"))
            })?
        };
        if let Some(amount) = parsed {
            if results.len() >= MAX_ITEMS {
                return Err(Error::new(
                    "More than 2,000 numbers on one side. Compare shorter sections.",
                ));
            }
            i += amount.end;
            let end = words[i - 1].end;
            let (line, cue) = doc.locate(start, end);
            let range = doc.line_range(start, end);
            let base = range.start;
            let (context, context_offset) = excerpt(&doc.text[range], start - base, end - base);
            results.push(Mention {
                text: doc.text[start..end].to_string(),
                value: decimal(amount.millionths),
                unit: amount.unit,
                millionths: amount.millionths,
                line,
                cue,
                context,
                context_offset,
            });
            last_end = Some(i);
        } else {
            i += 1;
        }
    }
    Ok(results)
}
