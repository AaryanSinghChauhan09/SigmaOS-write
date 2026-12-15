// SPDX-License-Identifier: GPL-3.0-or-later
//! AAA integration tests for SigmaOS-write.

use sigmaos_write::*;
use std::process::Command;

fn write_cmd(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_write"))
        .args(args)
        .output()
        .expect("spawn write")
}

// ---------- utmp / tty helpers ----------

#[test]
fn test_read_utmp_all_parses_records() {
    let entries = read_utmp_all(UTMP_FILE);
    // /var/run/utmp may be empty on some systems; just ensure no panic
    // and fields are sane.
    for e in &entries {
        assert!(e.user.len() <= 32);
        assert!(e.line.len() <= 32);
    }
}

#[test]
fn test_check_utmp_known_user() {
    // root is never in utmp on a normal system; a real logged-in user
    // (if any) must be found on their line.
    let entries = read_utmp_all(UTMP_FILE);
    for e in entries.iter().filter(|e| e.ut_type == USER_PROCESS) {
        assert!(check_utmp(&e.user, &e.line));
    }
}

#[test]
fn test_check_tty_missing_path() {
    assert!(check_tty("/dev/no-such-tty-xyz", false).is_none());
}

#[test]
fn test_get_terminal_name_none_without_tty() {
    // Test process has piped std streams -> no tty.
    assert!(get_terminal_name().is_none());
}

// ---------- carefulputc ----------

#[test]
fn test_careful0_no_wrap_plain() {
    let mut out = Vec::new();
    fputs_careful0(&mut out, b"hello\n");
    assert_eq!(out, b"hello\r\n");
}

#[test]
fn test_careful0_long_line_not_wrapped() {
    let mut out = Vec::new();
    fputs_careful0(&mut out, &[b'x'; 200]);
    // soft_width=0: no padding/wrapping — raw bytes pass through
    assert_eq!(out, vec![b'x'; 200]);
}

#[test]
fn test_careful0_control_and_nul() {
    let mut out = Vec::new();
    fputs_careful0(&mut out, b"a\x01b\0IGNORED\n");
    let s = String::from_utf8_lossy(&out);
    assert!(s.starts_with("a^Ab"));
    assert!(!s.contains("IGNORED"));
}

// ---------- CLI ----------

#[test]
fn test_help_and_version() {
    let h = write_cmd(&["--help"]);
    assert!(h.status.success());
    assert!(String::from_utf8_lossy(&h.stdout).contains("Send a message to another user."));
    let v = write_cmd(&["--version"]);
    assert!(v.status.success());
    assert!(String::from_utf8_lossy(&v.stdout).contains("write"));
}

#[test]
fn test_no_args_tryhelp() {
    let out = write_cmd(&[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Try 'write --help'"));
    // C errtryhelp prints only the Try line for argc errors — but argv0
    // differs, so just check exit code and Try presence.
}

#[test]
fn test_too_many_args() {
    let out = write_cmd(&["a", "b", "c"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Try"));
}

#[test]
fn test_unknown_user_not_logged_in() {
    let out = write_cmd(&["definitely-not-logged-in-xyz"]);
    assert_eq!(out.status.code(), Some(1));
    let s = String::from_utf8_lossy(&out.stderr);
    assert!(s.contains("is not logged in"));
}

#[test]
fn test_invalid_option() {
    let out = write_cmd(&["-z"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("invalid option"));
}

#[test]
fn test_double_dash_semantics() {
    // `write -- root` -> pseudo argv["--","root"] -> "-- is not logged in on root"
    let out = write_cmd(&["--", "root"]);
    assert_eq!(out.status.code(), Some(1));
    let s = String::from_utf8_lossy(&out.stderr);
    assert!(s.contains("-- is not logged in on root"));
}
