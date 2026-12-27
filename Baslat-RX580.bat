@echo off
setlocal
cd /d "%~dp0"
title VICTORY CONTROL - RX 580

if exist "%~dp0VictoryControl.exe" (
  start "" "%~dp0VictoryControl.exe"
  exit /b 0
)

echo Victory Control arayuzu bulunamadi.
echo Eski komut satiri baslaticisi ile devam ediliyor.
echo.

if not exist "rx580\run_rx580.ps1" (
  echo HATA: rx580\run_rx580.ps1 bulunamadi.
  goto :fail
)
if not exist "target\release\victory.exe" (
  echo HATA: target\release\victory.exe bulunamadi.
  goto :fail
)
if not exist "target\release\D3D12\D3D12Core.dll" (
  echo HATA: D3D12Core.dll eksik.
  echo Resmi Microsoft DirectX Agility SDK dosyasini target\release\D3D12 klasorune koy.
  goto :fail
)

echo Bu klasorde game_scarlett_master.exe bulunmali.
set /p GAME_DIR=Oyun klasorunun tam yolunu yaz: 
set "GAME_DIR=%GAME_DIR:"=%"
if not exist "%GAME_DIR%\game_scarlett_master.exe" (
  echo HATA: Oyun dosyasi bulunamadi.
  goto :fail
)
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0rx580\run_rx580.ps1" -GameDir "%GAME_DIR%"
set "RC=%ERRORLEVEL%"
echo Baslatici cikis kodu: %RC%
pause
exit /b %RC%

:fail
pause
exit /b 1
