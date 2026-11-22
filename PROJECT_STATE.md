# Kineto — 项目状态与路线图（唯一进度权威）

> 任何新会话：先读本文件 + 相关模块 SPEC.md，**不要**预先扫描全仓库。
> 新会话只从**第一个未勾选的子任务**继续；已勾选 `[x]` 的绝不重做，只验证产出文件存在即可。
> 每完成一个子任务：立即 `[x]` + 一行产出，并更新对应模块 SPEC.md 的 Progress Log。

## 项目定义
Win 优先（Win11 标准，Win10 降级）的 Jellyfin 桌面播放器，macOS 于 M5 适配。
海报墙 + 进度跨设备同步 + mpv 播放核心（字幕/音轨/声道/字幕调节）+ macOS 风格 UI。
用户服务器：`http://10.10.10.31:8096`（**Jellyfin 12.1.0**，服务器名 armbian）。测试片：破产姐妹 S2E1（22分钟）、电影「速度与激情」(20GB mkv, hevc 1080p, d3d11va 可硬解)。

## 铁律（违反即返工）
1. 分类 100% 服务器权威：`CollectionType`/`Type` 决定一切，显示层映射只放 `src/display.ts`。
2. 平台分支只允许在 `src-tauri/src/platform/`。
3. 进度存服务器（PlaybackInfo/Progress/Stopped），客户端不自建观看状态。
4. DTO 透传 PascalCase（`src/types.ts` 与服务器 1:1）。
5. 每步写 SPEC.md Progress Log + 更新本文件。
6. 错误统一 `Result<T,String>` 中文直显。
7. **新端点先对照官方 OpenAPI**：https://api.jellyfin.org/openapi/jellyfin-openapi-stable.json（已缓存副本：`/tmp/jfoas.json` 会话级，新会话重新下载）。

## 当前焦点：M2-12 视频不显示（唯一阻塞项）
**已确认正常**：登录/海报墙/详情页/分集列表/点击分集→player_play 成功；mpv 加载 Direct URL 成功（有声音）；进度/时长/暂停事件全部到达 UI（time-pos 实时）；mpv log 显示 `VO: [gpu] ... d3d11` 初始化成功、走 d3d11va 硬解。
**故障**：mpv host 子窗口（WS_CHILD "KinetoMpvHost"，红色背景刷 debug）**完全不可见**——透明链已通（桌面能透过播放页），但 band 位置看不到红色 host → 说明 host 未显示（不是被遮住）。
**已就绪未跑**：`host_debug` 命令已实现并注册（返回 host hwnd/IsWindow/visible/style/screenRect/parent）；`player_get` 可查 mpv 属性（含 window-id）。
**下一步假设（按序）**：
 a. 跑测试序列 → `invoke('host_debug')` 看 rect 是否为 0/位置错/visible=false；`player_get('window-id')` 确认 mpv 是否真的用了 wid。
 b. 若 rect=0：前端 layout 上报链问题（`.video-host` getBoundingClientRect×dpr → player_layout → SetWindowPos）。注意窗口在用户手里是非最大化小窗。
 c. 若 rect 正常但仍不可见：试 WS_EX_NOREDIRECTIONBITMAP 去掉/或 WS_POPUP+SetParent 方案；或 mpv vo 换成 `mpv_render_context`+自绘（重方案）。
 d. 若 mpv 没用 wid（window-id 不匹配）：检查 wid option 是否在 initialize **之前**设置（代码已保证，但值格式要确认：十进制 HWND 字符串）。

### 可复制的自测序列（CDP，2 秒出结果）
```bash
# dev 必须以 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 启动
node scripts/inspect.mjs eval "(async()=>{const s=ms=>new Promise(r=>setTimeout(r,ms));[...document.querySelectorAll('.nav')].find(n=>n.innerText.includes('剧集'))?.click();await s(2500);const t=[...document.querySelectorAll('.grid .card')].find(c=>c.querySelector('.card-title')?.innerText.includes('破产姐妹'));t?.click();await s(3000);[...document.querySelectorAll('.season-pills .pill')].find(x=>x.innerText.includes('第 2 季'))?.click();await s(2500);document.querySelector('.ep-list .ep-row')?.click();await s(7000);return{time:document.querySelectorAll('.osc .time')[0]?.innerText}})()"
node scripts/inspect.mjs eval "window.__TAURI_INTERNALS__.invoke('host_debug')"
node scripts/inspect.mjs eval "window.__TAURI_INTERNALS__.invoke('player_get',{key:'window-id'})"
python -c "from PIL import ImageGrab; ImageGrab.grab().save('.dbg/shot.png')"   # 然后 read 该图看画面
```

## 里程碑与验收
| 里程碑 | 内容 | 状态 |
| :-- | :-- | :-- |
| M1 骨架 | 连接/登录/海报墙/继续观看 | ✅ |
| M2 播放核心 | mpv 嵌入+续播+OSC+详情页导航 | 🔄 仅剩视频显示（M2-12）|
| M3 同步与轨道 | Progress 上报/Stopped/音轨/字幕/字幕面板/连播 | ⬜ |
| M4 打磨 | HLS 回退/快捷键/PiP/凭据管理器/安装包/移除 debug 代码 | ⬜ |
| M5 macOS | platform/macos.rs + CI macos | ⬜ |

## 子任务清单（复选框 = 防重做权威）
### M1
- [x] M1-1 脚手架（crate=kineto）；M1-2 jellyfin 客户端；M1-3 platform 抽象；M1-4 前端三页+CSS；M1-5 会话持久化
### M2（代码完成度 ~90%）
- [x] M2-1 libmpv 捆绑：`src-tauri/resources/libmpv-2.dll`（20261111 git，117MB debug 版）+ build.rs 拷贝到 target/<profile>/ + tauri bundle.resources
- [x] M2-2 platform video host：WS_CHILD KinetoMpvHost + create(UI线程)/set_rect(HWND_BOTTOM)/visible + mpv_lib_path
- [x] M2-3 player/core：libloading FFI + 事件泵→`player-event`（**布局坑已全修**，见坑区）
- [x] M2-4 jellyfin.playback_info/stream_url(Static)；Pw 登录；12.x 端点（UserViews/UserItems-Resume/Users-Me/Shows-Seasons/Episodes/GET Items/{id}）
- [x] M2-5 命令面：player_play(loadfile+start=续播点)/set_pause/seek/volume/stop/set/**get**/layout/show_host + host_debug
- [x] M2-6 Player.tsx OSC：时间实时 ✅ 时长 ✅ 进度条 ✅；暂停/音量/seek 已接（暂停音量未单独人工验证但走同一 set 通道）
- [x] M2-7 主窗 transparent + webview `set_background_color(Some(Color(0,0,0,0)))` + 播放时 `body.playing{background:transparent}` → **透明链已验证（桌面可透出）**
- [x] M2-8 登录真机联调（12.1.0）
- [x] M2-9 海报统一（grid 2:3 / 行 16:9，CSS 固定）
- [x] M2-10 收纳修复（CollectionType→includeItemTypes + ORG_TYPES 排除）
- [x] M2-11 详情页（Series 季 pill+分集单行列表；Season/BoxSet→子项；网格点击一律进详情，继续观看行直接续播；RowScroller 悬停翻页按钮替代滚动条）
- [x] M2-8b 音频播放+进度同步真机验证（破产姐妹 S2E1：有声、time-pos/duration 实时）
- [ ] **M2-12 视频画面显示**（当前唯一阻塞，见「当前焦点」）
### M3（未开始，端点已在 OpenAPI 核实）
- [ ] M3-1 `POST /Sessions/Playing` + `/Sessions/Playing/Progress`(5s) + `/Sessions/Playing/Stopped`
- [ ] M3-2 音轨菜单（MediaStreams Type=Audio → player_set("aid")）
- [ ] M3-3 字幕：内嵌 sid；外挂 `GET /Videos/{id}/{ms}/Subtitles/{idx}/{ticks}/Stream.srt` → `sub-add URL`
- [ ] M3-4 字幕调节面板（sub-delay/-font-size/-color/-border-color/-back-color/-pos）
- [ ] M3-5 声道（audio-channels/downmix）；M3-6 连播（eof-reached→NextUp/下一集）
### M4：HLS 回退 / 快捷键 / PiP / token 入 Windows 凭据管理器 / release 打包(换小 dll) / **移除调试残留**（红色背景刷、[pump]/[ev]/[prop-skip]/[mpv:] eprintln、request_log_messages("status")）
### M5：macos.rs 填充 + CI

## 已知坑（勿重复踩）
- 登录体 `{"Username","Pw"}`（不是 Password）；认证头前缀 `MediaBrowser`；`GET /` 302→用 `/system/info/public` 探测
- Jellyfin 12 错误体统一 "Error processing request." → 看状态码（400 头/格式错，401 凭据/设备拒绝）
- **mpv FFI（2026 client.h）**：`MPV_EVENT_PROPERTY_CHANGE=22`（不是20）；`mpv_event` 字段序 event_id,error,**reply_userdata(u64),data**；属性事件值是 **char**双重指针**（`**(char**)data`）；加载命令用 `loadfile`（`load` 返回 -4 INVALID_COMMAND）
- **mpv 事件闭包陷阱**：thread::spawn 闭包捕获 raw ptr 报 E0277 → 用具名 fn + MpvHandle(Send+Sync)
- 视频 host 必须 UI 线程创建（消息队列亲和）；setup 里已建
- **透明链三件套**（缺一不可）：tauri.conf transparent:true + webview set_background_color(Some(Color(0,0,0,0))) + 播放时 body.playing 背景透明；仅 CSS 透明 div 无效（父级/body 会画背景）
- WebView2 **CDP 截图返回旧帧不可用**；真实画面用 PIL ImageGrab 桌面截屏
- curl HEAD 已验证 Direct stream URL 正常（200 video/x-matroska）
- CDP 注入 eval 的页面操作要**单表达式原子化**（多次调用间可能撞上 HMR 重载丢状态）
- py7zr 不支持 BCJ2 → 用 7-Zip；Windows tar 是 GNU 不支持 7z
- cargo fmt 会重排代码 → edit oldText 用当前文件原文

## 环境事实
- Node 22/pnpm 10、Rust 1.89；dev：`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 pnpm tauri dev > /tmp/kineto-dev.log 2>&1 &`；构建：`pnpm build`(前端) / `cargo check`(src-tauri)
- 自检工具：`node scripts/inspect.mjs eval|console|shot`（依赖 chrome-remote-interface + CDP:9222）
- mpv dll：shinchiro/mpv-winbuild-cmake releases（dev 包含 `src-tauri/mpv-headers/include/mpv/client.h`，**FFI 对照权威源**）
- 会话 token 在 `%APPDATA%\app.kineto.player\kineto.json`（可直接用于 curl 试验流）
