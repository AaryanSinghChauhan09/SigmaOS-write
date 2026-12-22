# SigmaOS-write — Current Working & Connection Status

## Component

- **Name:** SigmaOS-write
- **Description:** write(1)-compatible terminal message sender
- **Manifest:** `COMPONENT.toml`
- **Agent rules:** `AGENTS.md`

## Working status

- Implementation: Rust crate (`src/lib.rs` + `src/main.rs`), real working code — no stubs.
- Verification gates: `cargo build`, `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check`.
- Tests: 13 AAA-pattern integration tests under `tests/` covering utmp parsing, tty checks, carefulputc escaping, and CLI paths.
- Differential verification: byte-identical stdout/stderr/exit status vs util-linux `write` 2.39.3 across the full option/error surface, including inside a real pty (`script`) for tty-detection paths; only `--version` differs intentionally (`write (sigmaos) 0.1.0` vs `write from util-linux 2.39.3`).
- Faithful port of util-linux `write.c`: utmp USER_PROCESS scan with most-recent-atime selection, mesg-disabled skip unless root, self-write special case, `check_tty` egid/S_IWGRP check, greeting + `EOF\r\n` trailer, SIGINT/SIGHUP early termination, raw permuted argv operand semantics.

## Contract

- Provides:  `write`
- Depends on:
- Interconnect hook: `tools-sigmaos.sh`

## Connection status

- Part of the SigmaOS multi-repository component ecosystem; single `main` branch per repository.
- Cross-component wiring is declared in `COMPONENT.toml` ([contract] provides/depends_on) and exercised through `tools-sigmaos.sh`.
- Gaps and next milestones are tracked in `COMPONENT.toml` ([maturity]) and the project wiki.

## AI agent rules for future development

See `AGENTS.md` — it is the authoritative rule set (build/test gates, no-unsafe-in-Rust-code paths, AAA tests,
GPL-3.0-or-later, SigmaOS identity, no upstream references, fail-fast, secure defaults).

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Implemented`
- **Test evidence:** cargo test
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
