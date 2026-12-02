# Kineto

Windows 上的 Jellyfin 桌面播放器，基于 Tauri 2 + React + TypeScript，播放内核为 mpv。

## 功能

- Jellyfin 登录、媒体库、剧集/电影详情与海报墙
- mpv 播放内核：硬解、音轨/字幕切换、字幕样式调节、倍速与章节
- 服务器权威的播放进度同步与续播
- 画中画、窗口置顶、macOS 风格界面

## 项目结构

- `src/` — React 前端
- `src-tauri/` — Rust 核心（Tauri 命令、Jellyfin 客户端、播放核心、平台适配）
- `scripts/` — 本地调试脚本

## 本地开发

需要 Node 26、pnpm、Rust（见 `rust-toolchain.toml`）以及 Windows 11。

```bash
pnpm install --frozen-lockfile
pnpm tauri dev
```

## 构建

```bash
pnpm tauri build
```

产物在 `src-tauri/target/release/bundle/nsis/`。运行时需要 `src-tauri/resources/libmpv-2.dll`，构建脚本会把它复制到可执行文件旁。

## 许可

MIT
