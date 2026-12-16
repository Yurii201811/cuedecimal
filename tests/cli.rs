use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn cli(args: &[&str], data: &[u8]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_cuedecimal"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if !data.is_empty() {
        cmd.stdin.take().unwrap().write_all(data).unwrap();
    }
    cmd.wait_with_output().unwrap()
}
fn out(result: &Output) -> &str {
    std::str::from_utf8(&result.stdout).unwrap()
}

#[test]
fn versions_and_usage() {
    let version = cli(&["--version"], b"");
    assert!(version.status.success());
    assert!(out(&version).contains(env!("CARGO_PKG_VERSION")));
    assert!(out(&cli(&["--help"], b"")).contains("standard input"));
    assert_eq!(cli(&[], b"").status.code(), Some(2));
    assert_eq!(cli(&["-", "-"], b"").status.code(), Some(2));
}

#[test]
fn review_and_pass_are_distinct() {
    let output = cli(&["examples/launch.txt", "examples/launch.srt"], b"");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    assert!(out(&output).contains("3 matched · 2 to review"));
    assert!(out(&output).contains("00:00:01.000  script line 1"));
    assert!(out(&output).contains("100×"));
    let corrected = cli(&["examples/launch.txt", "examples/corrected.vtt"], b"");
    assert!(corrected.status.success());
    assert!(out(&corrected).contains("5 matched · 0 to review"));
}

#[test]
fn json_and_piped_input() {
    let cases = [
        (
            ["--json", "-", "examples/launch.srt"],
            include_bytes!("../examples/launch.txt").as_slice(),
        ),
        (
            ["examples/launch.txt", "-", "--json"],
            include_bytes!("../examples/launch.srt").as_slice(),
        ),
    ];
    for (args, data) in cases {
        let result = cli(&args, data);
        assert_eq!(result.status.code(), Some(1));
        let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(report["schema_version"], 1);
        assert_eq!(report["flagged"], 2);
        assert_eq!(report["items"][0]["script"]["value"], "0.25");
        assert_eq!(report["items"][0]["caption"]["cue"]["start_ms"], 1000);
        assert_eq!(report["items"][1]["status"], "match");
        assert!(report["items"][0]["script"].get("millionths").is_none());
    }
}

#[test]
fn json_errors_go_to_stderr() {
    for (flag, body) in [
        ("-", &[0xffu8][..]),
        ("-", &b"bad timecode"[..]),
        ("nonexistent.srt", &b""[..]),
    ] {
        let result = cli(&["--json", "examples/launch.txt", flag], body);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        let error: serde_json::Value = serde_json::from_slice(&result.stderr).unwrap();
        assert!(error["error"].is_string());
    }
}
