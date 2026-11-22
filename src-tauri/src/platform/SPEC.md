# src-tauri/src/platform/ — 平台抽象边界

## Purpose
全项目唯一允许平台分支的模块。trait `Platform`{device_name, platform_name, window_effect}。macOS 适配(M5)只需填 `macos.rs` + 打包配置。

## Key Files
- `mod.rs` — `WindowEffect`；`platform_info` command；host 封装：`create_video_host()`/`track_host_below(host,anchor)`/`park_host`/`host_alive`/`set_host_visible`/`mpv_lib_path`
- `windows.rs` — Win11 判定；**M2-14 架构**：video host = 无主 WS_POPUP（ex: TOOLWINDOW|NOACTIVATE，黑刷）`KinetoMpvHost`，`track_host_below` 用 GetClientRect+ClientToScreen 取 anchor(播放器窗) client 区，SetWindowPos(insertAfter=anchor) 插到播放器窗**正下方**，几何+z 已对则跳过
- 播放器窗透明（builder .transparent(true)+background_color(0,0,0,0)+CSS html.playerwin）→ 下层 popup 画面透出，UI 半透明叠加
- `macos.rs` — M5 占位

## Constraints
- WS_CHILD 视频 host 在 WebView2 下永不可见（视觉层压制，已实测）；owned-popup-above 旧架构已废（无法做透明叠加 UI）
- host 几何/z 只允许由前端 rAF `player_track` 驱动（SWP_ASYNCWINDOWPOS from command 线程）；窗口事件里禁碰 host（AB-BA 死锁）
- **`additional_browser_args` 禁用**：会让新建窗 build 后 `hwnd()` 报 "underlying handle is not available"；后台节流用 `background_throttling(Disabled)` 代替（最小化时 rAF 不冻结，host 自动随 -32000 出屏）
- 前端 CSS 按 data-effect 自动降级毛玻璃

## Progress Log
- 2025-11-22 M1-M2: trait/windows 实现/host 三函数/mpv_lib_path/host_debug；红刷诊断（已换黑刷）。
- 2025-11-22 M2-12/12b/13: owned WS_POPUP 方案真机可见；Moved 跟随删除（死锁）→ 120ms 轮询；GWLP_HWNDPARENT 产权切换。
- 2025-11-22 M2-14（用户 5 问题修复，手截屏验收通过）：架构反转为「无主 popup 在下 + 透明播放器窗在上」；track_host_below 取代 set_host_rect/owner/reposition；rAF 帧级跟随；CloseRequested 仅 hide+park（popup 不随窗销毁）。删 set_host_rect/reposition_host/set_host_owner。
