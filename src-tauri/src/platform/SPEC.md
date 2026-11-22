# src-tauri/src/platform/ — 平台抽象边界

## Purpose
全项目唯一允许平台分支的模块。trait `Platform`{device_name, platform_name, window_effect}。macOS 适配(M5)只需填 `macos.rs` + 打包配置。

## Key Files
- `mod.rs` — `WindowEffect`{Acrylic,Mica,Vibrancy,None}；`platform_info` command 把能力注入前端 `body[data-effect]`
- `windows.rs` — Win11 判定(RtlGetVersion build>=22000 → Acrylic，否则 None)
- `macos.rs` — M5 占位（返回 Vibrancy）
- M2 已实现: `mpv_lib_path()`(exe 旁 libmpv-2.dll)；video host = WS_CHILD 类「KinetoMpvHost」，`create_video_host(parent_isize)`(必须 UI 线程)/`set_host_rect`(HWND_BOTTOM 压到 webview 之下)/`set_host_visible`
- macos.rs: M5 填充

## Constraints
- 前端 CSS 按 data-effect 自动降级毛玻璃（acrylic/vibrancy=blur, none=实色）
- 新平台代码一律进本模块，其他模块不得 cfg(windows)/cfg(target_os)

## Progress Log
- 2025-11-22 M1: trait + windows 实现 + macos 占位。
- 2025-11-22 M2: video host 三函数 + mpv_lib_path；新增 **host_debug** 诊断命令（hwnd/visible/style/screenRect/parent）；**host 类背景刷临时设红色(COLORREF 0x0000FF)用于验证可见性，M4 记得移除**。
- 当前：host 窗口在播放 band 位置不可见（透明链已通），见 PROJECT_STATE M2-12。
