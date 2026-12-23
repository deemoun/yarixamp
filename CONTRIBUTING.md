# Contributing to YarixAmp

YarixAmp is an independent fork. Open issues and pull requests in
[deemoun/yarixamp](https://github.com/deemoun/yarixamp). Use English for
repository content. Follow [SECURITY.md](SECURITY.md) for sensitive reports.

## Start locally

1. Install stable Rust and the [platform dependencies](MANUAL.md#build-and-run).
2. Start the desktop with `./run.sh` on macOS, `./run.sh --gui` on Linux or
   `run.bat --gui` on Windows. The [roadmap](ROADMAP.md) lists open checks.
3. Keep each change focused. Add a regression test for a fix and describe
   how you tested it, including the platform, architecture and skin.

## Check a change

Run these from the repository root.

```sh
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

On macOS, `./build.sh test` also checks the standalone bundle. The
[manual workflow](MANUAL.md#manual-builds) runs only when dispatched.
Some hardware and signed-app tests are opt-in. Use disposable profiles
and media copies. Never include real account details, music, private paths
or unredacted logs in a report.

## Keep playback local

- Local playback, profile restore and skin selection must work offline.
  Document new requests in [NETWORK.md](NETWORK.md) and test with loopback fixtures.
- Preserve the [MIT notices](LICENSE) and third-party credits. Include source
  and distribution terms for any new assets. Keep downloaded skin and preset
  collections outside the checkout.
- Edit the [Afterglow sources](crates/core/examples/afterglow) for artwork.
  Regenerate the skin with `cargo run --locked -p yarixamp-core --example afterglow`.
  See [Finder icons](resources/DocumentIcons/README.md) for the macOS generator.
  To rebuild the original AVS set, run `python3 scripts/build_avs_presets.py`.
- Update the [manual](MANUAL.md) or [plug-in guide](guide/README.md) alongside
  user-visible changes. For a new plug-in, start with the [developer kit](plugins/README.md).
