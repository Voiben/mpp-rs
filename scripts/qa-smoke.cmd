@echo off
setlocal
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0qa-smoke.ps1" %*
set EXITCODE=%ERRORLEVEL%
echo.
if "%EXITCODE%"=="0" (
  echo QA smoke test: PASS
) else (
  echo QA smoke test: FAIL ^(exit %EXITCODE%^)
)
pause
exit /b %EXITCODE%
