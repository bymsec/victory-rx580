@echo off
setlocal
title RX 580 - Old Wolf
cd /d "%~dp0"

echo.
echo ============================================
echo        RX 580 - OLD WOLF BASLATICI
echo ============================================
echo.

if not exist "rx580\run_rx580.ps1" (
  echo HATA: rx580\run_rx580.ps1 bulunamadi.
  echo ZIP dosyasini tamamen cikardigindan emin ol.
  goto :fail
)
if not exist "target\release\victory.exe" (
  echo HATA: target\release\victory.exe bulunamadi.
  goto :fail
)
if not exist "target\release\D3D12\D3D12Core.dll" (
  echo HATA: D3D12Core.dll eksik.
  echo Dosyayi resmi Microsoft DirectX Agility SDK paketinden edin
  echo ve target\release\D3D12 klasorune yerlestir.
  goto :fail
)

echo Oyun klasorunu sec:
echo Bu klasorde game_scarlett_master.exe bulunmali.
echo Ornek: D:\Oyun\GTA6
echo.
set /p GAME_DIR=Oyun klasorunun tam yolunu yaz: 
set "GAME_DIR=%GAME_DIR:"=%"

if not exist "%GAME_DIR%\game_scarlett_master.exe" (
  echo.
  echo HATA: Bu klasorde game_scarlett_master.exe bulunamadi:
  echo "%GAME_DIR%"
  goto :fail
)

echo.
echo Dosyalar bulundu. Baslatici aciliyor...
echo Yonetici olarak calistirma.
echo.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0rx580\run_rx580.ps1" -GameDir "%GAME_DIR%"
set "RC=%ERRORLEVEL%"
echo.
echo Baslatici cikis kodu: %RC%
pause
exit /b %RC%

:fail
echo.
pause
exit /b 1
