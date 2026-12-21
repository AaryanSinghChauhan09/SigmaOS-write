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

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers
