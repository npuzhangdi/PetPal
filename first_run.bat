@echo off
chcp 65001 >nul
setlocal EnableExtensions EnableDelayedExpansion
cd /d "%~dp0"
title PetPal 首次运行环境安装
color 0F
set "PYTHONUTF8=1"
set "PYTHONDONTWRITEBYTECODE=1"
set "PYTHONUNBUFFERED=1"

echo ============================================================
echo   PetPal v0.0.0  首次运行环境安装
echo   步骤: [1] 选择 Python  [2] 创建虚拟环境  [3] 安装依赖  [4] 生成启动器
echo ============================================================
echo.

REM ============================================================
REM [1] 检测本机已安装的 Python
REM ============================================================
echo [1/4] 正在检测本机 Python 环境...
echo.

set "PYLIST=%TEMP%\petpal_python_list.txt"
if exist "%PYLIST%" del /q "%PYLIST%" >nul 2>nul

powershell -NoProfile -ExecutionPolicy Bypass -Command "$list=@(); foreach($k in @('HKLM:\SOFTWARE\Python\PythonCore\*\InstallPath','HKLM:\SOFTWARE\WOW6432Node\Python\PythonCore\*\InstallPath','HKCU:\SOFTWARE\Python\PythonCore\*\InstallPath')){ foreach($i in (Get-Item -Path $k -ErrorAction SilentlyContinue)){ $e=(Get-ItemProperty -Path $i.PSPath -ErrorAction SilentlyContinue).ExecutablePath; if(-not $e){ $e=Join-Path $i.PSPath 'python.exe' }; if(Test-Path $e){ $list+=$e } } }; if(Get-Command py -ErrorAction SilentlyContinue){ foreach($l in (& py -0p 2>$null)){ if($l -match '([A-Za-z]:\\.*python\.exe)'){ $list+=$matches[1] } } }; foreach($n in @('python','python3')){ $g=Get-Command $n -ErrorAction SilentlyContinue; if($g){ $src=$g.Source; if($n -eq 'python3' -and (Test-Path (Join-Path (Split-Path $src) 'python.exe'))){ continue }; $list+=$src } }; $seen=@{}; foreach($e in $list){ if(-not (Test-Path $e)){ continue }; if($e -like '*\WindowsApps\*'){ continue }; if($e -match 'msys|mingw'){ continue }; if($e -like '*\venv\Scripts\python.exe'){ continue }; if($e -like '*\.venv\Scripts\python.exe'){ continue }; $full=(Resolve-Path $e).Path; if($seen.ContainsKey($full)){ continue }; $seen[$full]=1; try { $v = & $full -c 'import sys;print(str(sys.version_info[0])+chr(46)+str(sys.version_info[1])+chr(46)+str(sys.version_info[2]))' 2>$null } catch { continue }; if($v){ $v + '|' + $full } }" < nul > "%PYLIST%" 2>nul

set /a PN=0
for /f "usebackq tokens=1,* delims=|" %%a in ("%PYLIST%") do (
    set /a PN+=1
    echo    [!PN!] Python %%a  -  %%b
)

if not !PN!==0 goto :have_python
echo.
echo   [未检测到 Python]
echo.
echo   请先安装官方 64 位 CPython 3.10 - 3.14，安装时勾选
echo   Add python.exe to PATH 选项。
echo.
echo   官方下载地址:  https://www.python.org/downloads/windows/
echo   国内镜像目录:  https://mirrors.tuna.tsinghua.edu.cn/python/
echo.
echo   安装完成后重新双击本文件 first_run.bat。
echo.
pause
exit /b 1
:have_python

:pick_python
echo.
set "SEL="
set /p "SEL=请选择要使用的 Python 编号 [1-!PN!] (直接回车 = 1): "
for /f "tokens=* delims= " %%x in ("!SEL!") do set "SEL=%%x"
if "!SEL!"=="" set "SEL=1"
set "PY="
set "PV="
set /a IX=0
for /f "usebackq tokens=1,* delims=|" %%a in ("%PYLIST%") do (
    set /a IX+=1
    if "!IX!"=="!SEL!" (
        set "PV=%%a"
        set "PY=%%b"
    )
)
if defined PY goto :python_selected
echo   编号无效，请重新输入。
goto :pick_python
:python_selected
echo.
echo   已选择: Python !PV!
echo   路径  : !PY!
"!PY!" -V
if not errorlevel 1 goto :python_runs
echo   [错误] 该 Python 无法运行，请换一个编号重试。
goto :pick_python
:python_runs
"!PY!" -I -c "import sys,struct;v=sys.version_info;raise SystemExit(0 if sys.implementation.name=='cpython' and v.major==3 and v.minor in (10,11,12,13,14) and struct.calcsize('P')==8 else 1)"
if not errorlevel 1 goto :python_compatible
echo   [错误] PetPal 需要官方 64 位 CPython 3.10 - 3.14 标准版。
echo   请换一个编号，或前往 python.org 安装兼容版本。
goto :pick_python
:python_compatible
if exist "%PYLIST%" del /q "%PYLIST%" >nul 2>nul

REM ============================================================
REM [2] 创建虚拟环境
REM ============================================================
echo.
echo [2/4] 准备虚拟环境 .venv ...
if not exist ".venv\Scripts\python.exe" goto :create_venv
echo   检测到已存在虚拟环境: !CD!\.venv
set "RE="
set /p "RE=是否删除并重建 [y/N] (回车 = 保留现有): "
if /i "!RE!"=="y" goto :rebuild_venv
goto :venv_ready
:rebuild_venv
echo   正在删除旧虚拟环境...
rmdir /s /q ".venv"
:create_venv
echo   正在创建虚拟环境...
"!PY!" -m venv ".venv"
if not errorlevel 1 goto :venv_check
echo.
echo   [错误] 创建虚拟环境失败。
echo   可能原因: 该 Python 缺少 venv 模块，或安装目录无写入权限。
echo   建议: 换一个 Python 版本，或以管理员身份重试。
pause
exit /b 1
:venv_check
if exist ".venv\Scripts\python.exe" goto :venv_ready
echo   [错误] 未找到 .venv\Scripts\python.exe。
pause
exit /b 1
:venv_ready
set "VPY=!CD!\.venv\Scripts\python.exe"
echo   虚拟环境就绪:
"!VPY!" -V

REM 需要用中完整性的基础 Python 校准 venv 解释器标记。
REM 目录若带低完整性标记，venv 内的 python.exe 会继承该标记，
REM 导致后续 build.py 进程被判定为低完整性而无法配置桌面托盘。
echo   正在校准虚拟环境解释器权限...
"!PY!" -I -B -c "import sys;sys.path.insert(0,'tools');from windows_integrity import prepare_desktop_executable,require_desktop_installer;from pathlib import Path;r=Path('.').resolve();require_desktop_installer();prepare_desktop_executable(r/'.venv/Scripts/python.exe',r);prepare_desktop_executable(r/'.venv/Scripts/pythonw.exe',r)"
if not errorlevel 1 goto :env_prepared
echo   [错误] 当前会话权限不足，无法校准虚拟环境解释器。
echo   请从资源管理器直接双击 first_run.bat 重新运行。
echo   不要从终端、IDE 或其他受限进程中启动。无需管理员权限。
pause
exit /b 1
:env_prepared
echo   解释器权限已校准。

REM ============================================================
REM [3] 选择安装源并安装依赖
REM ============================================================
echo.
echo [3/4] 选择 Python 包安装源
echo.
echo    [1] 清华大学 TUNA   https://pypi.tuna.tsinghua.edu.cn/simple
echo    [2] 阿里云          https://mirrors.aliyun.com/pypi/simple/
echo    [3] 腾讯云          https://mirrors.cloud.tencent.com/pypi/simple
echo    [4] 中科大 USTC     https://mirrors.ustc.edu.cn/pypi/simple
echo    [5] 官方 PyPI       https://pypi.org/simple
echo    [6] 自定义地址
echo    [7] 依次尝试全部源
echo.

:pick_mirror
set "MC="
set "INDEX="
set "INDEX_NAME="
set /p "MC=请选择安装源 [1-7] (直接回车 = 清华源): "
if "!MC!"=="" set "MC=1"
if "!MC!"=="1" goto :src_tsinghua
if "!MC!"=="2" goto :src_aliyun
if "!MC!"=="3" goto :src_tencent
if "!MC!"=="4" goto :src_ustc
if "!MC!"=="5" goto :src_pypi
if "!MC!"=="6" goto :src_custom
if "!MC!"=="7" goto :src_all
echo   输入无效，请重新选择。
goto :pick_mirror
:src_tsinghua
set "INDEX=https://pypi.tuna.tsinghua.edu.cn/simple"
set "INDEX_NAME=清华源"
goto :src_done
:src_aliyun
set "INDEX=https://mirrors.aliyun.com/pypi/simple/"
set "INDEX_NAME=阿里云"
goto :src_done
:src_tencent
set "INDEX=https://mirrors.cloud.tencent.com/pypi/simple"
set "INDEX_NAME=腾讯云"
goto :src_done
:src_ustc
set "INDEX=https://mirrors.ustc.edu.cn/pypi/simple"
set "INDEX_NAME=中科大"
goto :src_done
:src_pypi
set "INDEX=https://pypi.org/simple"
set "INDEX_NAME=官方 PyPI"
goto :src_done
:src_custom
set /p "INDEX=请输入安装源地址: "
set "INDEX_NAME=自定义源"
goto :src_done
:src_all
set "INDEX_NAME=依次尝试全部"
goto :src_done
:src_done
if defined INDEX goto :src_valid
if "!MC!"=="7" goto :src_valid
echo   输入无效，请重新选择。
goto :pick_mirror
:src_valid
echo.
echo   使用安装源: !INDEX_NAME!
if defined INDEX echo   地址: !INDEX!
echo.

if exist "requirements.txt" goto :has_requirements
echo   [错误] 未找到 requirements.txt，无法安装依赖。
pause
exit /b 1
:has_requirements

"!VPY!" -I -c "import PySide6; from PySide6 import QtCore; import shiboken6" >nul 2>nul
if errorlevel 1 goto :need_install
echo   依赖已存在于当前虚拟环境，跳过安装。
goto :install_done
:need_install

set "UPGRADE_INDEX=!INDEX!"
if not "!MC!"=="7" goto :upgrade_pip
set "UPGRADE_INDEX=https://pypi.tuna.tsinghua.edu.cn/simple"
:upgrade_pip
echo   正在升级 pip ...
"!VPY!" -I -m pip install --upgrade pip -i "!UPGRADE_INDEX!" --timeout 60 --disable-pip-version-check
if errorlevel 1 echo   [提示] pip 升级失败（可忽略），继续安装依赖...

echo.
echo   正在安装项目依赖，首次安装需要几分钟，请耐心等待...
echo   下载进度、实时速度和预计剩余时间会在下方显示。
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
echo   尝试源: %~1
set "USED_INDEX=%~1"
"!VPY!" -I -m pip install --ignore-installed -r "requirements.txt" -i "%~1" --timeout 60 --retries 1 --disable-pip-version-check --progress-bar on
exit /b %ERRORLEVEL%

:install_failed
echo.
echo   [错误] 依赖安装失败。
echo   建议: 换一个安装源重试【重新运行本文件】，或检查网络与代理设置。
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
echo   正在校验依赖...
call :verify_deps
if not errorlevel 1 goto :verify_ok

echo.
echo   [警告] 依赖未进入当前虚拟环境，正在强制重装...
echo   诊断信息:
"!VPY!" -I -c "import sys,importlib.util;print('     executable: '+sys.executable);print('     prefix    : '+sys.prefix);print('     PySide6   : '+str(importlib.util.find_spec('PySide6')))"
echo   强制重装: --ignore-installed
if defined USED_INDEX goto :repair_with_index
"!VPY!" -I -m pip install --ignore-installed -r "requirements.txt" --timeout 60 --retries 1 --disable-pip-version-check --progress-bar on
goto :repair_done
:repair_with_index
"!VPY!" -I -m pip install --ignore-installed -r "requirements.txt" -i "!USED_INDEX!" --timeout 60 --retries 1 --disable-pip-version-check --progress-bar on
:repair_done
call :verify_deps
if not errorlevel 1 goto :verify_ok

echo.
echo   [错误] 依赖校验仍然失败。
echo   请手动执行以下命令查看完整报错:
echo     "!VPY!" -I -m pip install --ignore-installed --force-reinstall -r requirements.txt -i "!USED_INDEX!"
echo   若提示网络问题，请重新运行本文件并换一个安装源。
pause
exit /b 1

:verify_deps
"!VPY!" -I -c "import PySide6; from PySide6 import QtCore, QtWidgets; import shiboken6"
exit /b %ERRORLEVEL%

:verify_ok
echo   已安装依赖:
"!VPY!" -I -c "import PySide6; from PySide6 import QtCore, QtWidgets; import shiboken6; print('     PySide6-Essentials : ' + PySide6.__version__); print('     shiboken6          : ' + shiboken6.__version__)"

REM ============================================================
REM [4] 生成本地 exe 启动器与运行时
REM ============================================================
echo.
echo [4/4] 正在生成 PetPal.exe、uninstall.exe 与运行时...

if exist "tools\build.py" goto :has_build
echo   [错误] 缺少 tools\build.py，无法生成启动器。
echo   请确认项目目录完整后重试。
pause
exit /b 1
:has_build

"!VPY!" -I -B "tools\build.py" --root "!CD!"
if not errorlevel 1 goto :build_ok
echo.
echo   [错误] 生成启动器失败。
echo   可能原因: 缺少 .NET Framework 4.x、PetPal 正在运行，或安装目录权限受限。
echo   请先从托盘退出 PetPal，再从资源管理器双击本文件重新运行。
echo   临时可通过命令启动: .venv\Scripts\python.exe main.py
pause
exit /b 1
:build_ok

if exist "PetPal.exe" goto :build_done
echo   [错误] 未生成 PetPal.exe。
pause
exit /b 1
:build_done

echo.
echo ============================================================
echo   安装完成
echo.
echo   启动软件:
echo       双击 PetPal.exe
echo       或: .venv\Scripts\python.exe main.py
echo.
if "!MC!"=="7" goto :show_done
echo   安装源已记录到 .venv\pip.ini，后续该虚拟环境的 pip
echo   默认使用: !INDEX_NAME!
:show_done
echo ============================================================
echo.
pause
endlocal
exit /b 0
