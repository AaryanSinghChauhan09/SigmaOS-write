# AGENTS.md — SigmaOS-write

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- No hardcoded secrets — env vars or secret manager only.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.
- Fidelity target: byte-identical observable behaviour vs the reference
  tool where applicable.
- `unsafe` is confined to `src/lib.rs`/`src/main.rs` FFI blocks
  (utmpx, termios, ttyname, signal handlers, strerror).

## Component notes

- write(1)-compatible terminal message sender (util-linux 2.39.3):
  `write <user> [ttyname]`, utmp USER_PROCESS scan (most recent atime,
  skips mesg-disabled ttys unless root, self-write special case),
  `check_tty` egid/S_IWGRP check, greeting `\r\n\a\a\aMessage from
  login@host on tty at HH:MM`, `fputs_careful` escaping with no wrap,
  `EOF\r\n` trailer, SIGINT/SIGHUP handling, raw permuted argv operand
  semantics (`--` lands as argv[1]).

## Repository Skill

- Read `.agents/skills/sigmaos-write-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
