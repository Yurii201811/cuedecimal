//! Audit numeric expressions in timed captions against an approved script.
//!
//! The CLI and offline browser edition use the same parser and aligner.
//! Exact matches refer only to the recognized values and their units.

mod align;
mod captions;
mod number;
#[cfg(target_arch = "wasm32")]
mod wasm;

use serde::Serialize;
use std::fmt;

/// Maximum UTF-8 input length per side, before any normalization.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct Error {
    pub error: String,
}

impl Error {
    fn new(message: impl Into<String>) -> Self {
        Self {
            error: message.into(),
        }
    }
    fn line(number: usize, message: &str) -> Self {
        Self::new(format!("Caption line {number}: {message}"))
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.error)
    }
}
impl std::error::Error for Error {}

/// Cue ordinals count displayed blocks from one. File identifiers may repeat.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CueRange {
    pub first: usize,
    pub last: usize,
    pub start_ms: u64,
    pub end_ms: u64,
}

/// A recognized quantity, exact decimal strings, and evidence in its source.
#[derive(Debug, Clone, Serialize)]
pub struct Mention {
    pub text: String,
    pub value: String,
    pub unit: &'static str,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cue: Option<CueRange>,
    pub context: String,
    /// Offset of this exact expression in the excerpt, in UTF-16 code units.
    pub context_offset: usize,
    #[serde(skip)]
    millionths: i128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Finding {
    Match,
    Changed,
    UnitChanged,
    Missing,
    Extra,
}

#[derive(Debug, Serialize)]
pub struct Comparison {
    pub status: Finding,
    pub script: Option<Mention>,
    pub caption: Option<Mention>,
    pub detail: String,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub schema_version: u8,
    pub cues: usize,
    pub end_ms: u64,
    pub script_values: usize,
    pub caption_values: usize,
    pub matched: usize,
    pub flagged: usize,
    pub items: Vec<Comparison>,
}

fn normalize(text: &str, label: &str) -> Result<String, Error> {
    if text.len() > MAX_BYTES {
        return Err(Error::new(format!("{label} exceeds the 2 MiB limit.")));
    }
    if text.contains('\0') {
        return Err(Error::new(format!(
            "{label} contains a null byte. Use UTF-8 plain text."
        )));
    }
    let clean = text.strip_prefix('\u{feff}').unwrap_or(text);
    Ok(clean.replace("\r\n", "\n").replace('\r', "\n"))
}

/// Compare English plain text to SRT (comma milliseconds) or WebVTT.
/// An empty or malformed input is an error, as is a script without numbers.
/// A caption track with text but no numbers has one finding per missing value.
pub fn compare(script: &str, captions: &str) -> Result<Report, Error> {
    let original = captions::Document::script(&normalize(script, "Script")?)?;
    let subtitles = captions::Document::captions(&normalize(captions, "Captions")?)?;
    let expected = number::extract(&original, "Script")?;
    let actual = number::extract(&subtitles, "Caption")?;
    if expected.is_empty() {
        return Err(Error::new(
            "No supported numbers found in the script. Check that the reference contains a quantity.",
        ));
    }
    let (script_values, caption_values) = (expected.len(), actual.len());
    let items = align::compare(expected, actual);
    let matched = items
        .iter()
        .filter(|row| row.status == Finding::Match)
        .count();
    Ok(Report {
        schema_version: 1,
        cues: subtitles.count,
        end_ms: subtitles.end_ms,
        script_values,
        caption_values,
        matched,
        flagged: items.len() - matched,
        items,
    })
}

/// Format elapsed media time without rounding or 24-hour rollover.
pub fn timecode(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1_000 % 60,
        ms % 1_000
    )
}
