# ADR-0059 — 生命周期执行推送进度事件，失败/取消结果用红底警示

2026-12-30 · Accepted · 补充 ADR-0018 / ADR-0019 / ADR-0058，编号接续 ADR-0057/0058。

## 背景

一键更新与诊断页的 mise 安装/更新执行期间只有静态文案「正在执行 brew upgrade mise…」，用户不知道命令是否在推进；`brew upgrade` 等命令可能耗时十余秒。执行结束时，取消/失败结果与成功结果一样只是一行普通粗体文字，取消时还沿用成功路径的「版本未变化…可能已是最新版本或更新被跳过」文案，既不够醒目也容易误导。

## 决策

1. **逐行进度事件**：`lifecycle::execute_with_progress` / `run_lifecycle_with_progress` 把 `run_streaming` 的逐行回调透出；Tauri 命令 `execute_lifecycle` 注入 `AppHandle`，通过 `lifecycle://progress` 推送 `{ stream, line, transient }`。不新增命令、不改变计划/执行/取消语义。
2. **前端统一消费**：`useLifecycle` 订阅 `lifecycle://progress`，只在 `running` 状态合并进度；`parseLifecycleProgress` 从输出中解析 `42%` 或字节对（复用 `parseBatchProgress`），解析不到 `percent` 时退回不确定进度条，最新一行输出作为提示单行显示（ANSI 转义会被清掉）。没有事件通道（普通浏览器预览）时只显示流动条。
3. **进度 UI**：执行中显示 `.lifecycle-progress`（标题 + 右侧百分比 + `.lifecycle-bar` + 最新输出行）。确定进度按百分比填充，不确定进度用 `.is-indeterminate` 流动条；`aria-valuenow` 仅在确定进度时提供。取消按钮与「取消会终止进程树」说明保留。
4. **失败/取消红底警示**：生命周期结果为 `failed` 或 `cancelled` 时使用 `.outcome-alert`（`--destructive-surface` 混合 `--destructive` 红底 + 左侧 3px 红条 + `role="alert"`），成功结果保持普通正文；`lifecycleOutcomeNote` 对取消改为「更新/安装已中止」，对失败明确「更新失败，版本未变化（…）/请查看输出尾部」，不再输出「可能已是最新版本或更新被跳过」。
5. **预览示例数据**：`mock.ts` 的 `execute_lifecycle` 按时间逐行 `dispatchEvent("lifecycle://progress", ...)`，便于在 `pnpm preview:ui` 检查确定进度、流动条与结果状态。

## 后果

- 更新/安装期间用户能看到进度条推进与最新输出；`brew`/`winget` 等不输出稳定百分比时仍有流动条与最新行，不会假装精确进度。
- 每次 `mise self-update` 等输出行都会发一个 IPC 事件；仅执行期间产生，且前端只按行更新一次状态，量级很小。持续刷新时只渲染最新一行，不堆积日志。
- 取消或失败的结果在弹层与诊断页行内都是红底警示框；取消文案不再看起来像「已经是最新」。
- 新增 `/` 仅用于 Tauri 桌面壳的 `lifecycle://progress` 事件；不改变 CSP（事件走 Tauri IPC）。
- 核心层新增 `execute_with_progress` / `run_lifecycle_with_progress` 为向后兼容的增量 API，原 `execute` / `run_lifecycle` 行为不变。

## 备选

- 只做假进度动画、不接输出：无法展示命令实际进行到哪一步，也看不到最新输出；拒绝。
- 让后端解析百分比再发事件：格式随包管理器/版本变化，放 Rust 侧更难迭代；前端解析失败只需退回不确定态，放前端更合适；拒绝。
- 取消也按成功样式显示：用户容易错过「没有更新成功」；拒绝。
- 取消时保留「可能已是最新版本」旧文案：取消是用户中止，不是「已是最新」的证据；拒绝。

## 证据

2026-12-30：
- `cargo test --locked -p mise-core lifecycle` → 22 passed（新增 `execute_with_progress_streams_output_lines` 验证 stdout/stderr 行回调）。
- `pnpm test:ui` → 164 passed（新增进度解析/合并与取消/失败文案测试）；`tsc --noEmit`、`check-design`、`check-docs` 通过。
- 预览（无头 Chrome）：running 状态显示进度条、百分比与最新输出行；done 后确认进度条消失；临时把 mock 结果改为 cancelled/failed 截图核对红底 `.outcome-alert`（明暗主题各一次）。
