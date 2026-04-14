# git-proxy-sync

## Overview

git-proxy-sync is a Windows desktop application for two tasks:

1. Synchronize the current Windows system proxy to Git global `http.proxy` and `https.proxy`.
2. Edit Git global identity settings through a graphical interface.

The application supports three runtime modes:

- GUI mode: displays a desktop window for viewing proxy state and editing Git identity.
- Background mode: runs without a window and continuously synchronizes the Windows system proxy to Git.
- Tray mode: runs with a system tray icon, keeps synchronizing the Windows system proxy to Git, and provides menu actions for opening the GUI and exiting the process.

## Features

- Windows-only implementation.
- Reads proxy settings from `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Internet Settings`.
- Applies manual proxy settings to Git global configuration.
- Clears Git proxy settings when Windows proxy is disabled or when PAC/WPAD is detected.
- Supports single-instance protection for background and tray mode through a named Windows mutex.
- Writes runtime logs to `%LOCALAPPDATA%\\git-proxy-sync\\sync.log`.
- Provides a GUI for editing `user.name` and `user.email` in global Git config.
- Provides a tray icon with actions for opening the GUI, triggering immediate proxy synchronization, and stopping the background process.


## Scope and behavior

### Supported proxy modes

- Manual proxy with a single endpoint, for example `127.0.0.1:7890`
- Manual proxy with protocol-specific entries, for example `http=127.0.0.1:7890;https=127.0.0.1:7891`
- SOCKS proxy entries, which are mapped to `socks5h://`

### Unsupported proxy modes

- PAC (`AutoConfigURL`)
- WPAD / auto-detect (`AutoDetect`)

When unsupported automatic proxy modes are detected, the application does not attempt PAC parsing. Instead, it clears Git proxy configuration to avoid writing incorrect values.

## Project structure

```text
src/
  app.rs               GUI application
  git.rs               Git config read/write operations
  logger.rs            File logging
  main.rs              Program entry point and mode dispatch
  proxy.rs             Windows proxy state reader and parser
  single_instance.rs   Windows named mutex guard
```

## Build requirements

- Windows
- Rust toolchain
- Git available in `PATH`

## Build

```bash
cargo build --release
```

Output executable:

```text
target\release\git-proxy-sync.exe
```

## Run

### GUI mode

Default mode:

```bash
git-proxy-sync.exe
```

Or explicitly:

```bash
git-proxy-sync.exe --gui
```

### Background mode

Runs without a visible window and keeps synchronizing proxy changes:

```bash
git-proxy-sync.exe --background
```

## GUI functions

The graphical interface provides:

- Display of the current interpreted Windows proxy state
- Manual refresh of proxy state
- Immediate application of proxy state to Git
- Editing of global Git `user.name`
- Editing of global Git `user.email`
- Reload of current Git identity from global config

## Log file

The log file is written to:

```text
%LOCALAPPDATA%\git-proxy-sync\sync.log
```

## Configuration written by the application

### Proxy configuration

- `http.proxy`
- `https.proxy`

### Identity configuration through GUI

- `user.name`
- `user.email`

## Notes

- The application operates on Git global configuration only.
- The application requires that `git` can be started as a subprocess.
- Background single-instance protection is applied only to background mode.
- GUI mode is intended for interactive configuration, while background mode is intended for continuous synchronization.
