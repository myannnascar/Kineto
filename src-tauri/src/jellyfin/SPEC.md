# src-tauri/src/jellyfin/ — Jellyfin 客户端

## Purpose
Jellyfin REST 访问层。分类 100% 服务器权威：`CollectionType`(库) / `Type`(条目) 原样透传，禁止本地推断。

## Key Files
- `client.rs` — Client{base,token,device_id}; auth header(`X-MediaBrowser-Token` via Authorization)；login/probe/views/items/resume/me；`image_url()` 把 api_key 放 query 供 `<img>`
- `models.rs` — BaseItemDto/UserData/ItemsResponse/ViewsResponse/AuthResult/ServerInfo，`rename_all="PascalCase"`
- `store.rs` — `~config/kineto.json`: servers[] + session{serverUrl,userId,username,accessToken}
- `commands.rs` — tauri commands: jf_probe_server/jf_login/jf_restore/jf_logout/jf_views/jf_items/jf_resume/jf_image_url

- 12.x 端点：季/集用 `/Shows/{sid}/Seasons`、`/Shows/{sid}/Episodes`；单条 `GET /Items/{id}`；旧顶层 /Seasons /Episodes 已 404
- 字幕流(M3 用)：`/Videos/{id}/{ms}/Subtitles/{idx}/{ticks}/Stream.srt`
- commands 全集：jf_probe_server/login/restore/logout/views/items(含 excludeItemTypes)/seasons/episodes/get_item/resume/image_url(含 imageType)
- **Jellyfin 12：PlaybackInfo.MediaSources[].VideoWidth/Height 全 null**（curl 实测）；视频真实分辨率取 `GET /Items/{id}?fields=MediaSources,MediaStreams` → MediaStreams[Type=Video].Width/Height（`client.video_size()`，M2-14）

## Constraints
- **端点按官方 OpenAPI(12.x)**：登录体 `{Username,Pw}`；`/UserViews`、`/UserItems/Resume`、`/Users/Me`；query 参数 camelCase；认证头前缀 `MediaBrowser`
- 权威规范：https://api.jellyfin.org/openapi/jellyfin-openapi-stable.json（新端点先用 curl 探 401/404 再接）
- `GET /` probe 在 12.x 返回 302→web/，靠回退 `/system/info/public`
- items 默认 sortBy=SortName asc + fields(AspectRatio,Overview,Rating)；resume 走 `/UserItems/Resume`
- token 明文存本地 config（M4 换系统凭据管理器）
- 前端拿到的是服务器原始 PascalCase JSON，不做 camelCase 转换

## Progress Log
- 2025-11-22 M1: 登录/会话恢复/媒体库/分页取条目/继续观看/海报 URL 全部可用（cargo check 通过，待真机联调）。
- 2025-11-22 M2 修复: 针对服务器 12.1：Pw 字段、MediaBrowser 头前缀、/UserViews、/UserItems/Resume、/Users/Me、camelCase query（已对照官方 OpenAPI 逐项验证）。
