# SigmaOS-write

write(1)-compatible terminal message sender.

Part of the SigmaOS multi-repository component ecosystem.

## Usage

```sh
write USER [TTYNAME]
```

Sends a message to another user's terminal. The message is typed on the
sender's stdin and terminated with `EOF` on a line by itself.

## Build & Test

```sh
cargo build
cargo test
```

## License

GPL-3.0-or-later — see [LICENSE](LICENSE).
