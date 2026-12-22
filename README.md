# SigmaOS-write

> `write(1)`-compatible terminal message sender

Sends a message to another user on the same system — writes to their
terminal (`/dev/pts/N` or tty) or delivers it through the write-message
convention used by `mesg`/`wall`-style tools.

## Details

- **Kind:** binary + library (`sigmaos-write`)
- **Language:** Rust
- **Maturity:** Implemented — `cargo test`
- **License:** GPL-3.0-or-later

## Build & Test

```sh
cargo build --release
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Usage

```sh
write <user> [tty]
write --help
write --version
```

Reads the message from stdin and writes it to the target user's terminal,
respecting `mesg` write-permission conventions.

## What's next

Maintained — tracked in `COMPONENT.toml`.

## See Also

- [SigmaOS-messaging](https://github.com/AaryanSinghChauhan09/SigmaOS-messaging)
