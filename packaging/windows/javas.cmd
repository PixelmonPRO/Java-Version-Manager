@echo off
setlocal DisableDelayedExpansion
"%~dp0set-java.exe" %*
exit /b %errorlevel%
