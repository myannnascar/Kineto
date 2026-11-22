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

## 当前焦点：M3-1 进度上报（下一里程碑起点）
M2 全部完成（含 M2-14 五问题修复）。播放器架构（M2-14）：视频 host = **无主 WS_POPUP，插在透明播放器窗正下方**（`track_host_below`，前端 rAF `player_track` 帧级驱动），标题/OSC 半透明叠加在画面上。
**下一步**：M3-1。⚠️ 验证画面新认知：本机 **BitBlt(PIL)/WinRT 窗口捕获都抓不到 mpv GL 内容（全黑），连 mpv 自家窗口也黑；肉眼/用户手截屏正常**——别再拿截屏黑当根因，验收用肉眼或 mpv `screenshot` 命令。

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
| M2 播放核心 | mpv 嵌入+续播+OSC+详情页导航+独立播放器窗 | ✅ |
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
- [x] M2-12 视频画面显示：根因=WebView2 合成层永远压住 WS_CHILD 子窗；host 改 owned WS_POPUP（windows.rs）+ client→screen 转换 + Moved 事件跟随（lib.rs）。验证：剧集/电影画面真机可见，拖动跟随、退出隐藏 OK
- [x] M2-12b 最大化/还原卡死修复：根因=在窗口消息处理/过渡期对 mpv host 跨线程 SetWindowPos（Moved 事件、防抖 worker 都复现）与 mpv VO 线程 AB-BA 死锁；删除 Moved 跟随，**唯一重定位路径=前端 120ms 轮询 player_layout**（实测安全）。验证：最大化/还原/拖拽/最小化均即时返回且画面正确跟随
- [x] M2-13 独立播放器窗口：`player_open`（建窗+居中、clamp 工作区）；SPA 按窗口 label 分流（main.tsx）；host 死自动重建（quit 旧 mpv，核心对象泄漏—仅异常路径，M4 补 mpv_terminate_destroy）。验证：开播→关→再开→最大化/还原全链路无死锁（产权交还机制已被 M2-14 废除）
- [x] M2-14 用户 5 问题修复（用户手截屏验收：画面满窗/半透明叠加/尺寸/时长全对）：①播放不跳页（Library 不再 setDetail(null)）②窗尺寸=真实分辨率：Jellyfin12 PlaybackInfo VideoWidth=null 坑，改用 `client.video_size()`(GET Items fields=MediaStreams)，复用窗也 resize③视频画面完美内嵌：host 改无主 popup，`track_host_below` 插在播放器窗 client 区正下方（GW_HWNDNEXT 命中即跳过）+前端 rAF 帧级 `player_track`（取代 120ms player_layout）④半透明叠加 UI：播放器窗 `.transparent(true)`+`background_color(0,0,0,0)`+CSS `html.playerwin`，popup 在窗下透出；`background_throttling(Disabled)` 防最小化冻结；⑤时长 0:00 根因=duration 事件在窗口挂载前已发完：`player_get` 回填+RunTimeTicks 兜底。popup 红刷→黑刷；新增临时 `player_cmd` 诊断（M4 评估移除）；对照工具 `src-tauri/src/bin/mpvtest.rs`（Cargo.toml 加 default-run="kineto"）
- [x] M2-16 单击画面暂停/播放（新架构下鼠标事件落在播放器窗，免费）；残影调查：popup与客户区几何探针完全一致，残影为 WinRT 捕获撕裂伪影，无需修
- [x] M2-15 控制条自动隐藏（用户回归 1-4 全过后新增需求）：鼠标静置 3s → 标题/OSC 淡出（.player-page.idle，transition .35s，pointer-events:none）；mousemove/keydown 淡回；暂停或悬停在条上/拖动中不隐藏；CDP Input.dispatchMouseEvent 自测 idle↔active 正常；WinRT 整屏捕获图已见无控制条的纯净画面
### M3（未开始，端点已在 OpenAPI 核实）
- [ ] M3-1 `POST /Sessions/Playing` + `/Sessions/Playing/Progress`(5s) + `/Sessions/Playing/Stopped`
- [ ] M3-2 音轨菜单（MediaStreams Type=Audio → player_set("aid")）
- [ ] M3-3 字幕：内嵌 sid；外挂 `GET /Videos/{id}/{ms}/Subtitles/{idx}/{ticks}/Stream.srt` → `sub-add URL`
- [ ] M3-4 字幕调节面板（sub-delay/-font-size/-color/-border-color/-back-color/-pos）
- [ ] M3-5 声道（audio-channels/downmix）；M3-6 连播（eof-reached→NextUp/下一集）
### M4：HLS 回退 / 快捷键 / PiP / **倍速（player_set("speed") + OSC 倍速菜单）** / 双击全屏 / token 入 Windows 凭据管理器 / release 打包(换小 dll) / **移除调试残留**（[pump]/[ev]/[prop-skip]/[mpv:] eprintln、request_log_messages("status")、player_cmd、host_debug）/ 补 mpv_terminate_destroy（host 重建路径目前泄漏旧 mpv 核心）
### M5：macos.rs 填充 + CI

## 已知坑（勿重复踩）
- 登录体 `{"Username","Pw"}`（不是 Password）；认证头前缀 `MediaBrowser`；`GET /` 302→用 `/system/info/public` 探测
- Jellyfin 12 错误体统一 "Error processing request." → 看状态码（400 头/格式错，401 凭据/设备拒绝）
- **mpv FFI（2026 client.h）**：`MPV_EVENT_PROPERTY_CHANGE=22`（不是20）；`mpv_event` 字段序 event_id,error,**reply_userdata(u64),data**；属性事件值是 **char**双重指针**（`**(char**)data`）；加载命令用 `loadfile`（`load` 返回 -4 INVALID_COMMAND）
- **mpv 事件闭包陷阱**：thread::spawn 闭包捕获 raw ptr 报 E0277 → 用具名 fn + MpvHandle(Send+Sync)
- 视频 host 必须 UI 线程创建（消息队列亲和）；setup 里已建
- **透明链三件套**（缺一不可）：tauri.conf transparent:true + webview set_background_color(Some(Color(0,0,0,0))) + 播放时 body.playing 背景透明；仅 CSS 透明 div 无效（父级/body 会画背景）
- WebView2 **CDP 截图返回旧帧不可用**；真实画面用 PIL ImageGrab 桌面截屏
- **WebView2 下任何 WS_CHILD 原生视频窗都不可见**（DirectComposition 视觉层压制子 HWND，与 z-order 无关）；必须用 owned WS_POPUP 顶层窗当 mpv wid 宿主。副作用：band 区域点击被 popup 截获（碰不到 webview）；M4 若要视频内交互需转发或改 mpv input
- mpv wid 嵌入模式：`window-id` 属性返回 mpv 自建的 'mpv' 类子窗 hwnd（≠ 传入 wid）属正常，勿误判为未嵌入
- **（M2-14 已废 owned 架构）** host 现无主：关窗只 hide+park，不会随窗销毁；旧的 GWLP_HWNDPARENT 产权交还/set_host_owner 已删
- **WebviewWindowBuilder.additional_browser_args 禁用**：新建窗 build 后 hwnd() 报 "the underlying handle is not available"（与透明/background_color 无关，就是它）；要禁后台节流用 `.background_throttling(BackgroundThrottlingPolicy::Disabled)`
- **Jellyfin 12：PlaybackInfo.MediaSources[].VideoWidth/Height 全 null**（curl 实测）；真实分辨率取 `GET /Items/{id}?fields=MediaSources,MediaStreams` → MediaStreams[Type=Video].Width/Height
- **播放器窗挂载晚于 loadfile：mpv 属性事件（duration 等）会丢**，必须挂载时 `player_get` 回填；另用 item.RunTimeTicks 兜底显示
- **截屏验证黑屏陷阱**：PIL BitBlt/WinRT **窗口**捕获都抓不到 mpv GL 内容（连 mpv 自家窗也黑）；但 WinRT **整屏**捕获可抓到（`pip install windows-capture`，`WindowsCapture(monitor_index=1)` 存帧即可自动化验收，用户 Win+Shift+S 同理）；mpv `screenshot` 命令存盘帧可验渲染链；独立对照可跑 `src-tauri\target\debug\mpvtest.exe`
- **对 mpv host popup 的 SetWindowPos 只能在窗口静态期从命令/前端线程调（SWP_ASYNCWINDOWPOS）**；Moved 事件/最大化过渡期碰 popup = UI 线程 vs mpv VO 线程 AB-BA 死锁（症状：ShowWindow 阻塞、窗口全透/白、CDP 失联但 mpv 仍在跑）；重定位只走前端轮询
- 测试环境坑：冻结的 kineto 残留 msedgewebview2 僵尸占 9222（/json/list 返旧页假数据）；本机 strata-desktop 也是 Tauri Window 类（窗口匹配要按 PID 过滤）；测试前先 taskkill kineto；python ShowWindow/SetWindowPos 对死锁 UI 线程会同步阻塞（用 timeout+另进程探活）
- curl HEAD 已验证 Direct stream URL 正常（200 video/x-matroska）
- CDP 注入 eval 的页面操作要**单表达式原子化**（多次调用间可能撞上 HMR 重载丢状态）
- py7zr 不支持 BCJ2 → 用 7-Zip；Windows tar 是 GNU 不支持 7z
- cargo fmt 会重排代码 → edit oldText 用当前文件原文

## 环境事实
- Node 22/pnpm 10、Rust 1.89；dev：`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 pnpm tauri dev > /tmp/kineto-dev.log 2>&1 &`；构建：`pnpm build`(前端) / `cargo check`(src-tauri)
- 自检工具：`node scripts/inspect.mjs eval|console|shot`（依赖 chrome-remote-interface + CDP:9222）
- mpv dll：shinchiro/mpv-winbuild-cmake releases（dev 包含 `src-tauri/mpv-headers/include/mpv/client.h`，**FFI 对照权威源**）
- 会话 token 在 `%APPDATA%\app.kineto.player\kineto.json`（可直接用于 curl 试验流）
