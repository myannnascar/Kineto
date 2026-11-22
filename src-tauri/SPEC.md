# src-tauri/ — Rust 核心

## Purpose
Jellyfin REST 客户端、播放核心(mpv)、会话/进度状态机、平台抽象。Windows 优先，macOS 在 M5 通过 platform 模块接入。

## Key Files
- `src/lib.rs` — 装配入口；`AppState{client, store, config_dir}`；注册全部 tauri command
- `src/jellyfin/` — REST 客户端（见其 SPEC.md）
- `src/platform/` — 全项目唯一平台分支边界（windows.rs 实现 / macos.rs 为 M5 占位）
- `src/player/` — M2 实现 mpv 嵌入（libmpv 运行时加载，wid 嵌入经由 platform）
- `src/session/` — M2/M3 实现 PlaybackInfo + Progress 上报
- `tauri.conf.json` — identifier `app.kineto.player`, csp=null(开发期)

## Constraints
- 除 `src/platform/` 外禁止出现平台 cfg 分支
- Jellyfin DTO 以 PascalCase 原样透传前端，本地不重新定义类型语义
- reqwest 用 rustls（自带信任栈），自签证书服务器后续加危险开关
- 命令返回值错误统一 `Result<T, String>`（中文错误直显前端）

## Progress Log
- 2025-11-22 M1: 骨架完成；jellyfin 客户端(probe/login/restore/views/items/resume/image_url)编译通过；platform 报告 WindowEffect(Win11=Acrylic)；player/session 为带设计文档的占位模块。
