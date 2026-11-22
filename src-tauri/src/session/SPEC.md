# src-tauri/src/session/ — 播放会话/进度同步（M2-M3 实现）

## Purpose
播放生命周期状态机；进度存服务器 → 跨设备(含 Win/Mac 两端)天然同步。

## 设计（已定，未实现）
1. `POST /Items/{id}/PlaybackInfo`（body: {StartTimeTicks:0, Capabilities?...}）→ `MediaSources[]`(选直播放的) + `PlayState.PositionTicks` → mpv `start`
2. 起播即 `POST /Sessions/Playing`；每 5s `POST /Sessions/Playing/Progress`：
   `{ItemId, PlayPositionTicks, IsPaused, IsMuted, VolumeLevel, CanSeek, MediaSourceId, PlayMethod:"DirectPlay", AudioStreamIndex, SubtitleStreamIndex}`
3. 退出/结束 `POST /Sessions/Playing/Stopped`（`PlaybackStopInfo.PlayedPositionTicks`）→ 服务器标 Watched
4. 连播：Progress body 带 `NextMediaQueueId`（剧集 M3）
- 注意：Ticks=100ns；进度条拖动→立即上报 seek

## Progress Log
- 2025-11-22 M1: 占位模块 + API 流程定稿；无代码。
