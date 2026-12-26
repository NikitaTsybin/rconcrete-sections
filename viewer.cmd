@echo off
cd /d "%~dp0" || exit /b 1
python -B examples\viewer\live.py
if errorlevel 1 pause
