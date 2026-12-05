@echo off
title FalconDM v3.0.1 - Build Windows Installer
cd /d "%~dp0"

echo ========================================================
echo    FalconDM v3.0.1 Windows Setup Installer Builder
echo ========================================================
echo.

echo [1/3] Building React + TypeScript UI...
call pnpm --dir ui build
if errorlevel 1 (
    echo [ERROR] UI build failed!
    pause
    exit /b 1
)

echo.
echo [2/3] Compiling Rust + Tauri v2 release binary...
cargo build --manifest-path src-tauri\Cargo.toml --release --features tauri/custom-protocol
if errorlevel 1 (
    echo [ERROR] Rust build failed!
    pause
    exit /b 1
)

if not exist "src-tauri\target\release\falcondm.exe" (
    echo [ERROR] Release binary not found at src-tauri\target\release\falcondm.exe
    pause
    exit /b 1
)

echo.
echo [3/3] Generating Setup Installer with Inno Setup...
set "ISCC_PATH=%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe"
if not exist "%ISCC_PATH%" set "ISCC_PATH=C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
if not exist "%ISCC_PATH%" set "ISCC_PATH=C:\Program Files\Inno Setup 6\ISCC.exe"
if not exist "%ISCC_PATH%" set "ISCC_PATH=%LOCALAPPDATA%\Programs\Antigravity IDE\resources\app\node_modules\innosetup\bin\ISCC.exe"

"%ISCC_PATH%" setup.iss

if exist "dist_installer\FalconDM-Setup-v3.0.1.exe" (
    echo.
    echo ========================================================
    echo   [SUCCESS] FalconDM Setup Installer created!
    echo   File: dist_installer\FalconDM-Setup-v3.0.1.exe
    echo ========================================================
) else (
    echo [ERROR] Inno Setup compilation failed!
    pause
    exit /b 1
)

echo.
pause
