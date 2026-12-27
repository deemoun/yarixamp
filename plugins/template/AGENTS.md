# AGENTS.md — YarixAmp Plug-in Developer Rules

Follow these rules when building or modifying a YarixAmp plug-in in this folder.

## 1. Read First (in order)

1. `../README.md` — overview, prerequisites, and workflow.
2. `../SDK.md` — complete plug-in contract, events, commands, limits, and debugging.
3. `../contract.json` — machine-readable schema validated by `../tools/plugin-check`.

## 2. Contract & Compatibility

- Keep `sdk/` and `transport/` alongside the starter and test the workspace with `cargo test --locked --workspace`.
- Use **only** capabilities with `"status": "stable"` in `../contract.json`. Do not send `planned` / reserved commands or rely on `planned` window contents.
- Treat `stdout` as a strict JSON Lines channel: emit one UTF-8 JSON object per line and flush immediately (`fflush(stdout)`). Write all diagnostics, warnings, and errors to `stderr` only.
- Ignore unknown events and unknown fields on any event. Never crash on unrecognized input.
- Handle `"event": "error"` gracefully (log to `stderr` and continue running).
- Inspect `hello.supports` at startup and degrade cleanly if an optional capability is missing. Declare `requires` in `manifest.json` only for capabilities without which the plug-in cannot function at all.

## 3. Resource & Privacy Rules

- **Zero idle CPU:** block in `readLine()` waiting for host events. Never poll or run periodic timers when idle; if a timer is needed for an active deadline, arm a single timer for that exact deadline and cancel it when idle or hidden.
- **Honor `offline`:** if `network` is `true`, make zero network requests whenever `offline: true` (in `hello` or `settings`). If your plug-in needs no network, keep `network` set to `false`.
- **Fast shutdown:** exit with code `0` within 1 second on `"event": "quit"` and on stdin EOF.

## 4. Definition of Done

A plug-in is ready only when:
1. Use `python3 ../tools/plugin-build .` on Windows and Linux. On macOS, `./build.sh` succeeds (separate `arm64` and `x86_64` tools, ad-hoc signed, zipped).
2. `../tools/plugin-check` passes with **0 FAIL** items (including any custom `--script` JSON Lines scenario testing your plug-in's behavior).

## 5. Do Not

- Do not inject code, dylibs, or hooks into YarixAmp.
- Do not read or modify YarixAmp's app bundle or private folders; store temporary/cache data only under `hello.cache` or explicit user-configured paths.
- Do not store passwords, API tokens, or secrets in `manifest.json`, settings, `stdout`, or `stderr`.
- Do not add external dependencies or third-party Python dependencies unless strictly required and bundled inside the `.yarixplugin`.
