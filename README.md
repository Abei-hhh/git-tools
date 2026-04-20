# git-proxy-sync

`git-proxy-sync` 是一个仅面向 Windows 的桌面工具，目标很直接：

1. 读取当前 Windows 系统代理设置，并同步到 Git 全局 `http.proxy` / `https.proxy`
2. 提供图形界面，编辑 Git 全局 `user.name` 和 `user.email`

它不是一个通用代理管理器，也不尝试解析 PAC。它只解决一个现实问题：让 Git 配置跟着系统代理走，少做重复劳动，少留脏配置。

## 主要功能

- 读取 `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Internet Settings`
- 将 Windows 手动代理映射为 Git 全局代理配置
- 当系统代理关闭时，自动清理 Git 里的代理配置
- 当检测到 PAC / WPAD 时，不做错误猜测，直接清理 Git 代理配置
- 提供 GUI 编辑 Git 全局身份信息
- 支持托盘模式，关闭窗口后可驻留到系统托盘
- 提供右下角悬浮状态面板，并支持点击折叠 / 展开
- 写运行日志到 `%LOCALAPPDATA%\git-proxy-sync\sync.log`

## 运行模式

程序支持 3 种运行模式：

- `--gui`
  默认模式，打开图形界面
- `--background`
  无窗口后台轮询系统代理并同步到 Git
- `--tray`
  启动系统托盘图标，在后台持续同步代理，并提供菜单操作

常见启动方式：

```powershell
git-proxy-sync.exe
git-proxy-sync.exe --gui
git-proxy-sync.exe --background
git-proxy-sync.exe --tray
```

## 当前界面行为

GUI 目前包含 3 个主要卡片区：

- `Git Identity`
  编辑并保存 Git 全局 `user.name`、`user.email`
- `Proxy Synchronization`
  查看当前解析后的系统代理，手动触发同步或刷新状态
- `Runtime Mode`
  控制关闭窗口时是直接退出，还是转入托盘后台运行

右下角有一个固定悬浮状态块：

- 展示当前状态级别：`STATUS` / `SUCCESS` / `ERROR`
- 展示当前状态消息
- 展示运行标签：`Close -> Tray` / `Close -> Exit`、`Tray Running` / `GUI Only`
- 点击整个悬浮块可以折叠或展开

## 代理同步规则

### 支持的代理形式

- 单个地址，例如：`127.0.0.1:7890`
- 按协议拆分的地址，例如：`http=127.0.0.1:7890;https=127.0.0.1:7891`
- `socks` 地址，会被映射为 `socks5h://`
- 已经带协议头的地址，例如：`http://...`、`socks5://...`

### 不支持的代理形式

- PAC（`AutoConfigURL`）
- WPAD / 自动检测（`AutoDetect`）

遇到不支持的自动代理模式时，程序不会尝试“猜”出 Git 该怎么配，而是直接清理 Git 代理配置，避免写入错误值。

### 写入的 Git 配置

- `http.proxy`
- `https.proxy`
- `user.name`
- `user.email`

注意：程序只操作 Git **全局配置**，不碰仓库局部配置。

## 构建与运行

### 环境要求

- Windows
- Rust 工具链
- `git` 可执行文件在 `PATH` 中

### 开发构建

```powershell
cargo build
```

### 发布构建

```powershell
cargo build --release
```

发布产物路径：

```text
target\release\git-proxy-sync.exe
```

### 直接运行

```powershell
cargo run
```

这会运行 `debug` 版本。

### 运行 release 版本

```powershell
cargo run --release
```

或者：

```powershell
cargo build --release
.\target\release\git-proxy-sync.exe
```

注意：`cargo build --release` 只负责编译，不会自动启动程序。

## 测试

运行全部测试：

```powershell
cargo test
```

当前测试覆盖了这些核心逻辑：

- 代理字符串解析
- 命名事件同步
- 内嵌图标解码
- 悬浮状态面板模型与折叠逻辑

## 日志

日志文件位置：

```text
%LOCALAPPDATA%\git-proxy-sync\sync.log
```

日志会记录：

- GUI / Tray / Background 启动
- 代理变化检测
- Git 代理同步结果
- 托盘启动与退出
- 关键错误信息

## 项目文件说明

### 根目录文件

| 文件 | 作用 |
| --- | --- |
| `Cargo.toml` | 项目依赖、包信息、补丁依赖配置 |
| `Cargo.lock` | 依赖锁定文件，保证构建结果稳定 |
| `build.rs` | 构建时生成图标资源，并编译 Windows 资源 |
| `.gitignore` | 排除 `target/`、编辑器文件和无关环境文件 |
| `README.md` | 项目说明文档 |

### `assets/`

| 文件 | 作用 |
| --- | --- |
| `assets/git.svg` | 原始 SVG 图标源文件 |
| `assets/app.png` | GUI 窗口内嵌图标 |
| `assets/app.ico` | Windows 可执行文件与托盘资源图标 |

### `src/`

| 文件 | 作用 |
| --- | --- |
| `src/main.rs` | 程序入口；模式分发；后台轮询同步；托盘菜单；窗口图标加载 |
| `src/app.rs` | GUI 界面逻辑；身份配置卡片；代理同步卡片；运行模式卡片；右下角悬浮状态面板 |
| `src/git.rs` | Git 全局配置读写；代理写入/清理；`user.name`、`user.email` 读写 |
| `src/proxy.rs` | 从注册表读取系统代理；解析 `ProxyServer`；把 Windows 代理映射成 Git 可用配置 |
| `src/logger.rs` | 初始化日志目录；把运行时信息追加写入日志文件 |
| `src/single_instance.rs` | 通过 Windows 命名互斥体保证后台/托盘单实例 |
| `src/named_event.rs` | 通过 Windows 命名事件通知“托盘已就绪”，用于 GUI 关闭时安全切换到托盘 |

### `vendor/`

| 文件/目录 | 作用 |
| --- | --- |
| `vendor/tray-item/` | 本地 vendored 的 `tray-item` 依赖，包含当前项目实际使用的 Windows 托盘修补版本 |

## 设计边界

- 只支持 Windows
- 只处理 Git 全局配置
- 不解析 PAC 脚本
- 不托管系统代理本身，只做读取和同步
- 重点是稳定、直接，不做花哨抽象

## 常见问题

### 1. `cargo run` 能跑，但 `cargo build --release` 看起来“没反应”

这是正常现象：

- `cargo run` 会构建并运行 `debug` 版
- `cargo build --release` 只构建 `release` 版，不会自动运行
- 如果代码没有变化，Cargo 可能只输出 `Finished release profile`，因为它复用了缓存

### 2. 为什么关闭窗口后没有直接退出？

如果勾选了“关闭窗口后保持托盘运行”，程序会先确保托盘进程 ready，再关闭 GUI。  
这是为了避免用户以为程序退出了，实际后台逻辑却还没接上。

### 3. 为什么检测到 PAC / WPAD 时会清空 Git 代理？

因为程序不解析 PAC。  
与其写入一个大概率错误的 Git 代理，不如明确清掉，让问题暴露。

## 后续维护建议

- UI 变更优先保持简单，不要把 `app.rs` 继续塞成巨型状态机
- 代理解析逻辑改动时，先补 `proxy.rs` 的测试
- 托盘行为改动时，优先验证 `named_event.rs` 和 `single_instance.rs` 的协作是否还成立
- 如果未来替换托盘库，优先删除特殊情况，而不是继续给现有 workaround 打补丁
