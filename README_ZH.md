# WindowCloak · 窗口隐身斗篷

把任意 Windows 窗口变成一张硫酸纸：半透明、置顶、鼠标穿透，照着参考图、公式或文档干活时不用来回切换窗口。

[![最新版本](https://img.shields.io/github/v/release/RainSnowYY/WindowCloak?label=%E6%9C%80%E6%96%B0%E7%89%88%E6%9C%AC)](https://github.com/RainSnowYY/WindowCloak/releases/latest)
![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6)
[![许可证: MIT](https://img.shields.io/badge/%E8%AE%B8%E5%8F%AF%E8%AF%81-MIT-blue.svg)](LICENSE)

[English](README.md)

## 安装

在 PowerShell 中执行：

```powershell
irm https://raw.githubusercontent.com/RainSnowYY/WindowCloak/main/install.ps1 | iex
```

脚本会下载最新版本，安装到 `%LOCALAPPDATA%\Programs\WindowCloak`，添加开始菜单快捷方式并启动托盘程序。再次运行同一条命令即可更新，已有的 `cloak.cfg` 会保留。

开机自启：

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/RainSnowYY/WindowCloak/main/install.ps1))) -Startup
```

卸载（默认保留设置，加上 `-Purge` 才会删除）：

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/RainSnowYY/WindowCloak/main/install.ps1))) -Uninstall
```

也可以直接 **[下载 WindowCloak.exe](https://github.com/RainSnowYY/WindowCloak/releases/latest/download/WindowCloak.exe)** 后运行。

> **零外部依赖 · ~160 KB 单文件 · 原生 Rust Win32 托盘小工具**  
> 给任意窗口披上一层可调透明度的半透明纱幕并开启鼠标穿透，像屏幕前叠了张硫酸纸；再配一枚干净不误触的侧键切窗，照着参考图、公式或文档干活再也不用反复来回切窗口。

## 演示

![WindowCloak 演示](assets/demo.gif)

> 按一下**后侧键**：压在 2 号工作表上的 3 号参考窗淡成 45% 半透明纱幕并鼠标穿透，键盘焦点自动交给下面的 2 号（琥珀描边 +「焦点」牌）——直接点穿它：点击落在 2 号上（计数 +1）、点进被它盖住的输入框照抄打字，文字隔着纱幕出现。`Alt + 滚轮` 把清晰度从 45% 调到 30%，再按一下还原实体；**前侧键**指哪切哪换焦点。

## 核心交互

| 操作 | 效果 |
| :--- | :--- |
| **鼠标前侧键**（可自定义） | 拦截应用原生“前进”，改为**极速一键切换窗口焦点**（原地连按在全部可见应用窗口间完整循环；主动悬停到非焦点窗口上按则直接切过去，零误触） |
| **鼠标后侧键**（可自定义） | 当前焦点窗口**置顶 + 半透明（默认 45%）+ 鼠标穿透**（带 ~80ms 轻薄纱过渡）；再按一下立刻还原实体并交回焦点 |
| **隐身时 `Alt + 滚轮`** | 实时微调画面清晰度（15%–95%），自动记住偏好；未隐身时不拦截滚轮 |
| **左键点击托盘图标** | 正在隐身时一键顺滑还原 |
| **右键托盘图标** | 一键还原、4 档清晰度预设、快捷键设置（侧键预设 + **自由自定义键盘组合键 / 鼠标侧键 / 中键**）、开关切窗、开机自启、安全退出 |

## 工程与体验细节

- **极致轻量**：纯 Rust 标准库 + 薄 Win32 FFI，零第三方 crate，单文件绿色免安装，常驻仅约 12–13 MB 内存，闲时零定时唤醒。
- **焦点交接干净、切窗零卡顿**：窗口隐身瞬间自动把键盘焦点移交给底下正常窗口；侧键切窗采用与 Windows `Alt+Tab` 同款的窗口筛选标准，自动跳过附属浮窗、不可激活浮层、0×0 隐形宿主窗、正在隐身的窗口、系统壳与 UWP 后台幽灵窗（`DWMWA_CLOAKED`），并走原生 `SwitchToThisWindow` 极速路径；拖拽或按着修饰键（Ctrl/Shift/Alt/Win）时自动放行，不与软件快捷键打架。
- **多层防翻车兜底**：
  - 自动保护桌面、任务栏、托盘弹窗不被误隐身；
  - 遇到管理员权限窗口会温和气泡提示并回滚，绝不进入假状态；
  - 正常退出、系统关机/注销、乃至极端 panic 都有无锁紧急恢复，保证窗口不会卡死在穿透状态；
  - 监听 `TaskbarCreated`，任务栏重启后自动补回托盘图标；
  - 单实例互斥锁，防止重复启动导致双钩子冲突。

## 下载

1. 打开 [Releases](https://github.com/RainSnowYY/WindowCloak/releases)，下载 `WindowCloak.exe`。
2. 运行后会出现一个托盘图标。
3. 选中一个窗口，按下鼠标后侧键。

由于文件没有代码签名，Windows 可能会弹出 SmartScreen 提示。选择 **更多信息**，再选择 **仍要运行**。

需要 Windows 10 或 11。无需账号。首次启动后即可离线使用。设置保存在 exe 同目录下的 `cloak.cfg` 中。

## 从源码构建

需要 Rust 工具链（Edition 2024，Windows 平台）：

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

编译产物位于 `target/release/WindowCloak.exe`，复制到任意目录双击即可运行（配置保存于同目录 `cloak.cfg`）。

## License

[MIT](LICENSE)

## 我做的其他 Windows 小工具

- [Taskbar Neon Cat](https://github.com/RainSnowYY/taskbar-neon-cat)：一只住在 Windows 任务栏上的紫色小像素猫，会随着本机编程助手的工作状态切换姿势。
- [TaskbarWeather](https://github.com/RainSnowYY/taskbar-weather)：Windows 任务栏上的四季小世界：雪人、樱花、雨天和秋天的落叶。
