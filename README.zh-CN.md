# hexa / 赫克萨

**简单、轻量、完全离线的 Windows 与 Android 密码本。**

[English](README.md) · 简体中文 · [日本語](README.ja.md)

[Website](https://hexa.microapp.store/zh-CN/) · [Download](https://hexa.microapp.store/zh-CN/download/) · [Changelog](https://hexa.microapp.store/zh-CN/changelog/)

Hexa 将密码保存在自己的设备上。无需账号，没有服务器、云同步、遥测或在线更新。Windows 使用 Rust / GPUI Kit，Android 使用 Kotlin / Jetpack Compose，两端共用 Rust 加密与存储核心。应用和构建流程不依赖 JavaScript、WebView 或 Node.js。

![Hexa Windows](docs/assets/windows-zh-CN.png)

Windows 客户端；截图中的记录均为虚构演示数据。

## 设计理念：安全、小巧、简洁

- **安全：舍弃联网功能。** 不提供账户注册、在线登录、在线升级或更新检查、云同步、遥测和网络传输。跨设备迁移仅支持导出加密 `.pvault` 文件，通过 USB 或移动存储离线复制，再在另一台设备导入。导入需确认后替换目标密码库，不合并记录。
- **小巧：坚持原生开发。** Windows 使用 Rust / GPUI Kit，Android 使用 Kotlin / Jetpack Compose，并共享 Rust 核心。应用不使用 Web 界面、WebView、JavaScript 引擎或 Node.js 运行时。以减少内存、CPU 开销和运行时依赖为目标。
- **简洁：只专注密码维护。** 记录的新增、编辑、删除、查找与复制，以及锁定和加密备份，都围绕维护、保护密码展开。不加入无关功能和花哨装饰；新功能应让日常密码维护更容易或更安全，而不是把 Hexa 扩展成通用平台。

完全离线的边界针对安装后的应用。官网用于提供介绍和下载；获取源码依赖或新版安装包是应用之外的独立手动操作。

## 功能

- 主密码解锁；不需要注册，也没有找回密码服务。
- 密码记录的新增、编辑、删除、搜索和收藏，支持用户名、网址与备注。
- 密码遮罩、限时显示，以及带敏感标记和尽力定时清理的剪贴板复制。
- 手动与空闲自动锁定；Windows 锁屏/休眠处理，Android 进入后台时锁定。
- 可选 Android 九宫格手势解锁，结合 Android Keystore 和持久失败次数限制。
- Windows 与 Android 的 `.pvault` 加密文件可双向导入导出。
- 英文、简体中文、日文界面，支持保存语言设置。

云同步和网络传输属于明确舍弃的功能。浏览器集成与系统自动填充服务不在当前范围内。

## 平台与使用

| 客户端 | 系统要求 | 原生界面 |
| --- | --- | --- |
| Windows | Windows 11 x64，支持 Direct3D 11 的显卡及驱动 | Rust / GPUI Kit |
| Android | Android 10 / API 29 以上，arm64 或 x86_64 | Kotlin / Compose |

仓库不包含 Linux 或 macOS 桌面客户端。加密核心与语言目录测试可以独立运行。

从维护者发布的 Release 安装 Windows EXE 或已签名 Android APK。源码仓库不包含二进制或签名密钥；CI 产物用于开发，未签名 APK 不能直接作为正式安装包。

首次使用设置至少 12 个字符的主密码。在 **设置 → 语言** 中选择 English、简体中文、日本語或跟随系统，锁定页也有语言入口。不支持的系统语言回退为英文；系统文件选择器跟随操作系统。

解锁首页只保留主密码输入与解锁操作。右上角可切换语言；通过 **更多 → 从备份恢复** 导入本地加密文件。密码规则与无法找回的提示仅在首次创建时出现。

Windows 快捷键：`Ctrl+N` 新增，`Ctrl+S` 保存，`Ctrl+L` 锁定，`Esc` 返回。默认空闲 5 分钟锁定，超时时长设置在本次启动期间有效。

### 手势解锁

用主密码进入后，在 **设置 → 开启手势解锁** 验证当前主密码，并两次绘制相同手势，至少连接 6 个不同的点。随时可以切回主密码。连续失败 5 次后停用，计数在进程重启后保留；在手势尚未停用时，成功使用主密码可以重置次数。

手势是本机的可选快捷方式，比长主密码容易猜中。凭据经 Rust 加密后，再由 Android Keystore 加密，不进入备份。关闭手势、修改主密码或恢复密码本会撤销快捷凭据。次数限制由应用执行，不是硬件级认证保证。

### 备份与跨端迁移

1. 在来源设备将 `.pvault` 导出到本地存储。
2. 用 USB 或可移动存储介质复制文件。
3. 在目标设备输入**导出时的主密码**验证文件。
4. 再次确认整体替换。导入不会自动合并记录。

修改当前主密码不会改变历史备份。主密码忘记后可能无法恢复，请妥善保管主密码和本地加密备份，并避开云盘同步目录。

### 数据与升级

- Windows：`%LOCALAPPDATA%\Hexa\personal.pvault`。语言设置单独保存在旁边的 `ui-language` 文件中。
- Android：应用私有目录，卸载会删除数据和本机手势凭据，卸载前请导出备份。
- Windows 安装版只为当前用户安装，可创建开始菜单和桌面入口；卸载保留密码本目录。

Windows 安装器 ID 为 `Hexa.PersonalVault`，Android 包名为 `cn.enilu.hexa`。此前使用其他标识安装的版本属于独立应用：请先从旧版导出加密 `.pvault` 备份，再在 Hexa 中导入，核对记录后再自行移除旧版。手势凭据不能跨应用迁移，导入后需重新启用手势解锁。新版不会自动移动或删除现有数据。切换语言不改变记录内容或加密方式。

## 源码构建

目前构建脚本在 Windows / PowerShell 7 上验证。开发机首次下载依赖需要网络，生成的应用运行完全离线。保留 `Cargo.lock` 和 Gradle wrapper。

工具要求：Rust 1.100.1 / MSVC（工具链文件已固定）、Visual Studio C++ Build Tools、Windows SDK、Python 3.11+；Android 另需 JDK 17、SDK Platform 35、Build Tools 35.0.0、NDK 27.1.12297006；Windows 安装包需 Inno Setup 6。Pillow 仅用于重新生成已提交的图标。

```powershell
./scripts/Build-Windows.ps1
./scripts/Build-Installer.ps1 -SkipAppBuild
# 默认生成 Debug APK，同时生成 JNI/绑定并运行检查
./scripts/Build-Android.ps1
# 未提供签名环境变量时生成未签名 Release
./scripts/Build-Android.ps1 -Release
```

产物位于忽略的 `dist/` 目录；支持 `CARGO_TARGET_DIR`。SDK 可通过 `ANDROID_HOME` 或 `-SdkRoot` 指定。签名与审计见 [发布说明](docs/RELEASING.md)。私人密钥、SDK 路径、缓存、历史原型、测试报告和发行二进制不进入源码仓库。

## 开发与测试

```powershell
python scripts/generate_locales.py --check
python scripts/check_project.py
cargo fmt --all -- --check
cargo test --locked -p vault-core -p hexa-i18n
# Windows
cargo test --locked -p hexa --release --features ui-review
# 先用构建脚本生成 Android 原生库和绑定
./apps/android/gradlew.bat -p ./apps/android :app:testDebugUnitTest :app:lintDebug :app:lintRelease
```

翻译文件在 `locales/`。编辑三份 JSON 后运行 `python scripts/generate_locales.py`，生成器会检查键与占位符，并生成 Rust 表和 Android 资源。测试只能使用[公开虚构样例](tests/fixtures/README.md)。

GitHub CI 配置包含语言/项目检查、Rust 核心测试、Windows 构建及未签名 Android Release 构建与 lint；不配置发布密钥，不自动发布。CI 通过不代表独立安全审计或完整真机验收。

目录说明及完整用法参见[英文 README](README.md)，设计见[架构](docs/ARCHITECTURE.md)与[文件格式](docs/format-v1.md)。

## 安全、贡献与许可

文件格式使用 Argon2id 和 XChaCha20-Poly1305，对元数据认证并限制解析成本。目前未做独立安全审计。Root、管理员、恶意输入法或进程内存读取等威胁超出应用保护范围；剪贴板清理和防截图依赖系统，无法阻止特权软件。应用不能控制系统或其他软件的联网与云同步。

贡献请阅读 [CONTRIBUTING.md](CONTRIBUTING.md)，漏洞请遵循 [SECURITY.md](SECURITY.md) 私下报告。Hexa 原创代码采用 [MIT](LICENSE) 许可，依赖保留各自许可，见[第三方声明](THIRD_PARTY_NOTICES.md)。
