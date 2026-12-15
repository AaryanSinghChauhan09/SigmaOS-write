# SigmaOS-write

write(1)-compatible terminal message sender.

## Overview

`SigmaOS-write` is a faithful Rust port of the `write` utility: it sends
a message from one logged-in user to another user's terminal, using utmp
records to locate the recipient's tty and checking writability before
delivery.

## Component Contract

See `COMPONENT.toml` for the machine-readable contract (`provides`,
`depends_on`, maturity). See `AGENTS.md` for agent/contributor rules.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
