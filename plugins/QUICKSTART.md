# YarixAmp Plug-in SDK · API 1

Build a local plug-in with stable Rust (edition 2024), a native linker and
Python 3.11+. macOS also needs Xcode Command Line Tools. Run these commands
in the SDK folder (the `plugins` directory in the source tree). On Windows
use `py -3` in place of `python3` if needed.

## WebAssembly EQ for desktop and Android

Experimental EQ modules are disabled by default. From the player repository root
use one of these local build options.

- macOS — `YARIXAMP_WASM_PLUGINS=1 ./run.sh` after quitting the running app.
- Windows or Linux — `cargo run --locked --release -p yarixamp-desktop --features wasm-plugins`.
- Android — `android/gradlew -p android -PwasmPlugins=true assembleDebug`.

Build the [Warmth example](wasm/warmth.rs) from the SDK directory. Open
**Plug-ins** in the app menu on macOS or in Settings on the other platforms.
Select the experimental EQ actions, import the file and confirm the preview.
See [WebAssembly EQ v1](SDK.md#webassembly-eq-v1) for the limits.

```sh
rustup target add wasm32-unknown-unknown
rustc --edition 2024 --target wasm32-unknown-unknown --crate-type cdylib -C opt-level=z -C panic=abort -C strip=symbols wasm/warmth.rs -o warmth.wasm
```

## Try the examples

```sh
cargo test --locked --workspace --manifest-path template/Cargo.toml
python3 tools/test_sdk.py
python3 tools/plugin-build template
python3 tools/plugin-build template/transport
```

The first build needs Cargo dependencies from the lockfile or a local cache.
The builder stages the native executable and manifest, checks the package,
runs local JSON Lines scenarios and writes a ZIP under each project's
`build/`. Extract the ZIP and keep the entire `.yarixplugin` directory.

| Example | What to try | Windows and Linux permissions |
|---|---|---|
| [My Plugin](template/main.rs) | Change Greeting, then play a track. Look for the title in the status message. | Share track details and player state |
| [Quick Volume](template/transport/main.rs) | Set a low volume and click Apply volume, or click Pause playback. | Allow playback controls |

On macOS open **YarixAmp → Plug-ins…**, install and enable the package.
On Windows and Linux open **Settings → Plug-ins**, choose **Install…**,
select permissions and press **Start**. Linux needs system Bubblewrap.
The Windows host requires AppContainer. Both hosts block network access.
Only install trusted tools.

## Write your own

Copy the whole `template` folder beside it. Keep the nested `sdk` and
`transport` folders with the Cargo workspace. Edit `manifest.json`, including
the unique ID, title and settings. Keep `tool` equal to the Cargo binary
name. Change `main.rs` and update the matching `check*.jsonl` scenarios.
Run `python3 tools/plugin-build my-plugin` to rebuild your copy.

In a separate Rust project, add the local library with
`cargo add --path /path/to/template/sdk`. The SDK owns the input loop and
flushes every command. A simple handler looks like this.

```rust
use yarixamp_plugin_sdk::{run, Command};

fn main() -> std::io::Result<()> {
    run(|host, kind, event| {
        if kind == "track" && host.supports("player") {
            if let Some(title) = event["title"].as_str().filter(|s| !s.is_empty()) {
                host.command(Command::Status(title))?;
            }
        }
        Ok(())
    })
}
```

Read `host.setting(key)` on each event. Settings snapshots replace prior values.
Treat `host.offline()` as binding. A capability in `hello.supports` describes
protocol support, not user consent. Handle `error` and ignore unfamiliar events.
Use `Host::send` for request IDs and platform extensions after checking the
[contract](contract.json). Keep stdout for commands and avoid logging credentials.
Use `serve` with in-memory streams in unit tests. See [SDK.md](SDK.md) for
all API 1 commands, events and limits.

## Compatibility

| Platform | General API 1 | Additional support |
|---|---|---|
| macOS arm64 and x64 | JSON and legacy plist | Signed helpers, DSP, tools, windows and resource packs |
| Linux x64 and ARM64 | JSON | Offline player commands, settings and errors |
| Windows x64 and ARM64 layout | JSON | Same offline subset. Verify on each native architecture before shipping. |
| Android | No native host | Experimental WebAssembly EQ v1 (opt-in) |

To build a multi-target ZIP, repeat `--target` with Rust triples listed in
`desktopTargets` in the contract. Each target needs its Rust standard library
and linker. Sign Mac binaries on a Mac. A cross-build performs static checks
for foreign tools. Run the native checks on each destination as well.

```sh
python3 tools/plugin-check Example.yarixplugin --target linux-arm64
python3 tools/plugin-check Example.yarixplugin --portable --script template/check-track.jsonl
```

The first command inspects a general package without starting its tool. It
checks architecture headers, not dependencies or runtime behavior. The second
**runs the local executable directly** with simulated offline events. Use it
only with trusted code and matching scenarios. Neither the checker nor Cargo
provides player isolation. The checker never runs a foreign binary with
`--target`. Test installation and permissions inside the player separately.
