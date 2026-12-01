# PetPal v0.0.0

面向 Windows 10 及以上的托盘应用：密码隐私屏 + 可选桌面宠物。

A Windows 10+ tray application with a password-protected privacy screen and an optional desktop pet.

本目录为**未安装源码**：不含虚拟环境、配置、缓存、exe 或分发压缩包。
This directory is **uninstalled source**: it contains no virtual environment, configuration, cache, executables, or distribution archive.

---

## 中文文档

### 快速开始

双击根目录 `first_run.bat`，按提示完成四步安装：

1. **[1] 选择 Python**：脚本扫描注册表、`py` 启动器与 PATH，列出本机所有 Python 及版本，输入编号选择；随后校验是否为官方 64 位 CPython 3.10–3.14 标准版，不兼容可重新选择。未检测到 Python 时给出下载地址并退出。
2. **[2] 创建虚拟环境**：创建 `.venv`；已存在时可保留或删除重建。随后用中完整性的基础 Python 校准 `.venv` 内 `python.exe` 与 `pythonw.exe` 的完整性标记——安装目录若带低完整性标记，解释器会继承该标记，导致后续构建进程无法配置桌面托盘。校准失败会提示从资源管理器双击运行，不请求管理员权限。
3. **[3] 安装依赖**：先选择安装源；若当前 `.venv` 已可导入 PySide6 则直接跳过。否则升级 pip，按根目录 `requirements.txt` 安装，并列出已安装包及版本。安装命令带 `--ignore-installed`，确保包真正装入当前虚拟环境。安装后实际导入 PySide6/QtCore/QtWidgets/shiboken6 校验；失败时打印诊断信息并针对选定源强制重装一次。
4. **[4] 生成启动器**：调用 `tools/build.py` 本地编译生成 `PetPal.exe`、`uninstall.exe` 与 `.venv\Scripts\PetPal.exe` 运行时，需 Windows 自带 .NET Framework 4.x 编译器。

安装源选项：`1` 清华源（默认）、`2` 阿里云、`3` 腾讯云、`4` 中科大 USTC、`5` 官方 PyPI、`6` 自定义地址、`7` 依次尝试全部。直接回车使用清华源。选 `7` 按清华、阿里、腾讯、中科大、官方顺序自动切换；选定源写入 `.venv\pip.ini`。安装时强制开启 pip 进度条，逐个包显示下载进度、实时速度和预计剩余时间。

完成后双击 `PetPal.exe`，右键通知区 PetPal 图标打开设置。Windows 可能将新图标放入“隐藏的图标”区域。再次双击 `PetPal.exe` 会打开已有实例的设置；隐私屏开启时转为解锁入口。在托盘菜单或设置的“隐私屏”页面选择“开启隐私屏”，首次开启时自定义密码。需要桌宠时，打开“设置 → 桌面宠物”，勾选“启用桌面宠物”并应用。

### 功能

- **桌宠**：小猫、小狗、小牛、小兔；自主走动、进食、玩球、睡觉、拖动、尺寸与换装；托盘菜单可临时隐藏或重新显示。
- **隐私屏**：纯色或 `photos/` 内的图片，多显示器覆盖；图片模式先显示不透明遮罩，后台加载完成后切换。导入图片复制到本地图片库。
- **设置**：桌面宠物、隐私屏两个页面，圆角窗口，深色、浅色、薄荷、海洋主题。
- **密码**：无默认密码，保存随机盐与 PBKDF2-SHA256 哈希；修改密码需验证旧密码。

隐私屏为普通桌面遮罩，不能代替 Windows 系统锁屏。

### 环境与兼容性

要求官方 64 位 CPython 3.10–3.14 标准版。安装只使用本目录 `.venv`，不修改系统 PATH、系统 Python 或系统 pip 配置。将整个文件夹复制到另一台装有兼容 Python 的电脑后，重新运行 `first_run.bat` 即可；旧 `.venv` 中的绝对路径会被检测并在选择重建后更新。

Windows 下使用原生通知区接口并检查注册结果，消息循环启动后才注册；每三秒检查并重试，收到资源管理器重建通知后恢复图标。注册连续失败时自动打开设置并显示提示，日志写入 `cache/logs/petpal.log`。设置窗口提供“退出程序”，退出仍遵守密码验证规则；右上角 × 仅关闭设置窗口。`first_run.bat` 不修改系统 PATH、权限设置或系统 pip 配置。

### 目录结构

| 目录 | 用途 |
| --- | --- |
| `core/` | 应用调度、配置、密码 |
| `widgets/` | 桌宠、托盘、隐私屏、设置及主题 |
| `assets/` | 软件图标、四种宠物动画 |
| `photos/` | 隐私屏图片 |
| `tools/` | 启动器/卸载器源码、构建脚本及旧版安装校验脚本（第 4 步调用 `build.py`） |
| `tests/` | 功能与安装回归检查 |
| `docs/` | 详细中文使用说明 |

未安装时根目录只有 `first_run.bat`、`requirements.txt`、`main.py`（以及本 `README.md`）。运行 `first_run.bat` 后生成 `.venv/`、`PetPal.exe`、`uninstall.exe`；使用软件后生成 `cache/` 和 `config/`。启动链为 `PetPal.exe → .venv/Scripts/PetPal.exe → main.py`，启动项小于 1 MB，不是单文件打包，不显示控制台。

### 卸载

从托盘或设置选择“退出程序”，然后双击 `uninstall.exe`。卸载器会等待本目录进程退出，并短暂重试删除被占用文件；移除本目录环境、缓存、配置和两个 exe，保留源码及图片。`uninstall.exe --keep-user-data` 可保留配置。若旧卸载器报告 Windows 低完整性权限问题，从资源管理器运行 `first_run.bat` 修复后再卸载。已安装目录移动位置后请重新安装。

### 验证

`first_run.bat` 只负责环境安装与启动器生成，不自动执行回归检查。完整回归流程保留在 `tools/install.py`（由 `tools/setup.ps1` 驱动），包含桌宠启用与重启恢复、隐私屏后台加载与密码验证、低完整性文件替换、GUI 启动器编译、慢校验进程退出码传递等；`tools/runtime_probe.py` 通过实际启动器记录解释器映像、虚拟环境、进程完整性级别与托盘注册结果。原生检查在低完整性自动化会话中明确跳过。

---

## English Documentation

### Quick Start

Double-click `first_run.bat` in the project root and follow the four-step installation:

1. **[1] Choose Python**: The script scans the registry, the `py` launcher, and `PATH`, lists all installed Python interpreters with versions, and asks you to pick one by number. It then verifies an official 64-bit CPython 3.10–3.14 standard build; incompatible picks can be retried. If no Python is found, download links are shown and the script exits.
2. **[2] Create the virtual environment**: Creates `.venv`; an existing one can be kept or rebuilt. A medium-integrity base Python then normalizes the integrity label of `.venv\Scripts\python.exe` and `pythonw.exe` — if the install directory carries a low-integrity label, the interpreters inherit it and the later build process cannot register a desktop tray icon. On failure the script asks you to launch from File Explorer; it never requests administrator rights.
3. **[3] Install dependencies**: Choose a package source first. If PySide6 is already importable in `.venv`, installation is skipped. Otherwise pip is upgraded and `requirements.txt` in the project root is installed, followed by a list of installed packages and versions. The install uses `--ignore-installed` so packages are really written into this venv instead of being treated as satisfied by an external Python. The script then imports PySide6/QtCore/QtWidgets/shiboken6 to verify; on failure it prints diagnostics and force-reinstalls once from the selected source.
4. **[4] Build launchers**: Calls `tools/build.py` to compile `PetPal.exe`, `uninstall.exe`, and the `.venv\Scripts\PetPal.exe` runtime locally. Requires the Windows built-in .NET Framework 4.x compiler.

Package sources: `1` Tsinghua (default), `2` Aliyun, `3` Tencent Cloud, `4` USTC, `5` official PyPI, `6` custom URL, `7` try all in order. Press Enter for Tsinghua. Option `7` falls back Tsinghua → Aliyun → Tencent → USTC → PyPI; the chosen source is saved to `.venv\pip.ini`. The pip progress bar is forced on, showing per-package download progress, speed, and ETA.

After installation, double-click `PetPal.exe` and right-click the PetPal tray icon to open Settings. Windows may place a new icon in the "hidden icons" area. A second double-click opens the existing instance's settings, or the unlock prompt when the privacy screen is active. Use the tray menu or "Settings → Privacy Screen" to turn it on and set a password on first use. For the desktop pet, open "Settings → Desktop Pet", check "Enable desktop pet", and apply.

### Features

- **Desktop pet**: cat, dog, calf, and rabbit; autonomous walking, eating, ball play, sleeping, dragging, resizing, and costumes; the tray menu can temporarily hide or show the pet.
- **Privacy screen**: solid color or images from `photos/`, covering multiple monitors; image mode first shows an opaque mask, then switches once the image loads in the background. Imported images are copied to a local library.
- **Settings**: two pages (Desktop Pet and Privacy Screen), rounded windows, and Dark, Light, Mint, and Ocean themes.
- **Password**: no default password; stores a random salt and PBKDF2-SHA256 hash; changing the password requires the old one.

The privacy screen is a regular desktop overlay and is not a replacement for the Windows lock screen.

### Environment and Compatibility

Requires an official 64-bit CPython 3.10–3.14 standard build. Installation only uses the local `.venv` and never modifies the system `PATH`, system Python, or system pip configuration. Copy the whole folder to another computer with a compatible Python and run `first_run.bat` again; stale absolute paths in an old `.venv` are detected and updated after you choose to rebuild it.

On Windows the native notification-area API is used and registration is verified only after the message loop starts; it retries every three seconds and restores the icon after an Explorer restart. Repeated registration failures automatically open Settings with a notice; logs go to `cache/logs/petpal.log`. Settings provides "Exit Program", which still obeys password verification; the window's × only closes Settings. `first_run.bat` never changes system `PATH`, permission settings, or system pip configuration.

### Directory Layout

| Path | Purpose |
| --- | --- |
| `core/` | App dispatch, configuration, password |
| `widgets/` | Desktop pet, tray, privacy screen, settings, themes |
| `assets/` | App icon and four pet animations |
| `photos/` | Privacy-screen images |
| `tools/` | Launcher/uninstaller sources, build scripts, legacy install and verification scripts (`build.py` is used in step 4) |
| `tests/` | Functional and installation regression checks |
| `docs/` | Detailed Chinese usage guide |

Before installation the root contains only `first_run.bat`, `requirements.txt`, `main.py`, and this `README.md`. Running `first_run.bat` generates `.venv/`, `PetPal.exe`, and `uninstall.exe`; using the app generates `cache/` and `config/`. The launch chain is `PetPal.exe → .venv/Scripts/PetPal.exe → main.py`; the launcher is under 1 MB, is not a single-file bundle, and shows no console.

### Uninstall

Choose "Exit Program" from the tray or Settings, then double-click `uninstall.exe`. The uninstaller waits for processes in this directory to exit, briefly retries locked files, and removes the local environment, cache, configuration, and both executables while keeping source files and images. Run `uninstall.exe --keep-user-data` to keep the configuration. If an old uninstaller reports a Windows low-integrity permission issue, run `first_run.bat` from File Explorer to repair it first, then uninstall. Reinstall after moving an installed directory.

### Verification

`first_run.bat` only prepares the environment and builds the launchers; it does not run the regression checks automatically. The full suite lives in `tools/install.py` (driven by `tools/setup.ps1`) and covers pet enablement and restart recovery, background image loading and password verification, low-integrity file replacement, GUI launcher compilation, and exit-code propagation from slow verification processes. `tools/runtime_probe.py` records the interpreter image, virtual environment, process integrity level, and tray registration result through the real launcher. Native checks are explicitly skipped in low-integrity automation sessions.
