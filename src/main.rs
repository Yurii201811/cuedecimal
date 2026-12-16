use cuedecimal::{Finding, MAX_BYTES, Mention, compare, timecode};
use std::{
    env,
    fs::File,
    io::{Read, Write},
    path::Path,
    process::ExitCode,
};

const HELP: &str = "CueDecimal · audit the numbers in English captions

Usage: cuedecimal [--json] SCRIPT.txt CAPTIONS.srt|CAPTIONS.vtt
       cuedecimal --version

Inputs are UTF-8. Use - for one input from standard input.
Exit 0 = recognized values match, 1 = review needed, 2 = input or usage error.
JSON reports include excerpts from both files. Keep them with the source material.";

fn read(path: &str, label: &str) -> Result<String, String> {
    let reader: Box<dyn Read> = if path == "-" {
        Box::new(std::io::stdin())
    } else {
        Box::new(File::open(Path::new(path)).map_err(|e| format!("Cannot open {label}: {e}"))?)
    };
    let mut data = Vec::new();
    reader
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("Cannot read {label}: {e}"))?;
    if data.len() > MAX_BYTES {
        return Err(format!("{label} exceeds 2 MiB."));
    }
    String::from_utf8(data).map_err(|_| format!("{label} is not valid UTF-8."))
}

// Escape control codes in excerpts while retaining printable, non-ASCII text.
fn label(source: Option<&Mention>) -> String {
    match source {
        None => "[missing]".into(),
        Some(mention) => {
            let mut text = String::new();
            for c in mention.text.chars() {
                if c.is_control() {
                    text.extend(c.escape_default());
                } else {
                    text.push(c);
                }
            }
            text
        }
    }
}

fn run(args: &[String], json: bool) -> Result<(u8, String), String> {
    if args.len() == 1 && matches!(args[0].as_str(), "-h" | "--help") {
        return Ok((0, HELP.into()));
    }
    if args.len() == 1 && matches!(args[0].as_str(), "-V" | "--version") {
        return Ok((0, format!("cuedecimal {}", env!("CARGO_PKG_VERSION"))));
    }
    let rest: Vec<_> = args.iter().filter(|s| s.as_str() != "--json").collect();
    if rest.len() != 2
        || args.len() > 2 + usize::from(json)
        || rest.iter().any(|s| s.starts_with("--"))
    {
        return Err(
            "Expected a script and a caption path. Run cuedecimal --help for usage.".into(),
        );
    }
    if rest[0] == "-" && rest[1] == "-" {
        return Err("Only one input may use standard input.".into());
    }
    let reference = read(rest[0], "script")?;
    let captions = read(rest[1], "captions")?;
    let report = compare(&reference, &captions).map_err(|e| e.to_string())?;
    let code = u8::from(report.flagged > 0);
    if json {
        return Ok((
            code,
            serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?,
        ));
    }
    let mut lines = vec![format!(
        "{} cues · {} matched · {} to review",
        report.cues, report.matched, report.flagged
    )];
    for row in report.items {
        if row.status == Finding::Match {
            continue;
        }
        let time = row
            .caption
            .as_ref()
            .and_then(|m| m.cue)
            .map(|c| timecode(c.start_ms))
            .unwrap_or_else(|| "untimed".into());
        let origin = row
            .script
            .as_ref()
            .map(|m| format!("script line {}", m.line))
            .unwrap_or_else(|| "extra".into());
        lines.push(format!(
            "{time}  {origin}  {} → {}  {}",
            label(row.script.as_ref()),
            label(row.caption.as_ref()),
            row.detail
        ));
    }
    Ok((code, lines.join("\n")))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let json = args.iter().any(|s| s == "--json");
    let (code, text) = match run(&args, json) {
        Ok(output) => output,
        Err(message) => {
            if json {
                eprintln!("{}", serde_json::json!({"error":message}));
            } else {
                eprintln!("cuedecimal: {message}");
            }
            return ExitCode::from(2);
        }
    };
    if writeln!(std::io::stdout().lock(), "{text}").is_err() {
        return ExitCode::from(2);
    }
    ExitCode::from(code)
}
