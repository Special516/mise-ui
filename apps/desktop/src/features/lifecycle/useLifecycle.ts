import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  cancelLifecycle,
  errorText,
  executeLifecycle,
  isTauri,
  planMiseInstall,
  planMiseUpdate,
  type LifecycleAction,
  type LifecyclePlan,
  type LifecycleProgressEvent,
  type LifecycleResult
} from "../../api";
import { applyLifecycleProgress, type LifecycleProgress } from "../../viewModel";

/**
 * mise 自身的安装与更新共用状态机（M4-02 / M4-03）：计划 → 确认 → 执行 → 复检。
 *
 * 从 `LifecycleGuide` 抽出，让诊断页行内表单与概览「一键更新」弹层共用同一份
 * 计划/执行/取消逻辑，避免两处各写一套后行为分叉。约束不变：确认前不执行、
 * 失败原样回传、取消不算失败、执行后重新检测。
 */
export type LifecycleState =
  | { status: "idle" }
  | { status: "planning" }
  | { status: "confirm"; plan: LifecyclePlan }
  | {
      status: "running";
      plan: LifecyclePlan;
      cancelRequested: boolean;
      progress: LifecycleProgress | null;
    }
  | { status: "done"; plan: LifecyclePlan; result: LifecycleResult }
  | { status: "error"; message: string };

export function useLifecycle(
  action: LifecycleAction,
  platform: string,
  onRedetect: () => void
) {
  const [state, setState] = useState<LifecycleState>({ status: "idle" });

  // 执行输出由后端 `lifecycle://progress` 事件推送；只有 running 状态消费，过期事件直接忽略。
  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    let stop: (() => void) | null = null;
    listen<LifecycleProgressEvent>("lifecycle://progress", (event) => {
      const line = event.payload?.line;
      if (typeof line !== "string") return;
      setState((current) => {
        if (current.status !== "running") return current;
        const progress = applyLifecycleProgress(current.progress, line);
        if (progress === current.progress) return current;
        return { ...current, progress };
      });
    })
      .then((unlisten) => {
        if (disposed) unlisten();
        else stop = unlisten;
      })
      .catch(() => {
        // 没有事件通道（非桌面壳）时进度条退回不确定态，不影响执行与结果。
      });
    return () => {
      disposed = true;
      stop?.();
    };
  }, []);

  const planNow = useCallback(async () => {
    setState({ status: "planning" });
    try {
      const plan =
        action === "install" ? await planMiseInstall(platform) : await planMiseUpdate();
      setState({ status: "confirm", plan });
    } catch (error) {
      setState({ status: "error", message: errorText(error) });
    }
  }, [action, platform]);

  const run = useCallback(
    async (plan: LifecyclePlan) => {
      setState({ status: "running", plan, cancelRequested: false, progress: null });
      try {
        const result = await executeLifecycle(action, platform, true);
        setState({ status: "done", plan: result.plan, result });
        // 执行后复检：安装成功但 PATH 未刷新时，重新检测仍会失败，这里不吞掉它。
        onRedetect();
      } catch (error) {
        setState({ status: "error", message: errorText(error) });
      }
    },
    [action, platform, onRedetect]
  );

  const cancelRunning = useCallback(async () => {
    setState((current) =>
      current.status === "running" ? { ...current, cancelRequested: true } : current
    );
    try {
      await cancelLifecycle();
    } catch {
      // 任务可能刚好自己结束；最终状态由返回结果决定。
    }
  }, []);

  const reset = useCallback(() => setState({ status: "idle" }), []);

  return { state, planNow, run, cancelRunning, reset };
}
