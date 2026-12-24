@echo off
cd /d "%~dp0"
cargo build --release || (pause & exit /b)
mkdir dist 2>nul
copy /y target\release\HourIdler.exe dist\
echo Ready: dist
pause
