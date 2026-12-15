@echo off
echo run.cmd started> COM1
set DISK=%~d0
set DATA=%LOCALAPPDATA%\DiscordPhoenix
set EMBER=%LOCALAPPDATA%\Ember
mkdir %DATA%
mkdir %EMBER%\plugins
copy /y %DISK%\fake\*.json %DATA%\ > nul
copy /y %DISK%\plugins\*.wasm %EMBER%\plugins\ > nul
rem The probe installs the canary itself, and a first start would open Ember's welcome dialog.
del %EMBER%\plugins\canary.wasm
echo onboarded=true> %EMBER%\launcher.conf
powershell -NoProfile -ExecutionPolicy Bypass -File %DISK%\setup.ps1 %DISK% > %TEMP%\setup.txt 2>&1
type %TEMP%\setup.txt > COM1
echo setup done> COM1
set EMBER_DEVTOOLS=1
copy /y %DISK%\ember\* %LOCALAPPDATA%\Ember\ > nul
start "" /b cmd /c "%LOCALAPPDATA%\Ember\ember.exe --discord %DISK%\discord > %TEMP%\ember.txt 2>&1"
set /p CLIENT=<%DISK%\client.txt
%DISK%\plugin-harness.exe live 127.0.0.1:4242 %DATA% 10.0.2.100:8080 %DISK%\discord\%CLIENT% %DISK%\plugins\canary.wasm > COM1 2>&1
set RESULT=%errorlevel%
type %TEMP%\ember.txt > COM1
echo live exit %RESULT% > COM1
shutdown /s /t 0
wpeutil shutdown
