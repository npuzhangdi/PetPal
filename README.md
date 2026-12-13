# PetPal

PetPal 是面向 Windows 10 及以上（x64）的便携式托盘应用，提供密码隐私屏和可选桌面宠物。Rust 版 v0.1.1 可直接运行，无需安装 Python、Rust、Qt 或 Visual C++ 运行库。

## 使用

双击 `PetPal.exe`，在通知区右键单击 PetPal 图标打开设置。找不到图标时，可以展开隐藏图标，或再次双击程序。隐私屏开启时，再次双击会显示解锁面板。关闭设置窗口后，程序仍在通知区运行。

分享给其他人时，把 `PetPal.exe`、`photos/` 和 `assets/` 放在同一个可写目录，再由对方双击程序。`cache/` 会自动生成。`config/` 保存本人的设置和密码校验记录，适合自己迁移时使用。

## 功能

- 在“隐私屏”页面选择纯色或图片背景，再点击“应用”或“保存并关闭”。纯色遮罩即时覆盖所有显示器，图片在后台载入后按显示器比例居中裁切。导入的 PNG、JPG、JPEG、BMP 或 WebP 图片会复制到 `photos/`。WebP 读取由 Windows 图片解码器提供。
- 首次开启时设置 4–128 个字符的密码，此后开启和关闭均需验证。点击屏幕或按键会显示解锁面板，Esc 或“取消”可收起面板。修改密码需验证旧密码。可在设置中开启普通退出时的密码保护，隐私屏开启时退出始终需要密码。
- 在“桌面宠物”页面启用小猫、小狗、小牛或小兔。可拖动桌宠，或从右键菜单更换动物、触发动作和切换穿搭。关闭自主走动后，喂饭、玩球和睡觉仍可使用。开启隐私屏时桌宠暂时隐藏，解锁后恢复。
- 设置提供深色、浅色、薄荷和海洋主题。应用运行后会按需生成 `cache/`，其中 `cache/logs/petpal.log` 记录启动和通知区恢复信息。

隐私屏是桌面遮罩，系统级锁定请使用 Windows 锁屏。

## 更新

设置底部的“检查更新”会直接在默认浏览器中打开 [GitHub 发布页](https://github.com/npuzhangdi/PetPal/releases)，可在页面上查看版本说明并手动下载。程序不再自动下载或替换文件，设置和图片始终留在原目录。

## 关于 Windows 安全提示

PetPal 是个人开源项目，未购买代码签名证书，首次运行时 Windows 可能弹出“Windows 已保护你的电脑”的 SmartScreen 提示。这是正常现象，请点击“更多信息”，再选择“仍要运行”。应用本身不联网上传任何数据。

## 源码构建与发布

开发环境需要 Rust MSVC x64 工具链和 Windows SDK。建议在 Developer PowerShell 运行：

```powershell
.\src\build_portable.ps1
```

资源编译器可通过 `PETPAL_RC` 指向 Windows SDK 的 `rc.exe`，也支持 PATH 中的 `windres.exe`。已经缓存依赖的环境可使用 `-Offline`。

| 输出 | 用途 |
| --- | --- |
| `src/target/portable/PetPal-windows-x64.zip` | 完整便携包，含程序、图标、桌宠和背景图片 |
| `PetPal_Setup.exe` | NSIS 安装包，安装到 `%LOCALAPPDATA%\PetPal` |

发布时更新 `src/Cargo.toml` 中的版本并同步 `src/Cargo.lock`，运行 `.\src\build_portable.ps1` 生成便携包，并用 `makensis PetPal.nsi` 生成安装包，然后创建同版本的 GitHub 正式 Release，上传这些文件并设为最新发布。

## English

PetPal is a portable Windows x64 tray app with a password-protected privacy screen and optional desktop pets. Extract the ZIP and run `PetPal.exe` alongside `photos/` and `assets/`. Right-click the tray icon to open Settings. **检查更新** opens the GitHub Releases page in your browser for manual download. The app is not code-signed, so Windows SmartScreen may show a warning on first run — choose "More info" then "Run anyway". Existing settings and passwords are compatible with the Rust version.
