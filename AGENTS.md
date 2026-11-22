# Modular & Token-Efficient Rules

## 1. Core Workflow (Auto-Apply on Every Task)
- **Session Entry Protocol (每会话必执行)**: 先读根目录 `PROJECT_STATE.md`（项目唯一进度权威：铁律/里程碑/当前状态/下一步任务清单/已知坑），再按需读相关模块 SPEC.md。禁止重新扫描全仓或重读已完成代码。
- **Progress Authority**: 每完成一个任务/里程碑步骤，必须同步更新 `PROJECT_STATE.md`（当前状态、任务勾选、验收状态、新发现的坑），模块细节写进各 `<module>/SPEC.md`。两层文档不一致时以 PROJECT_STATE.md 为准并修正之。
- **Subtask Checkboxes (防重做)**: 每个里程碑的任务必须是 `PROJECT_STATE.md` 中的子任务清单（如 M2-1…M2-6，带 `- [ ]` 复选框 + 状态/产出物一行）。每完成一个子任务立即 `[x]` 并附一句产出（文件/验证命令/结果）；新会话**只从第一个未勾选子任务继续**，已勾选的绝不重做，只按产出物路径验证文件存在即可。
- **Progressive Loading**: Never scan the entire repository upfront. Check the Module Map below first and read ONLY the `SPEC.md` and source files directly relevant to the current task.
- **Auto-Onboarding (First Time Only)**: If the Module Map below still has `[TODO]`, inspect ONLY the directory tree (depth <= 3, ignoring `node_modules`, `.git`, `dist`, `build`, `venv`, `target`, `.next`, `vendor`, `__pycache__`, `.cache`) and top-level manifest without editing source code, populate the Module Map (mark cold/legacy areas `none (legacy)`), and create concise `SPEC.md` files (<= 40 lines each: Purpose, Key Files/Interfaces, Constraints/Pitfalls; use `TBD` if unclear) for up to 6 active modules.
- **Incremental Modularity**: Keep new code cohesive and single-responsibility with explicit boundaries. Refactor bloated/legacy files incrementally ONLY when touched.
- **Scoped Plan & Auto Wrap-Up**: Before editing, list target module(s)/files, boundary plan, and verification in <= 5 bullets. After verifying changes, automatically update ONLY affected `<module>/SPEC.md` (keep <= 50 lines, prune stale notes) and the Module Map if modules changed, then give a 3-bullet summary.
- **会话可恢复记录（用户约定 2025-11-22）**: 每一步完成的工作/结果必须写入对应模块 SPEC.md 的 `## Progress Log`（日期 + M里程碑 + 做了什么 + 验证结果），保证跨会话按需读取 SPEC 即可快速切入，不需重扫代码。

## 2. Module Map
| Module Path | Responsibility | Spec |
| :--- | :--- | :--- |
| `src/` | 前端 UI（React，macOS 风格，海报墙/连接页） | `src/SPEC.md` |
| `src-tauri/` | Rust 核心装配（AppState、commands 注册、tauri 配置） | `src-tauri/SPEC.md` |
| `src-tauri/src/jellyfin/` | Jellyfin REST 客户端（登录/库/条目/续播数据），服务器权威分类 | `src-tauri/src/jellyfin/SPEC.md` |
| `src-tauri/src/platform/` | 唯一平台分支边界（Win 实现，macOS M5 占位） | `src-tauri/src/platform/SPEC.md` |
| `src-tauri/src/player/` | mpv 播放核心（M2 实现，设计已定稿） | `src-tauri/src/player/SPEC.md` |
| `src-tauri/src/session/` | PlaybackInfo/Progress 进度同步状态机（M2-M3） | `src-tauri/src/session/SPEC.md` |
