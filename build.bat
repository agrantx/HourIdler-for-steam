@echo off
cd /d "%~dp0"
cargo build --release || (pause & exit /b)
mkdir dist 2>nul
copy /y target\release\HourIdler.exe dist\
for /r target\release\build %%f in (steam_api64.dll) do if exist "%%f" copy /y "%%f" dist\
echo Ready: dist
pause
