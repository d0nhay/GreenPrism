@echo off
title Build GreenPrism (Rust + Tauri v2)
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if exist "E:\Visual Studio tools\VC\Auxiliary\Build\vcvars64.bat" (
  call "E:\Visual Studio tools\VC\Auxiliary\Build\vcvars64.bat" >nul
)
cd /d "%~dp0src-tauri"
echo === Building GreenPrism Launcher (release) ===
cargo build --release
if errorlevel 1 (
  echo.
  echo [ERROR] Build failed!
  pause
  exit /b 1
)
if exist "D:\GreenPrism-target\release\greenprism.exe" (
  copy /y "D:\GreenPrism-target\release\greenprism.exe" "%~dp0GreenPrism.exe" >nul
) else (
  copy /y "target\release\greenprism.exe" "%~dp0GreenPrism.exe" >nul
)
echo.
echo [OK] Ready: %~dp0GreenPrism.exe
pause
