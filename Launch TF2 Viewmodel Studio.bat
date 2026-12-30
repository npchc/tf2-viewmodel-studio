@echo off
setlocal
pushd "%~dp0" >nul

set "MODE=%~1"
set "LAUNCH_PS1=%~dp0scripts\launch.ps1"

if /I "%MODE%"=="silent" (
    powershell -NoProfile -ExecutionPolicy Bypass -File "%LAUNCH_PS1%" -Mode auto -SpawnConsoleOnBuild
    goto :finish_nopause
)

if /I "%MODE%"=="dev" (
    powershell -NoProfile -ExecutionPolicy Bypass -File "%LAUNCH_PS1%" -Mode dev
    goto :finish
)

if /I "%MODE%"=="rebuild" (
    powershell -NoProfile -ExecutionPolicy Bypass -File "%LAUNCH_PS1%" -Mode rebuild
    goto :finish
)

if /I "%MODE%"=="shortcut" (
    powershell -NoProfile -ExecutionPolicy Bypass -File "%LAUNCH_PS1%" -Mode shortcut
    goto :finish
)

if /I "%MODE%"=="check" (
    powershell -NoProfile -ExecutionPolicy Bypass -File "%LAUNCH_PS1%" -Mode check
    goto :finish_nopause
)

if /I "%MODE%"=="help" (
    powershell -NoProfile -ExecutionPolicy Bypass -File "%LAUNCH_PS1%" -Mode help
    goto :finish
)

if /I "%MODE%"=="/?" (
    powershell -NoProfile -ExecutionPolicy Bypass -File "%LAUNCH_PS1%" -Mode help
    goto :finish
)

powershell -NoProfile -ExecutionPolicy Bypass -File "%LAUNCH_PS1%" -Mode auto

:finish
set "EXIT_CODE=%ERRORLEVEL%"
popd >nul
if not "%EXIT_CODE%"=="0" pause
exit /b %EXIT_CODE%

:finish_nopause
set "EXIT_CODE=%ERRORLEVEL%"
popd >nul
exit /b %EXIT_CODE%
