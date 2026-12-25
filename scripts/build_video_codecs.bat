@echo off
setlocal
cd /d "%~dp0.."
if not defined MSYS2_ROOT set "MSYS2_ROOT=C:\msys64"
if not exist "%MSYS2_ROOT%\usr\bin\bash.exe" (
  echo Install MSYS2 with make, diffutils, perl, tar and xz or set MSYS2_ROOT.
  exit /b 1
)
for /f "usebackq delims=" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSROOT=%%i"
if not defined VSROOT exit /b 1
call "%VSROOT%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 || exit /b 1
set "CHERE_INVOKING=1"
set "MSYS2_PATH_TYPE=inherit"
"%MSYS2_ROOT%\usr\bin\bash.exe" -lc "bash scripts/build_video_codecs.sh"
exit /b %errorlevel%
