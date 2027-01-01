# GUI 启动时不再误报「未激活 / shims 不在 PATH」

## 问题

从 Finder / 安装包启动应用时，GUI 进程不读 shell 启动脚本，`mise doctor` 观察到的是应用进程环境（`activated = false`、shims 不在进程 PATH）。已有补正逻辑靠扫描启动脚本里的 `mise activate` 行，但漏掉两种常见写法，导致已配置好的终端被显示成「未激活」并给出错误的 shims 待办：

1. `eval "$("$HOME/.local/bin/mise" activate zsh)"` —— mise 路径带引号，`mise` 与 `activate` 之间隔着收引号；
2. 「仅 shims」用户：启动脚本没有 activate 钩子，只有 `export PATH="$HOME/.local/share/mise/shims:$PATH"`（fish 的 `fish_add_path`、pwsh 的 `$env:PATH` 同理）。

## 修复

- `contains_mise_activate` 容忍 `mise` 与 `activate` 之间的引号与空白（`` ` ``、`'`、`"`）。
- 新增 `find_profile_shims_path`：启动脚本里同时出现 `mise` + `shims` + `path`（大小写不敏感）的行视为「终端走仅 shims 模式」，只补 `shims_on_path = true`，`activated` 保持 doctor 观察值。
- 扫描逻辑抽成公共 `scan_profiles`，两种证据共用同一份文件清单与注释过滤。
- 诊断页证据链不变：doctor 的原始观察仍作为证据保留，补正只影响结论。
