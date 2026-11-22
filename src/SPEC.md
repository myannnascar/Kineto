# src/ — 前端（macOS 风格 UI）

## Purpose
海报墙/连接/播放 UI（React + Vite）。外观 macOS 语言：侧边栏毛玻璃、系统字体栈、卡片网格。Windows 优先，样式按 `body[data-effect]` 降级。

## Key Files
- `App.tsx` — 阶段机 loading→connect→library；启动即 `jf_restore` 自动登录
- `pages/Connect.tsx` — 服务器地址→probe 显示服务器名→用户名/密码登录
- `pages/Library.tsx` — 侧边栏=服务器 `/Views`（不硬编码库）；首页=继续观看行+库网格；视图页=无限滚动分页
- `components/PosterCard.tsx` — 海报(AspectRatio/Progress 全取服务器字段)，已观看绿点、进度条
- `api.ts` / `types.ts` — invoke 封装；类型与服务器 PascalCase DTO 1:1

## Constraints
- 类型/库分类绝不本地定义；`typeLabel()` 仅做显示翻译，未命中显示服务器原值
- 分页 PAGE=60，IntersectionObserver 触发
- 图片走 `jf_image_url`（api_key 在 URL 内），CSP 开发期为 null
- M2 在此追加 Player 页面 + OSC 覆盖层

## Key Files（补充）
- `display.ts` — 唯一的显示层映射（typeLabel/INCLUDE_BY_COLLECTION/ORG_TYPES/isPlayable）
- `pages/Detail.tsx` — Series(季 pill+分集单行列表)/Season/BoxSet 详情+播放按钮
- `components/RowScroller.tsx` — 悬停翻页按钮横滚容器
- `pages/Player.tsx` — 播放器窗 UI（透明窗+popup 在下架构）：`html.playerwin` 透明链；标题/OSC 绝对定位半透明渐变条叠加；rAF `player_track` 帧级跟随（单次 in-flight）；挂载时 player_get 回填 duration/time-pos/pause + RunTimeTicks 兜底；鼠标静置 3s `.idle` 自动隐藏控制条（暂停/悬停条上/拖动中不隐藏）

## Progress Log
- 2025-11-22 M1: 连接页+海报墙+继续观看完成。
- 2025-11-22 M2: Player OSC/播放路由；海报统一；收纳修复；详情页+分集列表；RowScroller；body.playing 透明链；全部经 CDP 自测（导航/进度 UI 实时 ✅）。
- 2025-11-22 M2-14（用户 5 问题）：Library 播放保持原页（不关详情）；Player 重写（透明叠加 UI+rAF 跟随+时长回填）；主窗保持不动已 CDP 验证，整体用户手截屏验收通过。
- 2025-11-22 M2-15：控制条自动隐藏（idle 3s 淡出/鼠标动淡回），CDP 模拟鼠标验证通过。
