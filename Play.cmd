@echo off
rem Opens the exported game. Rebuild it with: tools/dev.sh export
if not exist "%~dp0target\export\CitySim.exe" (
  echo No build found. Run tools/dev.sh export first.
  pause
  exit /b 1
)
start "" /D "%~dp0target\export" "%~dp0target\export\CitySim.exe"
