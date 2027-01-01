@echo off
rem Opens the W1 water prototype in a visible window. Close the window to stop; it ends by itself after 30 minutes.
rem It holds the tools/dev.sh lock while open, so agents' Godot runs wait for it.
rem Check without a window on the screen: set DEV_WINDOW=off, then watch_water.cmd -- --watch=test
cd /d "%~dp0..\..\.."
if "%DEV_WINDOW%"=="" set DEV_WINDOW=show
set DEV_TIMEOUT=1800
"%ProgramFiles%\Git\bin\bash.exe" tools/dev.sh godot res://dev/proto_water/proto.tscn %*
