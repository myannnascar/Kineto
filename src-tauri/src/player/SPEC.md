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
- 阻塞：M2-12 视频不显示（mpv VO 已初始化但 host 窗口不可见，排查入口：host_debug 命令 + player_get('window-id')，见 PROJECT_STATE 当前焦点）。
