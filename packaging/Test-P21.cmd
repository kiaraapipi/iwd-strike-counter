@echo off
setlocal
pushd "%~dp0" || exit /b 1
iwd-clicker-counter.exe --data-dir .\profil-p21 --save-interval-secs 10
if errorlevel 1 pause
popd
