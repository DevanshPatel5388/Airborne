@echo off
rem Airborne (the Start menu entry): start the bundled brain in its own window
rem unless one already answers, then ask for tasks and run each one with the
rem Windows client in its default mode, dry-run: nothing is clicked or typed.
rem No program of its own: cmd.exe runs this, and the brain runs through
rem airborne-brain.cmd (python.exe -I -B).
setlocal EnableExtensions DisableDelayedExpansion
title Airborne
set "HERE=%~dp0"
set "CLIENT=%HERE%bin\airborne-windows.exe"

echo Airborne for Windows. Dry-run plans only. Background and Drive act.
echo Esc twice stops a task. Drive moves the real mouse and keyboard.
echo.

rem Is a brain answering? --fake: fake backends, so the check installs no
rem input hooks and captures nothing from the screen; without --text it only
rem connects, and exits 1 when no brain answers, 3 or 4 when one does that
rem this launcher did not start, and 0 when the brain is verified. Any
rem other code (2, 5 and up, or negative when Windows cannot load or stops the
rem client) means the client itself failed: stop and say so, never "ready".
rem An ERRORLEVEL variable in the environment would hide the real code.
set "ERRORLEVEL="
rem The owner token of the brain this launcher starts (below). One left in
rem the environment from elsewhere would make the client refuse every brain.
set "AIRBORNE_OWNER_TOKEN="
set "AIRBORNE_OWNER_BRAIN="
if not exist "%CLIENT%" goto no_client
"%CLIENT%" --fake >nul 2>&1
set "CODE=%errorlevel%"
if "%CODE%"=="0" goto ready
rem 3: another Airborne's brain answers and serves only the Airborne that
rem started it. A second brain could not get the port: say so instead.
if "%CODE%"=="3" goto other_airborne
rem 4: something answers that this launcher did not start and that proved
rem nothing: a brain started by hand, or another program on the port.
if "%CODE%"=="4" goto unverified
if not "%CODE%"=="1" goto client_failed
rem No brain answers: start one, but only when its files are there. A brain
rem that already answers needs none of them.
set "MISSING=%HERE%airborne-brain.cmd"
if not exist "%MISSING%" goto missing
set "MISSING=%HERE%brain\python\python.exe"
if not exist "%MISSING%" goto missing
rem A fresh 32-byte owner token for the brain started here. The brain reads
rem it once (AIRBORNE_OWNER_TOKEN) and every client run below proves it holds
rem the same token and checks the brain's answer before anything is sent, so
rem a program that only holds the port gets nothing (same handshake as the
rem Mac app). The check below waits for that proof, not for any reply.
for /f "delims=" %%t in ('call "%MISSING%" -I -B -c "import secrets; print(secrets.token_hex(32))"') do set "AIRBORNE_OWNER_TOKEN=%%t"
if not defined AIRBORNE_OWNER_TOKEN goto no_token
set "AIRBORNE_OWNER_BRAIN=ws://127.0.0.1:8765/v1/session"
echo Starting the Airborne brain in its own window...
rem --only-named-hosted: a key in the environment alone never picks a hosted
rem safety checker or speech-to-text (as the client's own brain start).
start "Airborne brain" /min "%HERE%airborne-brain.cmd" --only-named-hosted
for /l %%i in (1,1,60) do (
  timeout /t 1 /nobreak >nul
  "%CLIENT%" --fake >nul 2>&1 && goto ready
)
echo The brain did not answer within a minute. Open the "Airborne brain"
echo window on the taskbar to see why.
pause
exit /b 1

:other_airborne
echo Airborne is already running: its brain serves only the Airborne that
echo started it. Close the "Airborne brain" window on the taskbar (and the
echo other Airborne window), then start Airborne again.
goto stop

:unverified
echo Something Airborne did not start answers on port 8765, and Airborne cannot
echo verify it, so nothing was shared with it. Close it, then start Airborne
echo again. If it is a brain you started yourself, use it from a terminal:
echo   airborne-windows --use-running-brain --text "..."
goto stop

:no_token
echo Airborne cannot start its brain: the bundled Python made no owner token:
echo   "%MISSING%"
echo Reinstall Airborne to put it back.
goto stop

:no_client
echo Airborne cannot start: the Windows client is missing:
echo   "%CLIENT%"
echo Reinstall Airborne to put it back.
goto stop

:client_failed
echo Airborne cannot start: the Windows client exited with code %CODE%:
echo   "%CLIENT%"
echo Run that file in a terminal to see the error, or reinstall Airborne.
goto stop

:missing
echo Airborne cannot start its brain: this file is missing:
echo   "%MISSING%"
echo Reinstall Airborne to put it back.
goto stop

:stop
pause
exit /b 1

:ready
echo Airborne is ready. Esc twice stops a task.
echo The brain keeps running in its own window; close that window to stop it.
echo.

:ask
set "TASK="
set /p "TASK=What should Airborne do? "
if not defined TASK goto ask
set "MODE=dry-run"
set /p "MODE=Mode [dry-run, background, guide, drive]: "
if not defined MODE set "MODE=dry-run"
set "APP="
set "EXTRA=--confirm ask"
if /i "%MODE%"=="background" (
  set /p "APP=App executable, for example notepad: "
  if not defined APP goto ask
)
if /i "%MODE%"=="drive" (
  set "ALLOW="
  set /p "ALLOW=Drive moves the real mouse and keyboard. Type YES to allow: "
)
if /i "%MODE%"=="drive" if /i not "%ALLOW%"=="YES" goto ask
if /i "%MODE%"=="drive" set "EXTRA=--confirm ask --allow-drive"
rem Delayed expansion keeps & | < > ^ in the task as text; quotes are dropped
rem so the task stays one argument.
setlocal EnableDelayedExpansion
set "TASK=!TASK:"=!"
set "MODE=!MODE:"=!"
set "APP=!APP:"=!"
if defined APP (
  "!CLIENT!" --text "!TASK!" --mode "!MODE!" --private "!APP!" !EXTRA!
) else (
  "!CLIENT!" --text "!TASK!" --mode "!MODE!" !EXTRA!
)
endlocal
echo.
goto ask
