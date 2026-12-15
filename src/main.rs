// SPDX-License-Identifier: GPL-3.0-or-later
//! CLI for the SigmaOS `write` port — faithful to util-linux write(1):
//! getopt_long("Vh") with permutation, raw argv[1]/argv[2] operand
//! semantics (the `--` terminator permutes to the operand head), utmp
//! recipient search, and the util-linux help/version/diagnostic texts.

use sigmaos_write::*;
use std::ffi::OsString;
use std::process::ExitCode;

struct LongOpt {
    name: &'static str,
    val: i32,
}

const HELP_OPT: i32 = 1001;
const VERSION_OPT: i32 = 1002;
const LONGOPTS: &[LongOpt] = &[
    LongOpt {
        name: "version",
        val: VERSION_OPT,
    },
    LongOpt {
        name: "help",
        val: HELP_OPT,
    },
];

fn prog() -> String {
    std::env::args()
        .next()
        .and_then(|a| {
            std::path::Path::new(&a)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "write".to_string())
}

fn usage() -> ! {
    print!(
        "\nUsage:\n {0} [options] <user> [<ttyname>]\n\n\
Send a message to another user.\n\n\
Options:\n \
 -h, --help     display this help\n \
 -V, --version  display version\n\n\
For more details see write(1).\n",
        prog()
    );
    std::process::exit(0);
}

fn tryhelp() -> ! {
    eprintln!("Try '{} --help' for more information.", prog());
    std::process::exit(1);
}

fn opt_error(msg: &str) -> ! {
    // glibc getopt prints argv[0] verbatim; errtryhelp uses short name.
    let argv0 = std::env::args()
        .next()
        .unwrap_or_else(|| "write".to_string());
    eprintln!("{argv0}: {msg}");
    eprintln!("Try '{} --help' for more information.", prog());
    std::process::exit(1);
}

/// Handle one option argument; every path exits the process.
fn handle_option(arg: &str) -> ! {
    if let Some(long) = arg.strip_prefix("--") {
        let (name, has_eq) = match long.split_once('=') {
            Some((n, _)) => (n, true),
            None => (long, false),
        };
        let matches: Vec<&LongOpt> = LONGOPTS
            .iter()
            .filter(|lo| lo.name.starts_with(name))
            .collect();
        let lo = if matches.len() == 1 {
            matches[0]
        } else if matches.is_empty() {
            opt_error(&format!("unrecognized option '--{long}'"));
        } else if let Some(exact) = matches.iter().find(|lo| lo.name == name) {
            exact
        } else {
            let list = matches
                .iter()
                .map(|lo| format!("'--{}'", lo.name))
                .collect::<Vec<_>>()
                .join(" ");
            opt_error(&format!(
                "option '--{long}' is ambiguous; possibilities: {list}"
            ));
        };
        if has_eq {
            opt_error(&format!("option '--{}' doesn't allow an argument", lo.name));
        }
        match lo.val {
            HELP_OPT => usage(),
            VERSION_OPT => {
                println!("write (sigmaos) 0.1.0");
                std::process::exit(0);
            }
            _ => unreachable!(),
        }
    } else {
        // Every short option exits immediately, so only the first
        // cluster character is ever observed.
        let c = arg[1..].chars().next().unwrap();
        match c {
            'h' => usage(),
            'V' => {
                println!("write (sigmaos) 0.1.0");
                std::process::exit(0);
            }
            _ => opt_error(&format!("invalid option -- '{c}'")),
        }
    }
}

/// getopt_long("Vh") scan: returns (operands, saw_double_dash).
/// -h/-V and errors exit immediately; everything else is an operand.
fn scan_args(args: &[OsString]) -> (Vec<OsString>, bool) {
    let mut operands: Vec<OsString> = Vec::new();
    let mut saw_dd = false;
    for arg in args {
        let s = arg.to_string_lossy().into_owned();
        if saw_dd {
            operands.push(arg.clone());
            continue;
        }
        if s == "--" {
            saw_dd = true;
            continue;
        }
        if s.starts_with('-') && s != "-" {
            handle_option(&s);
        }
        operands.push(arg.clone());
    }
    (operands, saw_dd)
}

fn main() -> ExitCode {
    unsafe {
        let empty = std::ffi::CString::new("").unwrap();
        libc::setlocale(libc::LC_ALL, empty.as_ptr());
    }

    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let (operands, saw_dd) = scan_args(&args);

    // C main() switches on argc and reads argv[1]/argv[2] directly.
    // glibc permutation places a `--` terminator at the head of the
    // operand region, so pseudo-argv = ["--"] + operands when seen.
    let pseudo: Vec<OsString> = if saw_dd {
        let mut v = vec![OsString::from("--")];
        v.extend(operands);
        v
    } else {
        operands
    };

    match pseudo.len() {
        1 | 2 => {}
        _ => tryhelp(),
    }

    let dst_login = pseudo[0].to_string_lossy().into_owned();
    let src_uid = unsafe { libc::getuid() };

    // Sender tty: get_terminal_name + writability check.
    let (src_tty_path, src_tty_name) = match get_terminal_name() {
        Some((p, n)) => {
            match check_tty(&p, true) {
                // stat failed (warn already printed) or gid mismatch
                None => return ExitCode::from(1),
                Some((writable, _)) => {
                    if !writable {
                        eprintln!("write: you have write permission turned off");
                        return ExitCode::from(1);
                    }
                }
            }
            (Some(p), n)
        }
        None => (None, "<no tty>".to_string()),
    };

    let dst_tty_path = if pseudo.len() == 2 {
        let arg = pseudo[1].to_string_lossy().into_owned();
        let path = if arg.starts_with("/dev/") {
            arg
        } else {
            format!("/dev/{arg}")
        };
        let name = path[5..].to_string();
        if !check_utmp(&dst_login, &name) {
            eprintln!("write: {} is not logged in on {}", dst_login, name);
            return ExitCode::from(1);
        }
        match check_tty(&path, true) {
            None => return ExitCode::from(1),
            Some((writable, _)) => {
                if src_uid != 0 && !writable {
                    eprintln!("write: {} has messages disabled on {}", dst_login, name);
                    return ExitCode::from(1);
                }
            }
        }
        path
    } else {
        search_utmp(&dst_login, src_uid, &src_tty_name, src_tty_path.as_deref())
    };

    install_handlers();
    let msg = build_message(src_uid, &src_tty_name);
    if let Err(e) = write_to_tty(&dst_tty_path, &msg) {
        let errno = e.raw_os_error().unwrap_or(0);
        let text = unsafe {
            let p = libc::strerror(errno);
            std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
        };
        eprintln!("write: {}: {}", dst_tty_path, text);
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
