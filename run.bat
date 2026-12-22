@echo off
setlocal
cargo run --locked --release --manifest-path "%~dp0Cargo.toml" -p yarixamp -- %*
exit /b %errorlevel%
