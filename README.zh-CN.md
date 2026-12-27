<div align="center">
  <h1>打字记 (Dazi)</h1>
  <p>基于 <strong>Rust</strong> 与 <a href="https://github.com/DEEIX-AI/cpui"><strong>CPUI</strong></a> 实现的极简、静默、100% 本地零联网的每日键盘敲击统计工具。</p>
  <p>
    <a href="README.md">English</a> · <strong>简体中文</strong>
  </p>
  <p>
    <a href="https://github.com/fensu/dazi/actions/workflows/release.yml"><img src="https://github.com/fensu/dazi/actions/workflows/release.yml/badge.svg" alt="Build & Release"></a>
    <img src="https://img.shields.io/badge/联网请求-0%20连接-16a34a" alt="零联网">
    <img src="https://img.shields.io/badge/后台独占内存-2.2%20MB-2563eb" alt="内存 2.2 MB">
    <img src="https://img.shields.io/badge/多语言-中%20%7C%20英%20%7C%20日%20%7C%20韩-7c3aed" alt="多语言">
  </p>
</div>

<p align="center">
  <img src="docs/images/zh_overview_light.png" width="49%" alt="概览与年度热力图（浅色）">
  <img src="docs/images/zh_overview_dark.png" width="49%" alt="概览与年度热力图（深色）">
</p>

<p align="center">
  <img src="docs/images/zh_keyboard_dark.png" width="49%" alt="全键盘热力图与字母统计">
  <img src="docs/images/zh_shortcuts_light.png" width="49%" alt="快捷键与常用软件分布">
</p>

## 核心特性

打字记专为「默默记录你的时间」而生——**不依赖 GPU、不联网、后台静默常驻仅占 ~2.2 MB 独占内存**。

- **年度日历热力图**：GitHub 风格全年 53×7 热力图，内置 4 套配色（森林绿 / 深海蓝 / 暖琥珀 / 星云紫），悬停预览、点击任意日期即可联动查看当日小时分布。
- **24 小时活跃分布**：按每小时记录敲击次数与活跃分钟数，自动记录每日最早/最晚活跃时刻（如 `09:00 → 21:53`）以及峰值手速（键/分）。
- **全键盘热力图 & A–Z 字母统计**：75% ANSI 比例键帽热力图（对数归一化配色），附带 A–Z 字母频次图（支持顺序/频次切换）、Top 10 高频按键、按键分类占比与左右手负载均衡度。
- **快捷键、前景应用 & 游戏黑名单**：自动记录 `Ctrl+C` / `Cmd+C`、`Ctrl+V`、`Ctrl+Z`、`Ctrl+S`、`Alt+Tab` 等组合键；支持 **Windows 与 macOS** 前景应用统计（绝不记录窗口标题），并支持配置**忽略软件名单**防止玩游戏刷偏按键数据。
- **年度报告、CSV & 年度长图 PNG 导出**：月度敲击趋势、周一至周日作息习惯、最长连续打卡、手指移动距离与 A4 页数换算；支持导出年度 CSV 以及**一键导出 2x 高清年度长图 PNG**。
- **多设备零冲突同步目录**：可在设置中将同步目录选到 OneDrive / iCloud / Syncthing 文件夹，各设备按 `<年份>-<设备名>.json` 独立写入、启动自动合并汇总。
- **久打护腕轻提醒**：可选开启（默认关闭），连续高频打字达到设定时长后发送安静的原生系统通知提醒活动手腕。
- **内置 4 国语言（i18n）**：设置页一键实时切换 **简体中文 / English / 日本語 / 한국어**，主界面、图表月份星期与系统托盘菜单同步切换。
- **手动版本更新 & 关于与权益**：设置页内置「版本与更新」（手动点击才查询 GitHub Releases，支持一键下载当前系统对应安装包）与「关于与权益声明」（MIT License 开源许可与用户数据权益）。
- **静默托盘常驻 & 开机自启**：原生内嵌 `.ico`/`.icns` 图标，单实例运行，关闭窗口自动隐藏至托盘继续记录；任意界面按 **`Ctrl+Alt+K`** 随时呼出/隐藏；设置页一键开启开机静默自启（`--silent`）。

<p align="center">
  <img src="docs/images/zh_year_light.png" width="49%" alt="年度键盘报告">
  <img src="docs/images/zh_poster_dark.png" width="49%" alt="一键导出年度长图 PNG">
</p>

## 完全本地 · 0 后台联网承诺

- 平时**没有任何后台联网、统计埋点或自动静默检查更新**（仅当你在设置中手动点击「检查更新」时，才会调用系统 `curl` 查询一次 GitHub Releases）。
- 实测进程网络连接：**TCP 连接 = 0，UDP 端点 = 0**。
- **绝不记录你输入的任何文字、句子、密码或窗口标题**，仅在本地以明文 JSON 增量保存聚合计数：
  - Windows：`%LOCALAPPDATA%\dazi\data\<年份>.json`
  - macOS：`~/Library/Application Support/dazi/data/<年份>.json`
  - Linux：`~/.local/share/dazi/data/<年份>.json`

## 内存占用实测

Windows 11 x64 实测数据（`target/release/dazi.exe`，Rust 1.96 + CPUI 0.4.3）：

| 运行状态 | 工作集 (Working Set) | 独占内存 (Private) | GPU 占用 | TCP / UDP 连接 | 可执行文件体积 |
|---|---:|---:|---:|---:|---:|
| **静默托盘后台 (`--silent`)** | **12.43 MB** | **2.22 MB** | 0%（纯 CPU） | **0 / 0** | 5.62 MB |
| **打开主窗口 (980×720)** | **22.95 MB** | **4.11 MB** | 0%（纯 CPU） | **0 / 0** | 5.62 MB |

## 下载与跨平台说明

通过 GitHub Actions 自动构建 **Windows (`.exe` / `.zip`)**、**macOS Apple Silicon & Intel (`.dmg` / `.tar.gz`)** 与 **Linux (`.tar.gz`)** 安装包，请前往 [Releases](https://github.com/fensu/dazi/releases) 下载。

### 权限与开机自启说明

- **Windows**：**无需管理员/UAC 授权**。全局键盘统计（`WH_KEYBOARD_LL`）与开机静默自启（写入当前用户 `HKCU\...\Run`）开箱即用。
- **macOS**：使用只读监听 `CGEventTap`，首次启动需在 **系统设置 → 隐私与安全性 → 输入监控** 中勾选授权；开机自启通过 `~/Library/LaunchAgents/io.dazi.keytracker.plist` 实现。
- **Linux**：支持 **纯 Wayland 原生监听**（GNOME / KDE / Hyprland / Sway），只需将当前用户加入 `input` 组（`sudo usermod -aG input $USER` 后重新登录）即可直接读取 `/dev/input/event*`；若无该权限则自动降级为免权限的 X11 / XWayland `query_keymap`。开机自启通过 `~/.config/autostart/dazi.desktop` 实现。

## 从源码构建

需要 Rust 1.89+（Edition 2024）：

```bash
# 开发运行
cargo run

# 编译发布版
cargo build --release

# 静默启动到系统托盘
./target/release/dazi --silent
```

## 致谢与社区支持

- [LINUX DO](https://linux.do) — 感谢 LINUX DO 社区的支持与分享氛围。
- [CPUI](https://github.com/DEEIX-AI/cpui) — 轻量级纯 CPU 渲染 Rust 原生桌面 UI 框架。

## 开源协议

基于 [MIT License](LICENSE) 开源。

