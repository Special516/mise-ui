# 概览卡片间距与 shell 状态误报修复

## 概览页卡片间距

概览顶部「已安装工具」面板与下方「需要处理 / mise 运行时」双栏之间补上 12px 间距（`--space-3`，与诊断页 `.panel-stack` 一致），不再上下贴在一起。

## 诊断与概览的 shell 状态

- 从 Finder / 启动器打开应用时，应用进程不读取 shell 启动脚本，`mise doctor` 只看到本进程环境而报未激活；此前诊断页会显示「shell 未生效」「未激活」，概览也显示「未激活」并提示「shims 不在 PATH」。
- 现在 doctor 未观察到激活时，会只读扫描用户 shell 启动文件（`~/.zshrc` 等）里的 `mise activate`，命中则判定为「activate 已启用」，并在诊断页证据区列出命中的文件、行号与原文（新证据类型「shell 配置」）。
- 只读扫描，不执行脚本、不改 profile；未配置 activate 且不在 shims 模式时仍按原样提示未生效与修复命令。
- 诊断页环境行标签「activate（doctor）」改为「activate」，底部说明写明结论同时来自进程观察与 shell 启动脚本扫描。
