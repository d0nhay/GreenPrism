@echo off
title GreenPrism Launcher (Rust)
cd /d "%~dp0"
if exist "GreenPrism.exe" (
  start "" "GreenPrism.exe"
) else if exist "D:\GreenPrism-target\release\greenprism.exe" (
  start "" "D:\GreenPrism-target\release\greenprism.exe"
) else (
  echo Сборка GreenPrism еще не выполнена. Запусти 2_BUILD_RELEASE.bat
  pause
)
