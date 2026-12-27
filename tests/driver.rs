//! Exercise the fixed child protocol without opening sockets.
#![forbid(unsafe_code)]

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn stepped(input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_replay"))
        .arg("--step")
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn rows(result: &Output) -> usize {
    result.stdout.iter().filter(|&&byte| byte == b'\n').count()
}

#[test]
fn truncated_repeated_and_wrong_acknowledgements_stop_the_driver() {
    for (input, expected) in [
        (vec![], 16),
        (vec![1], 16),
        (vec![0, 0], 32),
        (vec![0, 1], 48),
    ] {
        let result = stepped(&input);
        assert!(!result.status.success());
        assert_eq!(rows(&result), expected);
    }
}

#[test]
fn stepped_mode_matches_the_plain_offline_trace() {
    let plain = Command::new(env!("CARGO_BIN_EXE_replay"))
        .env_clear()
        .output()
        .unwrap();
    let result = stepped(&(0..=32).collect::<Vec<_>>());
    assert!(plain.status.success() && result.status.success());
    assert!(plain.stderr.is_empty() && result.stderr.is_empty());
    assert_eq!(rows(&result), 528);
    assert_eq!(plain.stdout, result.stdout);
}

#[test]
fn refuses_other_arguments_without_echoing_them() {
    let result = Command::new(env!("CARGO_BIN_EXE_replay"))
        .arg("private-sentinel")
        .env_clear()
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&result.stderr).contains("private-sentinel"));
}

#[test]
fn reference_plan_scopes_the_pause_and_keeps_manual_blocks() {
    let output = Command::new(env!("CARGO_BIN_EXE_replay"))
        .arg("--reference")
        .env_clear()
        .output()
        .unwrap();
    assert!(output.status.success() && output.stderr.is_empty());
    assert_eq!(
        output.stdout,
        b"100010001000100010001000111010001000111010001000100010001000100010001000"
    );
}
