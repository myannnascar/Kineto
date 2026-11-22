# src-tauri/src/player/ — mpv 播放核心（M2 已实现）

## Purpose
libmpv 封装：播放控制、音轨/字幕/声道切换、字幕调节。平台差异仅经 `crate::platform`。

## Key Files
- `core.rs` — MpvLib（libloading 运行时符号加载，OnceLock 全局缓存）+ PlayerCore（new/set/get_string/command/spawn_event_loop）+ MpvHandle(Send+Sync 包装)；事件线程泵到 tauri 事件 `player-event`{name,value}（属性全用 STRING 格式）
- `commands.rs` — player_play（PlaybackInfo→MediaSources[0]+PositionTicks→`start` 续播 + stream_url Static direct）/set_pause/seek(absolute)/volume/stop/set(通用键值，M3 用它设 aid/sid)/layout/show_host；ensure_player 懒创建（wid=state.host_hwnd）
- 创建期选项预设：config=no, idle=yes, keep-open=yes, hwdec=auto-safe, terminal=no, load-scripts=no

## Constraints（关键，勿重新设计）
- **不静态链接 mpv**：运行时 libloading 加载（M5 换 mac framework 只改 platform）
- 观测属性：time-pos/duration/pause/eof-reached/idle-active/audio-bitrate/video-bitrate
- 转码回退（M4）：`{base}/Videos/{id}/master.m3u8?...`（HLS）

## Progress Log
- 2025-11-22 M1: 占位模块 + 设计定稿。
- 2025-11-22 M2: core/commands 完成；真机联调修复链：`loadfile`(-4 修复)、MPV_EVENT_PROPERTY_CHANGE=22、mpv_event 字段序(reply_userdata 在 data 前)、属性值是 char**、vo=gpu+gpu-context=win、request_log_messages("status")。结果：音频+进度/时长/暂停事件全部实时到达 UI。
- **待清理 debug 残留**：[pump]/[ev]/[prop-skip]/[mpv:] eprintln（M4 移除或降级为可开关）。
- 2025-11-22 M2-12 解除阻塞：wid 改用 owned WS_POPUP host（见 platform SPEC）后视频直接可见；验证剧集+20GB 电影硬解、拖动跟随、退出隐藏。M2 完成，下一步 M3-1。
- 2025-11-22 M2-12b/M2-13：最大化/还原死锁修复（删 Moved 事件窗口操作，重定位只走前端 120ms 轮询）；`player_play`→`player_open`+`player_pending`：独立 "player" 窗口（尺寸=视频分辨率 clamp 工作区）、host 产权切换、CloseRequested 清理、host 死自动重建（quit 旧 mpv，核心对象泄漏—仅异常路径，M4 补 mpv_terminate_destroy）。
- 2025-11-22 M2-14（用户 5 问题）：①主窗保持原页（前端 Library 修）②窗口尺寸改从 `client.video_size()`(MediaStreams) 取（Jellyfin12 PlaybackInfo VideoWidth=null！），复用窗也 resize③`player_layout`→`player_track`（前端 rAF 帧级跟随，Rust 端算 client 区+插 z，命中跳过）④播放器窗透明+popup 在下 → 标题/OSC 半透明叠加⑤时长 0:00 根因=事件早于窗口挂载丢失：挂载时 `player_get` 回填 duration/time-pos/pause + RunTimeTicks 兜底。新增临时 `player_cmd`（mpv 命令直通，screenshot 可用于自检；M4 评估移除）。mpvtest 对照程序在 `src/bin/mpvtest.rs`（Cargo.toml 已加 default-run=kineto）。
