# mise 一键更新加 `--yes`：修复「self-update cancelled」失败

- 独立安装且可自更新时，「一键更新」实际执行的命令从 `mise self-update` 改为 `mise self-update --yes`。
- 原因：GUI 里没有 TTY，裸 `self-update` 会弹出 mise 的终端交互确认并被取消（报错 `self-update cancelled; use --yes to update non-interactively`）。界面的「计划 → 确认」弹层本来就是确认环节，`--yes` 只是把确认前置到了界面，不改变安全边界。
- 计划弹层与结果里的命令展示同步显示 `mise self-update --yes`；前端预览示例数据与测试同步更新。
