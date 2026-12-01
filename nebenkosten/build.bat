@echo off
cargo build --release
if errorlevel 1 (
  echo FEHLER beim Bauen.
  pause
  exit /b 1
)
echo.
echo Fertig! Start: target\release\nebenkosten.exe
pause
