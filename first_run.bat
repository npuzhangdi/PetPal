@echo off
setlocal EnableExtensions EnableDelayedExpansion
cd /d "%~dp0"
title PetPal First-Run Setup
color 0F
set "PYTHONUTF8=1"
set "PYTHONDONTWRITEBYTECODE=1"
set "PYTHONUNBUFFERED=1"

echo ============================================================
echo   PetPal v0.0.0  First-Run Setup
echo   Steps: [1] Select Python  [2] Create venv  [3] Install deps  [4] Build launcher
echo ============================================================
echo.

REM ============================================================
REM [1] Detect installed Python interpreters
REM     where python / python3 (primary) + py launcher + registry + common dirs
REM ============================================================
echo [1/4] Detecting installed Python ...
echo.

set "PYLIST=%TEMP%\petpal_python_list_%RANDOM%.txt"
set "PYVER=%TEMP%\petpal_python_ver_%RANDOM%.txt"
set "PYRAW=%TEMP%\petpal_py_launcher_%RANDOM%.txt"
if exist "%PYLIST%" del /q "%PYLIST%" >nul 2>nul
if exist "%PYVER%" del /q "%PYVER%" >nul 2>nul
if exist "%PYRAW%" del /q "%PYRAW%" >nul 2>nul
> "%PYLIST%" type nul
> "%PYRAW%" type nul

REM Source 1: where python / where python3 - interpreters available on PATH
for %%n in (python python3) do (
    for /f "delims=" %%p in ('where %%n 2^>nul') do call :add_python "%%p"
)

REM Source 2: py launcher - installed by the official installer, works without PATH
set "PYPATH="
for /f "delims=" %%p in ('where py 2^>nul') do call :pick_py_launcher "%%~p"
if not defined PYPATH goto :detect_py_done
"!PYPATH!" -0p > "%PYRAW%" 2>nul
for /f "usebackq delims=" %%l in ("%PYRAW%") do call :add_py_launcher_line "%%l"
:detect_py_done

REM Source 3: registry - ExecutablePath written by the official installer
for /f "tokens=2,*" %%a in ('reg query "HKLM\SOFTWARE\Python\PythonCore" /s /v ExecutablePath 2^>nul ^| findstr /i "ExecutablePath"') do call :add_python "%%~b"
for /f "tokens=2,*" %%a in ('reg query "HKLM\SOFTWARE\WOW6432Node\Python\PythonCore" /s /v ExecutablePath 2^>nul ^| findstr /i "ExecutablePath"') do call :add_python "%%~b"
for /f "tokens=2,*" %%a in ('reg query "HKCU\SOFTWARE\Python\PythonCore" /s /v ExecutablePath 2^>nul ^| findstr /i "ExecutablePath"') do call :add_python "%%~b"

REM Source 4: common install directories - fallback when PATH was cleaned up
for /d %%d in ("%LOCALAPPDATA%\Programs\Python\Python3*" "%ProgramFiles%\Python3*" "%ProgramFiles%\Python\Python3*" "C:\Python3*" "D:\Python3*") do (
    if exist "%%~d\python.exe" call :add_python "%%~d\python.exe"
)

set /a PN=0
for /f "usebackq tokens=1,* delims=|" %%a in ("%PYLIST%") do (
    set /a PN+=1
    echo    [!PN!]python%%a   %%~b
)

if not !PN!==0 goto :have_python
echo.
echo   [Python not found]
echo.
echo   Checked: where python / python3, the py launcher, registry install
echo   records, and common install directories.
echo.
echo   Please install the official 64-bit CPython 3.10 - 3.14 and tick the
echo   "Add python.exe to PATH" option during installation.
echo   If Python is installed but still not detected, run "where python" in a
echo   command prompt to see whether the system can find it; if not, add the
echo   folder containing python.exe to PATH.
echo.
echo   Official downloads:  https://www.python.org/downloads/windows/
echo   Mirror directory:    https://mirrors.tuna.tsinghua.edu.cn/python/
echo.
echo   After installing, double-click first_run.bat again.
echo.
pause
exit /b 1
:have_python

:pick_python
echo.
set "SEL="
set /p "SEL=Select the Python to use [1-!PN!] (Enter = 1): "
for /f "tokens=* delims= " %%x in ("!SEL!") do set "SEL=%%x"
if "!SEL!"=="" set "SEL=1"
set "PY="
set "PV="
set /a IX=0
for /f "usebackq tokens=1,* delims=|" %%a in ("%PYLIST%") do (
    set /a IX+=1
    if "!IX!"=="!SEL!" (
        set "PV=%%a"
        set "PY=%%~b"
    )
)
if defined PY goto :python_selected
echo   Invalid number, please try again.
goto :pick_python
:python_selected
echo.
echo   Selected: Python !PV!
echo   Path    : !PY!
"!PY!" -V
if not errorlevel 1 goto :python_runs
echo   [Error] This Python cannot run. Please pick another number.
goto :pick_python
:python_runs
"!PY!" -I -c "import sys,struct;v=sys.version_info;raise SystemExit(0 if sys.implementation.name=='cpython' and v.major==3 and v.minor in (10,11,12,13,14) and struct.calcsize('P')==8 else 1)"
if not errorlevel 1 goto :python_compatible
echo   [Error] PetPal requires the official 64-bit CPython 3.10 - 3.14.
echo   Please pick another number, or install a compatible build from python.org.
goto :pick_python
:python_compatible
if exist "%PYLIST%" del /q "%PYLIST%" >nul 2>nul
if exist "%PYVER%" del /q "%PYVER%" >nul 2>nul
if exist "%PYRAW%" del /q "%PYRAW%" >nul 2>nul

REM ============================================================
REM [2] Create the virtual environment
REM ============================================================
echo.
echo [2/4] Preparing the .venv virtual environment ...
if not exist ".venv\Scripts\python.exe" goto :create_venv
echo   Existing virtual environment found: !CD!\.venv
set "RE="
set /p "RE=Delete and rebuild it [y/N] (Enter = keep the current one): "
if /i "!RE!"=="y" goto :rebuild_venv
goto :venv_ready
:rebuild_venv
echo   Removing the old virtual environment ...
rmdir /s /q ".venv"
:create_venv
echo   Creating the virtual environment ...
"!PY!" -m venv ".venv"
if not errorlevel 1 goto :venv_check
echo.
echo   [Error] Failed to create the virtual environment.
echo   Possible causes: this Python has no venv module, or the install
echo   directory is not writable.
echo   Suggestion: try another Python version, or rerun as administrator.
pause
exit /b 1
:venv_check
if exist ".venv\Scripts\python.exe" goto :venv_ready
echo   [Error] .venv\Scripts\python.exe was not created.
pause
exit /b 1
:venv_ready
set "VPY=!CD!\.venv\Scripts\python.exe"
echo   Virtual environment ready:
"!VPY!" -V

REM Calibrate the venv interpreters with the medium-integrity base Python.
REM If the install directory carries a low-integrity label, python.exe inside
REM the venv inherits it; build.py is then treated as low-integrity, which
REM prevents the desktop tray from being registered.
echo   Calibrating virtual environment interpreter integrity ...
"!PY!" -I -B -c "import sys;sys.path.insert(0,'tools');from windows_integrity import prepare_desktop_executable,require_desktop_installer;from pathlib import Path;r=Path('.').resolve();require_desktop_installer();prepare_desktop_executable(r/'.venv/Scripts/python.exe',r);prepare_desktop_executable(r/'.venv/Scripts/pythonw.exe',r)"
if not errorlevel 1 goto :env_prepared
echo   [Error] This session has insufficient privileges to calibrate the
echo   virtual environment interpreters.
echo   Double-click first_run.bat directly from Explorer and run it again.
echo   Do not start it from a terminal, an IDE, or another restricted process.
echo   Administrator rights are NOT required.
pause
exit /b 1
:env_prepared
echo   Interpreter integrity calibrated.

REM ============================================================
REM [3] Choose a package index and install dependencies
REM ============================================================
echo.
echo [3/4] Choose the Python package index
echo.
echo    [1] Tsinghua TUNA   https://pypi.tuna.tsinghua.edu.cn/simple
echo    [2] Aliyun          https://mirrors.aliyun.com/pypi/simple/
echo    [3] Tencent Cloud   https://mirrors.cloud.tencent.com/pypi/simple
echo    [4] USTC            https://mirrors.ustc.edu.cn/pypi/simple
echo    [5] Official PyPI   https://pypi.org/simple
echo    [6] Custom URL
echo    [7] Try every source in order
echo.

:pick_mirror
set "MC="
set "INDEX="
set "INDEX_NAME="
set /p "MC=Select the package index [1-7] (Enter = Tsinghua): "
if "!MC!"=="" set "MC=1"
if "!MC!"=="1" goto :src_tsinghua
if "!MC!"=="2" goto :src_aliyun
if "!MC!"=="3" goto :src_tencent
if "!MC!"=="4" goto :src_ustc
if "!MC!"=="5" goto :src_pypi
if "!MC!"=="6" goto :src_custom
if "!MC!"=="7" goto :src_all
echo   Invalid input, please choose again.
goto :pick_mirror
:src_tsinghua
set "INDEX=https://pypi.tuna.tsinghua.edu.cn/simple"
set "INDEX_NAME=Tsinghua TUNA"
goto :src_done
:src_aliyun
set "INDEX=https://mirrors.aliyun.com/pypi/simple/"
set "INDEX_NAME=Aliyun"
goto :src_done
:src_tencent
set "INDEX=https://mirrors.cloud.tencent.com/pypi/simple"
set "INDEX_NAME=Tencent Cloud"
goto :src_done
:src_ustc
set "INDEX=https://mirrors.ustc.edu.cn/pypi/simple"
set "INDEX_NAME=USTC"
goto :src_done
:src_pypi
set "INDEX=https://pypi.org/simple"
set "INDEX_NAME=Official PyPI"
goto :src_done
:src_custom
set /p "INDEX=Enter the package index URL: "
set "INDEX_NAME=Custom URL"
goto :src_done
:src_all
set "INDEX_NAME=Try every source in order"
goto :src_done
:src_done
if defined INDEX goto :src_valid
if "!MC!"=="7" goto :src_valid
echo   Invalid input, please choose again.
goto :pick_mirror
:src_valid
echo.
echo   Using index: !INDEX_NAME!
if defined INDEX echo   URL: !INDEX!
echo.

if exist "requirements.txt" goto :has_requirements
echo   [Error] requirements.txt was not found, cannot install dependencies.
pause
exit /b 1
:has_requirements

"!VPY!" -I -c "import PySide6; from PySide6 import QtCore; import shiboken6" >nul 2>nul
if errorlevel 1 goto :need_install
echo   Dependencies already present in this virtual environment, skipping.
goto :install_done
:need_install

set "UPGRADE_INDEX=!INDEX!"
if not "!MC!"=="7" goto :upgrade_pip
set "UPGRADE_INDEX=https://pypi.tuna.tsinghua.edu.cn/simple"
:upgrade_pip
echo   Upgrading pip ...
"!VPY!" -I -m pip install --upgrade pip -i "!UPGRADE_INDEX!" --timeout 60 --disable-pip-version-check
if errorlevel 1 echo   [Note] pip upgrade failed (safe to ignore), continuing ...

echo.
echo   Installing project dependencies. The first install may take a few
echo   minutes, please wait.
echo   Download progress, live speed and ETA are shown below.
echo.

set "USED_INDEX=!INDEX!"
if not "!MC!"=="7" goto :single_install

:install_all
call :pip_try https://pypi.tuna.tsinghua.edu.cn/simple
if not errorlevel 1 goto :install_done
call :pip_try https://mirrors.aliyun.com/pypi/simple/
if not errorlevel 1 goto :install_done
call :pip_try https://mirrors.cloud.tencent.com/pypi/simple
if not errorlevel 1 goto :install_done
call :pip_try https://mirrors.ustc.edu.cn/pypi/simple
if not errorlevel 1 goto :install_done
call :pip_try https://pypi.org/simple
if not errorlevel 1 goto :install_done
goto :install_failed

:single_install
"!VPY!" -I -m pip install --ignore-installed -r "requirements.txt" -i "!INDEX!" --timeout 60 --retries 1 --disable-pip-version-check --progress-bar on
if errorlevel 1 goto :install_failed
goto :install_done

:pip_try
echo   Trying source: %~1
set "USED_INDEX=%~1"
"!VPY!" -I -m pip install --ignore-installed -r "requirements.txt" -i "%~1" --timeout 60 --retries 1 --disable-pip-version-check --progress-bar on
exit /b %ERRORLEVEL%

:install_failed
echo.
echo   [Error] Failed to install dependencies.
echo   Suggestion: rerun this file and choose another source, or check your
echo   network and proxy settings.
pause
exit /b 1

:install_done
if "!MC!"=="7" goto :verify_deps_start
> ".venv\pip.ini" echo [global]
>> ".venv\pip.ini" echo index-url = !INDEX!
>> ".venv\pip.ini" echo timeout = 60
>> ".venv\pip.ini" echo disable-pip-version-check = true

:verify_deps_start
echo.
echo   Verifying dependencies ...
call :verify_deps
if not errorlevel 1 goto :verify_ok

echo.
echo   [Warning] Dependencies did not land in the current virtual
echo   environment. Force-reinstalling ...
echo   Diagnostics:
"!VPY!" -I -c "import sys,importlib.util;print('     executable: '+sys.executable);print('     prefix    : '+sys.prefix);print('     PySide6   : '+str(importlib.util.find_spec('PySide6')))"
echo   Force reinstall: --ignore-installed
if defined USED_INDEX goto :repair_with_index
"!VPY!" -I -m pip install --ignore-installed -r "requirements.txt" --timeout 60 --retries 1 --disable-pip-version-check --progress-bar on
goto :repair_done
:repair_with_index
"!VPY!" -I -m pip install --ignore-installed -r "requirements.txt" -i "!USED_INDEX!" --timeout 60 --retries 1 --disable-pip-version-check --progress-bar on
:repair_done
call :verify_deps
if not errorlevel 1 goto :verify_ok

echo.
echo   [Error] Dependency verification still fails.
echo   Please run the following command manually to see the full error:
echo     "!VPY!" -I -m pip install --ignore-installed --force-reinstall -r requirements.txt -i "!USED_INDEX!"
echo   If pip reports a network problem, rerun this file with another source.
pause
exit /b 1

:verify_deps
"!VPY!" -I -c "import PySide6; from PySide6 import QtCore, QtWidgets; import shiboken6"
exit /b %ERRORLEVEL%

:verify_ok
echo   Installed dependencies:
"!VPY!" -I -c "import PySide6; from PySide6 import QtCore, QtWidgets; import shiboken6; print('     PySide6-Essentials : ' + PySide6.__version__); print('     shiboken6          : ' + shiboken6.__version__)"

REM ============================================================
REM [4] Build the local exe launcher and runtime
REM ============================================================
echo.
echo [4/4] Building PetPal.exe, uninstall.exe and the runtime ...

if exist "tools\build.py" goto :has_build
echo   [Error] tools\build.py is missing, cannot build the launcher.
echo   Please make sure the project folder is complete and try again.
pause
exit /b 1
:has_build

"!VPY!" -I -B "tools\build.py" --root "!CD!"
if not errorlevel 1 goto :build_ok
echo.
echo   [Error] Failed to build the launcher.
echo   Possible causes: missing .NET Framework 4.x, PetPal is still running,
echo   or the install directory permissions are restricted.
echo   Exit PetPal from the tray first, then double-click this file again.
echo   Temporary workaround: .venv\Scripts\python.exe main.py
pause
exit /b 1
:build_ok

if exist "PetPal.exe" goto :build_done
echo   [Error] PetPal.exe was not created.
pause
exit /b 1
:build_done

echo.
echo ============================================================
echo   Installation complete
echo.
echo   Start the app:
echo       double-click PetPal.exe
echo       or: .venv\Scripts\python.exe main.py
echo.
if "!MC!"=="7" goto :show_done
echo   The package source has been saved to .venv\pip.ini; pip in this
echo   virtual environment now defaults to: !INDEX_NAME!
:show_done
echo ============================================================
echo.
pause
endlocal
exit /b 0

REM ============================================================
REM Subroutines: [1] interpreter collection
REM ============================================================
:add_python
REM Arg 1: full path to python.exe. Filter invalid entries, dedupe, record version.
set "P=%~1"
if not defined P goto :eof
if not exist "!P!" goto :eof
if not "!P:WindowsApps=!"=="!P!" goto :eof
if not "!P:msys=!"=="!P!" goto :eof
if not "!P:mingw=!"=="!P!" goto :eof
if not "!P:\venv\=!"=="!P!" goto :eof
if not "!P:\.venv\=!"=="!P!" goto :eof
if /i not "!P:~-10!"=="python.exe" if /i not "!P:~-11!"=="python3.exe" goto :eof
for /f "usebackq tokens=1,* delims=|" %%x in ("%PYLIST%") do if /i "%%~y"=="!P!" goto :eof
"!P!" -c "import sys;print(str(sys.version_info[0])+chr(46)+str(sys.version_info[1]))" > "%PYVER%" 2>nul
if errorlevel 1 goto :eof
set "V="
for /f "usebackq delims=" %%v in ("%PYVER%") do if not defined V set "V=%%v"
if not defined V goto :eof
>> "%PYLIST%" echo !V!^|"!P!"
goto :eof

:pick_py_launcher
REM Arg 1: a path returned by "where py". Skip the Microsoft Store alias.
if defined PYPATH goto :eof
set "CAND=%~1"
if not defined CAND goto :eof
if not "!CAND:WindowsApps=!"=="!CAND!" goto :eof
set "PYPATH=!CAND!"
goto :eof

:add_py_launcher_line
REM Arg 1: one "py -0p" output line. Extract the X:\...\python.exe path.
set "L=%~1"
if not defined L goto :eof
:pyline_scan
if not defined L goto :eof
if "!L:~1,2!"==":\" goto :pyline_found
set "L=!L:~1!"
goto :pyline_scan
:pyline_found
call :add_python "!L!"
goto :eof
