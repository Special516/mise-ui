# ADR-0057 — shell 集成判定补查 shell 启动脚本，避免 GUI 启动时误报未激活

2026-12-30 · Accepted · 补充 ADR-0027 / ADR-0045，编号接续 `docs/DECISIONS.md` 的 ADR-0054 与 ADR-0055/0056。

## 背景

macOS / Windows 上从 Finder、Dock 或启动器打开的桌面应用不读取用户的 shell 启动脚本（`~/.zshrc`、`~/.bashrc`、PowerShell profile 等）。`mise doctor --json` 看到的是**应用进程**的环境：它报 `activated = false`、`shims_on_path = false`，`paths` 里也没有 shims 目录；而用户终端里 profile 已执行 `mise activate`，真实终端是 `activated = true`、`shims_on_path = true`（本机实测：直接跑 `mise doctor` 与 `zsh -lic 'mise doctor'` 结论相反）。

旧实现直接拿 doctor 的进程级字段下结论（ADR-0027 已记录这层差异，但只在界面写了一行免责说明），于是诊断页「需要处理」出现「shell 未生效」、环境行显示「未激活」，概览也显示「未激活」并列出「shims 不在 PATH」待办。这和 ADR-0045 修掉的 PATH 顺序误报是同一类问题：把「本应用进程」的观察当成「用户终端」的结论，要求用户处理一个终端里并不存在的问题。

## 决策

1. **只在 doctor 未观察到激活时补查**：`shell_integration` 新增只读扫描 `find_profile_hook`，在用户 shell 的启动文件里找第一处**未注释**的 `mise activate`（支持 `eval "$(mise activate zsh)"`、`mise activate fish | source`、绝对路径等写法，忽略整行注释和 `mise activated` 这类非命令行）。
2. **按 shell 只扫对应启动文件**：zsh（`.zshenv` / `.zprofile` / `.zshrc` / `.zlogin`）、bash（`.bashrc` / `.bash_profile` / `.bash_login` / `.profile`）、fish（`~/.config/fish/config.fish`）、PowerShell（`Documents/PowerShell` 与 `Documents/WindowsPowerShell` 下的 profile）。shell 名取 doctor 的 `shell.name`，缺失或 `(unknown)` 时回退 `$SHELL`（launchd 启动的 GUI 也拿得到），仍识别不出才按平台顺序扫描全部。
3. **新增第五类证据与结论优先级**：`ShellEvidenceKind::Profile`（界面标签「shell 配置」），detail 写明命中的文件、行号与原文。`activated = true` 或找到 profile 钩子都判 `Activated`；process 级 `activated = false` 的证据在找到钩子时改写成「本应用进程没有继承终端里的 mise shell 钩子」，不再与结论矛盾。不新增 `ShellMode`，四态语义不变。
4. **`MiseInfo` 同步补正**：`detect_mise` 调 `shell_integration::resolve_shell_fields`，在 `activated = false` 且找到钩子时把 `activated` 与 `shims_on_path` 补为 `true`（`activate` 会把 shims 放进终端 PATH），概览的「activate 已启用 / shims 在 PATH」与诊断页同源一致；diagnostics 仍保留 doctor 原始观察作为证据。
5. **仍然只读、不修**：只读文件、不执行任何脚本、不写 profile、不新增写能力。证据区文案改为「结论来自 mise doctor 对应用进程环境的观察与 shell 启动脚本扫描；你的终端环境可能与此不同」。

## 后果

- macOS GUI 启动（以及未继承终端环境的 Windows GUI）不再误报「shell 未生效」/「未激活」/「shims 不在 PATH」；本机真实环境从 `Neither` 变为 `Activated`，概览两个布尔都补正。
- 终端确实没有配置 `mise activate`、也不靠 shims 的用户仍会看到 `Neither` 与修复命令，行为不变。
- 扫描是启发式的：只认启动文件里的字面 `mise activate`，不执行 profile、不解析 `source` 链与条件分支。若用户把 activate 写在不常见的被 source 文件中，结论仍可能是 `Neither`（证据里保留了 doctor 的原始行，仍可解释）；反之残留的旧 profile 可能被判为已配置——证据写明文件与行号，用户可自行核对。
- 概览页同时修复了顶层「已安装工具」面板与下方双栏之间缺少间距的问题（`.overview-body` 补 `margin-top: var(--space-3)`，与 `.panel-stack` 的 12px 一致）。

## 备选

- **用登录/交互 shell 重跑 doctor**（`zsh -lic`）：会执行用户的 profile 与插件，可能阻塞、弹提示或产生副作用，且跨平台更脆弱；拒绝。
- **继续只在界面写免责说明**：用户每次打开诊断页仍看到假的「shell 未生效」；拒绝。
- **新增 `ShellMode::ProfileConfigured` 第五态**：会把「终端里 activate 已生效」这个同一事实拆成两个状态，界面与测试都要扩一套；拒绝，用证据 kind 说明来源即可。
- **把 shims 目录写进用户 PATH / 改 profile**：越过 ADR-0027 / ADR-0045 的只读边界；拒绝。

## 证据

2026-12-30（本机 macOS，进程 PATH 无 shims、无 `__MISE_DIFF`，模拟 GUI 环境）：

```text
detect_shell_integration() → mode: Activated
  Activated: activated = false：本应用进程没有继承终端里的 mise shell 钩子
  Profile:   shell 启动脚本 ~/.zshrc 第 96 行包含 mise activate：打开终端会启用 mise（本应用进程不读取 shell 启动脚本）
  ShimsOnPath: shims_on_path = false…
  ShellName:   doctor 报告的 shell 名是 /bin/zsh
detect_mise() → activated=true shimsOnPath=true installMethod=Homebrew
cargo test --locked -p mise-core shell_integration → 21 passed（新增 6 项：profile 钩子压过进程观察、钩子压过 shims 冲突、
  注释与非命令行不误判、按 shell 只扫对应文件、无 shell 名回退扫描、resolve_shell_fields 补正）
pnpm test:ui → 162 passed；tsc --noEmit 通过；check-design 通过（styleguide 已重建）
预览（CDP，1280×920）→ 概览顶卡与双栏间距 12px（margin-top 12px）、列间距 12px、无横向溢出；诊断页临时注入
  profile 证据后显示「shell 配置」一行与 5 条证据摘要
```
