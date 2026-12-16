//! Read timing lines independently of cue identifiers and displayed text.
use crate::{CueRange, Error};

const MAX_LINES: usize = 100_000;
const JOIN_GAP_MS: u64 = 750;

/// A paragraph separator prevents phrases bridging distant or overlapping speakers.
pub(super) const BREAK: char = '\u{2029}';

#[derive(Default)]
pub(super) struct Document {
    pub text: String,
    segments: Vec<Segment>,
    pub count: usize,
    pub end_ms: u64,
}

struct Segment {
    offset: usize,
    line: usize,
    timing: Option<CueRange>,
}

impl Document {
    fn push(&mut self, text: &str, line: usize, timing: Option<CueRange>, gap: bool) {
        if !self.segments.is_empty() {
            self.text.push(if gap { BREAK } else { ' ' });
        }
        self.segments.push(Segment {
            offset: self.text.len(),
            line,
            timing,
        });
        self.text.push_str(text);
    }

    fn segment(&self, pos: usize) -> &Segment {
        let i = self.segments.partition_point(|seg| seg.offset <= pos);
        &self.segments[i - 1]
    }

    pub fn locate(&self, from: usize, to: usize) -> (usize, Option<CueRange>) {
        let start = self.segment(from);
        let end = self.segment(to - 1);
        let range = start.timing.zip(end.timing).map(|(a, b)| CueRange {
            last: b.last,
            end_ms: b.end_ms,
            ..a
        });
        (start.line, range)
    }

    /// Limit evidence to the lines that contain this expression, even if
    /// another cue follows immediately after its final word.
    pub fn line_range(&self, from: usize, to: usize) -> std::ops::Range<usize> {
        let next = self.segments.partition_point(|s| s.offset < to);
        let end = self
            .segments
            .get(next)
            .map_or(self.text.len(), |s| self.text[..s.offset].trim_end().len());
        self.segment(from).offset..end
    }

    pub fn script(input: &str) -> Result<Self, Error> {
        let mut doc = Document::default();
        let mut gap = false;
        for (i, line) in input.lines().enumerate() {
            if i >= MAX_LINES {
                return Err(Error::new("Script exceeds 100,000 lines."));
            }
            let line = line.trim();
            if line.is_empty() {
                gap = true;
            } else {
                doc.push(line, i + 1, None, gap);
                gap = false;
            }
        }
        if doc.text.is_empty() {
            return Err(Error::new("Provide a plain-text script."));
        }
        Ok(doc)
    }

    pub fn captions(input: &str) -> Result<Self, Error> {
        let mut doc = Document::default();
        let mut buffer = vec![];
        let mut vtt = false;
        let mut first = true;
        let mut previous = None;
        let mut has_header = false;
        for (i, line) in input.lines().chain(std::iter::once("")).enumerate() {
            if i > MAX_LINES {
                return Err(Error::new("Captions exceed 100,000 lines."));
            }
            if !line.trim().is_empty() {
                buffer.push((i + 1, line.trim()));
                continue;
            }
            if buffer.is_empty() {
                continue;
            }
            let block = buffer.as_slice();
            let (number, heading) = block[0];
            if first {
                vtt = heading.split_whitespace().next() == Some("WEBVTT");
                first = false;
                has_header = vtt;
            }
            if has_header {
                if block.iter().any(|(_, s)| s.contains("-->")) {
                    return Err(Error::line(
                        number,
                        "Leave a blank line after the WEBVTT header.",
                    ));
                }
                has_header = false;
            } else if vtt
                && (heading.split_whitespace().next() == Some("NOTE")
                    || matches!(heading, "STYLE" | "REGION"))
            {
                // VTT metadata can contain many numeric tokens. None are spoken.
            } else {
                let at = usize::from(!heading.contains("-->"));
                if !vtt && at == 1 && !heading.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(Error::line(
                        number,
                        "Expected an SRT cue number or a timestamp. WebVTT needs a WEBVTT header.",
                    ));
                }
                let &(timing_line, timing) = block
                    .get(at)
                    .ok_or_else(|| Error::line(number, "Missing cue timing line."))?;
                let (start_ms, end_ms) = parse_timing(timing, vtt).ok_or_else(|| {
                    Error::line(
                        timing_line,
                        "Invalid time range. Check the timestamp fields and end time.",
                    )
                })?;
                let mut gap = false;
                if let Some((old_start, old_end)) = previous {
                    if start_ms < old_start {
                        return Err(Error::line(
                            timing_line,
                            "Cues must be in start-time order.",
                        ));
                    }
                    gap = start_ms < old_end || start_ms - old_end > JOIN_GAP_MS;
                }
                previous = Some((start_ms, end_ms));
                doc.count += 1;
                doc.end_ms = doc.end_ms.max(end_ms);
                let cue = CueRange {
                    first: doc.count,
                    last: doc.count,
                    start_ms,
                    end_ms,
                };
                let mut wrote = false;
                for &(text_line, row) in &block[at + 1..] {
                    if row.contains("-->") {
                        return Err(Error::line(text_line, "Separate cues with a blank line."));
                    }
                    let clean = visible_text(row);
                    let clean = clean.trim();
                    if !clean.is_empty() {
                        doc.push(clean, text_line, Some(cue), !wrote && gap);
                        wrote = true;
                    }
                }
                if !wrote {
                    return Err(Error::line(
                        timing_line,
                        "This cue has no visible caption text.",
                    ));
                }
            }
            buffer.clear();
        }
        if doc.count == 0 {
            return Err(Error::new("No cues found. Provide SRT or WebVTT captions."));
        }
        Ok(doc)
    }
}

fn parse_timing(timing: &str, vtt: bool) -> Option<(u64, u64)> {
    let (start, rest) = timing.split_once("-->")?;
    let mut end = rest.split_whitespace();
    let start = timestamp(start.trim(), vtt)?;
    let stop = timestamp(end.next()?, vtt)?;
    if end.any(|part| !part.contains(':') || part.contains("-->")) {
        return None;
    }
    (stop > start).then_some((start, stop))
}

fn timestamp(s: &str, vtt: bool) -> Option<u64> {
    let (clock, ms) = s.split_once(if vtt { '.' } else { ',' })?;
    let digits = |part: &str, min, max| {
        ((min..=max).contains(&part.len()) && part.bytes().all(|c| c.is_ascii_digit()))
            .then(|| part.parse::<u64>().ok())
            .flatten()
    };
    let millis = digits(ms, 3, 3)?;
    let mut parts = clock.rsplit(':');
    let secs = digits(parts.next()?, 2, 2)?;
    let mins = digits(parts.next()?, 2, 2)?;
    let hours = match parts.next() {
        Some(h) => digits(h, 2, 6)?,
        None if vtt => 0,
        _ => return None,
    };
    (parts.next().is_none() && secs < 60 && mins < 60)
        .then_some(((hours * 60 + mins) * 60 + secs) * 1000 + millis)
}

fn visible_text(s: &str) -> String {
    // Remove display markup before decoding literals such as &lt;5. Do not
    // discard ordinary comparison text between less-than and greater-than signs.
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((head, tail)) = rest.split_once('<') {
        out.push_str(head);
        let Some((tag, after)) = tail.split_once('>') else {
            out.push('<');
            rest = tail;
            break;
        };
        let name = tag
            .trim_start_matches('/')
            .split([' ', '.', '\t'])
            .next()
            .unwrap_or("");
        if matches!(
            name,
            "b" | "i"
                | "u"
                | "c"
                | "ruby"
                | "rt"
                | "v"
                | "lang"
                | "font"
                | "B"
                | "I"
                | "U"
                | "FONT"
        ) || timestamp(tag, true).is_some()
        {
            rest = after;
        } else {
            out.push('<');
            out.push_str(tag);
            out.push('>');
            rest = after;
        }
    }
    out.push_str(rest);
    // Decode once, after removing markup. Escaped text stays visible, and
    // numeric character references never appear as extra quantities.
    html_escape::decode_html_entities(&out).replace('\u{a0}', " ")
}
