@echo off
rem One-click install: double-click this, or drag your game folder onto it.
rem   Install.cmd "F:\Games\YourGameFolder"
rem One line per step: each line's %GAME% is read only when that line runs
rem (inside a parenthesized block it would be read before the prompt).
setlocal
set "GAME="
if "%~1"=="" set /p "GAME=Game folder (the one with game_scarlett_master.exe): "
rem Quotes typed or pasted around the folder are dropped; it is passed quoted.
if defined GAME set "GAME=%GAME:"=%"
rem A dropped folder comes quoted; switches such as -NoLaunch pass through.
if not "%~1"=="" powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\install.ps1" %*
if "%~1"=="" if defined GAME powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\install.ps1" "%GAME%"
if "%~1"=="" if not defined GAME powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\install.ps1"
echo.
pause