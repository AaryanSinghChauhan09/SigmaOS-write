// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-write core library — faithful port of util-linux write(1):
//! terminal detection, tty writability checks, utmp recipient search,
//! the greeting/message writer with fputs_careful escaping, and SIGINT/
//! SIGHUP early termination.

use std::ffi::CStr;
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicI32, Ordering};

pub const UTMP_FILE: &str = "/var/run/utmp";
pub const USER_PROCESS: i16 = 7;

static SIGNAL_RECEIVED: AtomicI32 = AtomicI32::new(0);

// ---- utmp ----

#[derive(Debug, Clone)]
pub struct UtEntry {
    pub ut_type: i16,
    pub line: String,
    pub user: String,
}

fn cstr_at(rec: &[u8], off: usize, len: usize) -> String {
    let end = rec[off..off + len]
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(len);
    String::from_utf8_lossy(&rec[off..off + end]).into_owned()
}

fn i16le(b: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([b[off], b[off + 1]])
}

/// getutxent-style scan of UTMP_FILE returning raw records (no filter —
/// write applies its own matching rules).
pub fn read_utmp_all(path: &str) -> Vec<UtEntry> {
    let data = match std::fs::read(path) {
        Ok(d) => d,
        Err(_) => return Vec::new(),
    };
    const REC: usize = 384;
    let mut out = Vec::new();
    for rec in data.chunks(REC) {
        if rec.len() < REC {
            break;
        }
        out.push(UtEntry {
            ut_type: i16le(rec, 0),
            line: cstr_at(rec, 8, 32),
            user: cstr_at(rec, 44, 32),
        });
    }
    out
}

// ---- tty helpers ----

/// get_terminal_name: first tty stdfd -> (path, name-without-/dev/).
/// Returns None when no std stream is a tty.
pub fn get_terminal_name() -> Option<(String, String)> {
    let mut fd = -1;
    for f in [0, 1, 2] {
        unsafe {
            if libc::isatty(f) == 1 {
                fd = f;
                break;
            }
        }
    }
    if fd < 0 {
        return None;
    }
    let path = unsafe {
        let p = libc::ttyname(fd);
        if p.is_null() {
            return None;
        }
        CStr::from_ptr(p).to_string_lossy().into_owned()
    };
    let name = path.strip_prefix("/dev/").unwrap_or(&path).to_string();
    Some((path, name))
}

/// check_tty(path, tty_writeable, tty_atime, showerror):
/// stat the tty; root always writable; otherwise the tty's group must
/// match egid and S_IWGRP decides writability.
/// Returns (ok, writable, atime). On stat failure prints `warn` when
/// showerror and returns ok=false.
pub fn check_tty(path: &str, showerror: bool) -> Option<(bool, i64)> {
    use std::os::unix::fs::MetadataExt;
    let md = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) => {
            if showerror {
                eprintln!("write: {}: {}", path, e);
            }
            return None;
        }
    };
    unsafe {
        if libc::getuid() == 0 {
            return Some((true, md.atime()));
        }
        if libc::getegid() != md.gid() {
            eprintln!("write: effective gid does not match group of {}", path);
            return None;
        }
        let writable = md.mode() & libc::S_IWGRP != 0;
        Some((writable, md.atime()))
    }
}

/// search_utmp: find the best tty for dst_login. Returns the chosen
/// /dev path (or None to signal the caller must handle the error paths).
/// Errors exit the process like the C errx calls.
pub fn search_utmp(
    dst_login: &str,
    src_uid: u32,
    src_tty_name: &str,
    src_tty_path: Option<&str>,
) -> String {
    let entries = read_utmp_all(UTMP_FILE);
    let mut num_ttys = 0i64;
    let mut valid_ttys = 0i64;
    let mut user_is_me = false;
    let mut best_atime: i64 = 0;
    let mut best_path: Option<String> = None;

    for u in &entries {
        if u.user != dst_login {
            continue;
        }
        num_ttys += 1;
        let path = format!("/dev/{}", u.line);
        let Some((writable, atime)) = check_tty(&path, false) else {
            continue;
        };
        if src_uid != 0 && !writable {
            continue;
        }
        if u.line == src_tty_name {
            user_is_me = true;
            continue;
        }
        if u.ut_type != USER_PROCESS {
            continue;
        }
        valid_ttys += 1;
        if best_atime < atime {
            best_atime = atime;
            best_path = Some(path.clone());
        }
    }

    if num_ttys == 0 {
        eprintln!("write: {} is not logged in", dst_login);
        std::process::exit(1);
    }
    if valid_ttys == 0 {
        if user_is_me {
            match src_tty_path {
                Some(p) => return p.to_string(),
                None => {
                    eprintln!("write: can't find your tty's name");
                    std::process::exit(1);
                }
            }
        }
        eprintln!("write: {} has messages disabled", dst_login);
        std::process::exit(1);
    }
    if valid_ttys > 1 {
        let name = best_path
            .as_deref()
            .map(|p| p.strip_prefix("/dev/").unwrap_or(p))
            .unwrap_or("");
        eprintln!(
            "write: {} is logged in more than once; writing to {}",
            dst_login, name
        );
    }
    best_path.unwrap_or_default()
}

/// check_utmp: does dst_login have a utmp record on dst_tty_name?
/// Matches ANY record type (strncmp on user and line fields).
pub fn check_utmp(dst_login: &str, dst_tty_name: &str) -> bool {
    read_utmp_all(UTMP_FILE)
        .iter()
        .any(|u| u.user == dst_login && u.line == dst_tty_name)
}

// ---- carefulputc (soft_width = 0 variant) ----

/// fputs_careful(s, fp, '^', true, 0): no wrapping — control chars as
/// ^X, non-ASCII via mbtowc/iswprint/wcwidth or \ooo, NUL truncation.
pub fn fputs_careful0(out: &mut Vec<u8>, s: &[u8]) {
    let end = s.iter().position(|&b| b == 0).unwrap_or(s.len());
    let bytes = &s[..end];
    let mut col: i64 = 0;
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\t' {
            col += (7 - (col % 8)) - 1;
        } else if c == b'\r' {
            col = -1;
        } else if c == 0x07 {
            col -= 1;
        }
        if c == b'\n' {
            out.extend_from_slice(b"\r\n");
            i += 1;
            continue;
        }
        unsafe {
            if (c < 0x80 && libc::isprint(c as libc::c_int) != 0)
                || c == 0x07
                || c == b'\t'
                || c == b'\r'
            {
                out.push(c);
                col += 1;
            } else if c < 0x80 {
                out.push(b'^');
                out.push(c ^ 0x40);
                col += 2;
            } else {
                let mut w: libc::wchar_t = 0;
                let clen = mbtowc(
                    &mut w,
                    bytes[i..].as_ptr() as *const libc::c_char,
                    bytes.len() - i,
                );
                let mut emitted = false;
                if clen > 0 {
                    if iswprint(w) != 0 {
                        out.extend_from_slice(&bytes[i..i + clen as usize]);
                        col += wcwidth(w) as i64;
                        i += clen as usize - 1;
                        emitted = true;
                    }
                } else if clen == -1 {
                    mbtowc(std::ptr::null_mut(), std::ptr::null(), 0);
                }
                if !emitted {
                    out.push(b'\\');
                    out.extend_from_slice(format!("{:3o}", c).as_bytes());
                    col += 4;
                }
            }
        }
        i += 1;
    }
}

extern "C" {
    fn mbtowc(pwc: *mut libc::wchar_t, s: *const libc::c_char, n: usize) -> isize;
    fn iswprint(wc: libc::wchar_t) -> libc::c_int;
    fn wcwidth(wc: libc::wchar_t) -> libc::c_int;
}

// ---- do_write ----

fn signal_handler(_signo: libc::c_int) {
    // write(1) sets a flag checked per input line.
    SIGNAL_RECEIVED.store(1, Ordering::SeqCst);
}

pub fn signal_received() -> bool {
    SIGNAL_RECEIVED.load(Ordering::SeqCst) != 0
}

/// Install the SIGINT/SIGHUP handlers like do_write does.
pub fn install_handlers() {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = signal_handler as *const () as libc::sighandler_t;
        libc::sigemptyset(&mut sa.sa_mask);
        sa.sa_flags = 0;
        libc::sigaction(libc::SIGINT, &sa, std::ptr::null_mut());
        libc::sigaction(libc::SIGHUP, &sa, std::ptr::null_mut());
    }
}

/// getlogin(3): login name from utmp, else None.
pub fn getlogin_name() -> Option<String> {
    unsafe {
        let p = libc::getlogin();
        if p.is_null() {
            return None;
        }
        Some(CStr::from_ptr(p).to_string_lossy().into_owned())
    }
}

/// getpwuid(uid)->pw_name or "???".
pub fn pwuid_name(uid: u32) -> String {
    unsafe {
        let pw = libc::getpwuid(uid);
        if pw.is_null() || (*pw).pw_name.is_null() {
            return "???".to_string();
        }
        CStr::from_ptr((*pw).pw_name).to_string_lossy().into_owned()
    }
}

/// gethostname or "???".
pub fn hostname_or_q() -> String {
    unsafe {
        let mut buf = [0i8; 256];
        if libc::gethostname(buf.as_mut_ptr(), buf.len() - 1) == 0 {
            return CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned();
        }
    }
    "???".to_string()
}

/// localtime hour/minute "HH:MM".
pub fn hhmm_now() -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let tm = libc::localtime(&t);
        if tm.is_null() {
            return String::new();
        }
        format!("{:02}:{:02}", (*tm).tm_hour, (*tm).tm_min)
    }
}

/// Build the entire message written to the destination tty:
/// "\r\n\a\a\a" + greeting + "\r\n" + escaped stdin lines + "EOF\r\n".
/// stdin is consumed lazily in C; we read it fully (same observable
/// output since the tty write happens after all input is read anyway —
/// EXCEPT the signal path: C stops reading on SIGINT/SIGHUP. We honor
/// the flag per line as well).
pub fn build_message(src_uid: u32, src_tty_name: &str) -> Vec<u8> {
    let pwuid = pwuid_name(src_uid);
    let login = getlogin_name().unwrap_or_else(|| pwuid.clone());
    let host = hostname_or_q();
    let hm = hhmm_now();

    let mut out = Vec::new();
    out.extend_from_slice(b"\r\n\x07\x07\x07");
    if login != pwuid {
        out.extend_from_slice(
            format!(
                "Message from {}@{} (as {}) on {} at {} ...\r\n",
                login, host, pwuid, src_tty_name, hm
            )
            .as_bytes(),
        );
    } else {
        out.extend_from_slice(
            format!(
                "Message from {}@{} on {} at {} ...\r\n",
                login, host, src_tty_name, hm
            )
            .as_bytes(),
        );
    }

    // getline loop over stdin: fputs_careful per line, stop on signal.
    let mut input = Vec::new();
    let _ = io::stdin().lock().read_to_end(&mut input);
    let mut start = 0usize;
    let mut stop = false;
    for (i, &b) in input.iter().enumerate() {
        if signal_received() {
            stop = true;
            break;
        }
        if b == b'\n' {
            fputs_careful0(&mut out, &input[start..=i]);
            start = i + 1;
        }
    }
    if !stop && start < input.len() && !signal_received() {
        fputs_careful0(&mut out, &input[start..]);
    }
    out.extend_from_slice(b"EOF\r\n");
    out
}

/// Write `data` to dst_tty_path like freopen+printf: open for writing
/// (truncate not needed for ttys) and write all bytes.
pub fn write_to_tty(path: &str, data: &[u8]) -> io::Result<()> {
    // freopen(path, "w", stdout): O_WRONLY|O_CREAT|O_TRUNC
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?;
    f.write_all(data)
}
