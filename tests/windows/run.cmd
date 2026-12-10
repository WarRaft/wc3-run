@echo off
cd /d C:\Games\WC3
if "%~1"=="" (start "" War3.exe -window) else (start "" War3.exe -window -loadfile %1)
