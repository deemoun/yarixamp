@echo off
setlocal
set "package=yarixamp"
if "%~1"=="--gui" set "package=yarixamp-desktop"
cargo run --config "%~dp0.cargo\config.toml" --locked --release --manifest-path "%~dp0Cargo.toml" -p %package% -- %*
exit /b %errorlevel%
