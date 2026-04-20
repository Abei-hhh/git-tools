# git-tool

Language / 语言: [简体中文](#zh-cn) | [English](#en)

---

<a id="zh-cn"></a>

## 简体中文

切换语言: [English](#en)

### 项目简介

`git-tool` 是一个仅面向 Windows 的 Rust 桌面工具，目标很直接:

- 扫描指定盘符中的 Git 仓库
- 查看仓库的本地分支、远程仓库、提交记录和文件变更
- 批量清理扫描结果中的远程仓库配置
- 编辑全局 Git 身份信息
- 读取 Windows 系统代理并同步到 Git 全局代理
- 支持托盘驻留、主题切换和中英文界面

这个项目不是通用 Git 客户端，也不试图解析 PAC 脚本。它重点解决两个现实问题:

- 在本机快速盘点和检查多个 Git 仓库
- 让 Git 全局代理跟随 Windows 手动代理设置

### 当前功能

#### 仓库扫描与浏览

- 左上角选择盘符后执行扫描
- 扫描结果在左侧列表展示，支持单选、全选、反选
- 可批量删除选中仓库的所有远程仓库配置
- 右侧展示当前仓库详情，包括:
  - 仓库名称、路径、当前分支
  - 本地分支列表
  - 远程仓库列表
  - 本地提交历史
  - 远程跟踪提交历史
  - 选中提交后的文件变更列表
  - 选中文件后的补丁详情

#### 设置面板

- `Preferences`
  - 中英文切换
  - Light / Dark 主题切换
- `Git Identity`
  - 编辑全局 `user.name`
  - 编辑全局 `user.email`
- `Proxy Synchronization`
  - 读取当前 Windows 代理状态
  - 手动同步 Git 全局 `http.proxy` / `https.proxy`
- `Runtime Mode`
  - 关闭窗口时直接退出
  - 关闭窗口时转入托盘后台
  - 手动启动托盘进程

#### 运行与日志

- 支持 `GUI`、`Tray`、`Background` 三种模式
- 右下角状态浮层显示当前状态和托盘行为
- 内置 panic hook，崩溃时会把 `thread`、`location`、`payload` 和 `backtrace` 写入日志

### 界面工作流

1. 选择一个盘符
2. 点击 `Scan Drive`
3. 在左侧仓库列表中切换目标仓库
4. 在右侧顶部查看仓库信息和远程配置
5. 在下方切换本地或远程提交记录
6. 选中提交后查看文件变更
7. 选中文件后查看补丁详情
8. 需要批量清理远程时，勾选多个仓库后执行 `Delete remotes`

### 运行模式

- `git-tool.exe`
  - 默认 GUI 模式
- `git-tool.exe --gui`
  - 显式启动 GUI
- `git-tool.exe --tray`
  - 启动托盘进程并在后台轮询同步代理
- `git-tool.exe --background`
  - 启动无界面的后台同步模式

### 代理同步规则

支持:

- 单个代理地址，例如 `127.0.0.1:7890`
- 分协议代理，例如 `http=127.0.0.1:7890;https=127.0.0.1:7891`
- `socks=` 代理，自动映射为 `socks5h://`
- 已带协议头的地址，例如 `http://...`、`socks5://...`

不支持:

- PAC
- WPAD / Auto Detect

检测到 PAC 或 WPAD 时，程序不会猜测 Git 代理配置，而是清理 Git 全局代理，避免把错误值写进去。

### 构建与运行

#### 环境要求

- Windows
- Rust toolchain
- `git` 已安装并可从 `PATH` 调用

#### 开发构建

```powershell
cargo build
```

#### Release 构建

```powershell
cargo build --release
```

默认产物:

```text
target\release\git-tool.exe
```

#### 直接运行

```powershell
cargo run
```

#### 运行 release 版本

```powershell
cargo run --release
```

### 测试

运行全部测试:

```powershell
cargo test
```

当前测试主要覆盖:

- 代理字符串解析
- Git 输出解析
- 命名事件同步
- 仓库扫描
- 状态浮层逻辑
- 图标解码

### 日志

日志文件位置:

```text
%LOCALAPPDATA%\git-tool\sync.log
```

日志记录内容包括:

- GUI / Tray / Background 启动
- Windows 代理状态读取与同步结果
- Git 身份信息保存
- 托盘切换过程
- 关键错误信息
- panic 崩溃信息和回溯

### 项目结构

```text
.
├─ assets/
│  ├─ app.ico
│  ├─ app.png
│  └─ git.svg
├─ src/
│  ├─ app/
│  │  ├─ actions.rs
│  │  ├─ background.rs
│  │  ├─ cards.rs
│  │  ├─ core.rs
│  │  ├─ layout.rs
│  │  ├─ repository_ui.rs
│  │  ├─ runtime.rs
│  │  ├─ tests.rs
│  │  └─ widgets.rs
│  ├─ repo/
│  │  └─ parsing.rs
│  ├─ app.rs
│  ├─ git.rs
│  ├─ logger.rs
│  ├─ main.rs
│  ├─ named_event.rs
│  ├─ proxy.rs
│  ├─ repo.rs
│  └─ single_instance.rs
├─ vendor/
│  └─ tray-item/
├─ build.rs
├─ Cargo.toml
└─ README.md
```

### 关键文件说明

| 文件 | 作用 |
| --- | --- |
| `build.rs` | 从 `assets/git.svg` 生成 PNG / ICO，并编译 Windows 资源 |
| `src/main.rs` | 程序入口，负责 GUI / Tray / Background 分发、托盘菜单和后台轮询 |
| `src/app.rs` | GUI 状态定义和子模块装配 |
| `src/app/layout.rs` | 顶部工具栏、左右布局和主界面结构 |
| `src/app/repository_ui.rs` | 仓库详情、提交列表、文件变更和补丁视图 |
| `src/app/cards.rs` | 设置页卡片和右下角状态浮层 |
| `src/app/actions.rs` | 扫描仓库、加载详情、分支切换、批量删远程等动作 |
| `src/app/runtime.rs` | 字体、主题、托盘就绪检测等运行时辅助逻辑 |
| `src/repo.rs` | Git 仓库扫描、仓库详情读取、提交和 diff 加载 |
| `src/repo/parsing.rs` | Git 命令输出解析 |
| `src/git.rs` | Git 全局身份和代理配置读写 |
| `src/proxy.rs` | Windows 注册表代理读取与 Git 代理映射 |
| `src/logger.rs` | 文件日志与 panic 崩溃日志写入 |
| `src/single_instance.rs` | 保证托盘 / 后台进程单实例 |
| `src/named_event.rs` | GUI 与托盘进程之间的命名事件同步 |

### 设计边界

- 只支持 Windows
- 只操作 Git 全局配置，不改仓库局部配置
- 不解析 PAC 脚本
- 不做 Git fetch / pull / push 管理
- 仓库扫描以本地文件系统和本机 `git` 命令为基础

### 后续维护建议

- 保持 `src/app/` 内模块职责单一，不要再把所有 UI 逻辑塞回一个文件
- 如果继续扩展仓库管理功能，优先扩展 `repo.rs` 的数据模型，而不是在 UI 层打补丁
- 任何新增 Git 输出解析逻辑，都应该先补 `src/repo/parsing.rs` 测试

---

<a id="en"></a>

## English

Switch language: [简体中文](#zh-cn)

### Overview

`git-tool` is a Windows-only desktop utility written in Rust. Its current scope is practical and narrow:

- Scan a selected drive for Git repositories
- Inspect local branches, remotes, commit history, and file diffs
- Batch-remove remote configuration from scanned repositories
- Edit global Git identity settings
- Read Windows proxy settings and sync them into Git global proxy config
- Support tray mode, theme switching, and a bilingual UI

This is not a full Git client and it does not try to interpret PAC scripts. The project focuses on two real tasks:

- auditing many local Git repositories quickly
- keeping Git global proxy settings aligned with Windows manual proxy settings

### Current Features

#### Repository scanning and inspection

- Select a drive from the top-left toolbar and start a scan
- Show scanned repositories in a selectable list on the left
- Support select-all, clear-all, and invert-selection
- Batch-delete remote configuration for selected repositories
- Show repository details on the right, including:
  - repository name, path, and current branch
  - local branch list
  - configured remotes
  - local commit history
  - remote-tracking commit history
  - changed files for the selected commit
  - patch details for the selected file

#### Settings panels

- `Preferences`
  - switch between Chinese and English
  - switch between Light and Dark themes
- `Git Identity`
  - edit global `user.name`
  - edit global `user.email`
- `Proxy Synchronization`
  - inspect current Windows proxy state
  - manually sync global Git `http.proxy` / `https.proxy`
- `Runtime Mode`
  - exit directly on close
  - keep the app alive in the tray after close
  - start the tray process manually

#### Runtime and logging

- Supports `GUI`, `Tray`, and `Background` modes
- Includes a bottom-right status overlay for runtime feedback
- Installs a panic hook that writes `thread`, `location`, `payload`, and `backtrace` into the log file

### Main UI Flow

1. Select a drive
2. Click `Scan Drive`
3. Pick a repository from the left list
4. Inspect repository metadata and remotes in the top-right panel
5. Switch between local and remote commit views
6. Select a commit to inspect changed files
7. Select a file to inspect patch details
8. Use `Delete remotes` for bulk remote cleanup when needed

### Runtime Modes

- `git-tool.exe`
  - default GUI mode
- `git-tool.exe --gui`
  - explicit GUI mode
- `git-tool.exe --tray`
  - starts the tray process and keeps proxy sync running in the background
- `git-tool.exe --background`
  - starts a headless background sync loop

### Proxy Sync Rules

Supported:

- a single endpoint such as `127.0.0.1:7890`
- split protocol endpoints such as `http=127.0.0.1:7890;https=127.0.0.1:7891`
- `socks=` endpoints mapped to `socks5h://`
- already-qualified URLs such as `http://...` or `socks5://...`

Unsupported:

- PAC
- WPAD / Auto Detect

When PAC or WPAD is detected, the app does not guess a Git proxy value. It clears the Git global proxy instead.

### Build and Run

#### Requirements

- Windows
- Rust toolchain
- `git` available on `PATH`

#### Development build

```powershell
cargo build
```

#### Release build

```powershell
cargo build --release
```

Default artifact:

```text
target\release\git-tool.exe
```

#### Run directly

```powershell
cargo run
```

#### Run release build

```powershell
cargo run --release
```

### Tests

Run all tests:

```powershell
cargo test
```

Current tests mainly cover:

- proxy string parsing
- Git output parsing
- named event synchronization
- repository scanning
- status overlay behavior
- icon decoding

### Logs

Log file location:

```text
%LOCALAPPDATA%\git-tool\sync.log
```

The log includes:

- GUI / Tray / Background startup events
- Windows proxy reads and sync results
- Git identity save operations
- tray handoff events
- important errors
- panic crash details and backtraces

### Project Structure

```text
.
├─ assets/
│  ├─ app.ico
│  ├─ app.png
│  └─ git.svg
├─ src/
│  ├─ app/
│  │  ├─ actions.rs
│  │  ├─ background.rs
│  │  ├─ cards.rs
│  │  ├─ core.rs
│  │  ├─ layout.rs
│  │  ├─ repository_ui.rs
│  │  ├─ runtime.rs
│  │  ├─ tests.rs
│  │  └─ widgets.rs
│  ├─ repo/
│  │  └─ parsing.rs
│  ├─ app.rs
│  ├─ git.rs
│  ├─ logger.rs
│  ├─ main.rs
│  ├─ named_event.rs
│  ├─ proxy.rs
│  ├─ repo.rs
│  └─ single_instance.rs
├─ vendor/
│  └─ tray-item/
├─ build.rs
├─ Cargo.toml
└─ README.md
```

### Key Files

| File | Responsibility |
| --- | --- |
| `build.rs` | Generates PNG / ICO assets from `assets/git.svg` and compiles Windows resources |
| `src/main.rs` | Entry point, mode dispatch, tray menu, and background sync loop |
| `src/app.rs` | GUI state definitions and module wiring |
| `src/app/layout.rs` | Top toolbar, split layout, and main screen composition |
| `src/app/repository_ui.rs` | Repository detail panel, commit list, file changes, and patch view |
| `src/app/cards.rs` | Settings cards and bottom-right status overlay |
| `src/app/actions.rs` | Scan actions, detail loading, branch switching, and bulk remote removal |
| `src/app/runtime.rs` | Fonts, theme application, and tray readiness helpers |
| `src/repo.rs` | Repository scanning, detail loading, commits, and diffs |
| `src/repo/parsing.rs` | Parsers for Git command output |
| `src/git.rs` | Read/write Git global identity and proxy settings |
| `src/proxy.rs` | Read Windows proxy state from the registry and map it into Git-friendly values |
| `src/logger.rs` | File logging and panic crash logging |
| `src/single_instance.rs` | Single-instance guard for tray/background mode |
| `src/named_event.rs` | Named-event coordination between GUI and tray processes |

### Constraints

- Windows only
- only touches Git global configuration
- does not parse PAC scripts
- does not manage fetch / pull / push workflows
- repository inspection depends on the local filesystem and local `git` commands

### Maintenance Notes

- Keep responsibilities split inside `src/app/`; do not collapse everything back into one giant UI file
- If repository management grows further, evolve the data model in `repo.rs` first instead of patching behavior in the UI layer
- Any new Git output parsing should come with tests in `src/repo/parsing.rs`
