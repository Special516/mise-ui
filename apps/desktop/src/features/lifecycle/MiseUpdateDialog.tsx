import { useCallback, useEffect, useRef } from "react";
import { useDialogFocus } from "../../focus";
import { lifecycleOutcomeNote } from "../../viewModel";
import { LifecyclePlanDetails } from "./LifecyclePlanDetails";
import { LifecycleProgressView } from "./LifecycleProgressView";
import { useLifecycle } from "./useLifecycle";

/**
 * 概览/诊断的「一键更新 mise」弹层（M4-03 入口增强）。
 *
 * 打开即请求更新计划（只读）；确认后才执行命令；执行中可取消；完成后自动复检。
 * 与诊断页行内 `LifecycleGuide` 共用 `useLifecycle` 状态机，计划文案也复用同一份。
 * 计划先行是硬规则（ADR-0018）：不可用（安装方式未识别 / 包管理器不在 PATH）时
 * 不显示执行按钮，只说明原因与手动路径。
 */
export function MiseUpdateDialog({
  platform,
  onClose,
  onRedetect
}: {
  platform: string;
  onClose: () => void;
  onRedetect: () => void;
}) {
  const { state, planNow, run, cancelRunning } = useLifecycle("update", platform, onRedetect);
  const panelRef = useRef<HTMLElement | null>(null);
  const running = state.status === "running";

  const close = useCallback(() => {
    if (!running) onClose();
  }, [running, onClose]);

  useDialogFocus(panelRef, { onEscape: close });

  useEffect(() => {
    void planNow();
  }, [planNow]);

  return (
    <div
      className="overlay center"
      onClick={(event) => {
        if (event.target === event.currentTarget) close();
      }}
    >
      <section
        ref={panelRef}
        tabIndex={-1}
        className="card plan-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="miseUpdateTitle"
        data-mise-update-dialog={state.status}
      >
        <div className="card-head">
          <div>
            <span className="card-kicker">mise 更新</span>
            <h2 id="miseUpdateTitle">更新 mise 本体</h2>
            <p className="muted note-line">
              只更新 mise 自身，不改已安装的工具版本与配置；确认后执行更新命令。
            </p>
          </div>
          <button className="icon-btn" onClick={close} aria-label="关闭" disabled={running}>
            ×
          </button>
        </div>

        {state.status === "planning" && (
          <p className="muted note-line">正在探测更新方式并生成计划…</p>
        )}

        {state.status === "error" && (
          <>
            <p className="error-text">{state.message}</p>
            <div className="actions">
              <button className="btn" onClick={() => void planNow()}>
                重新生成计划
              </button>
              <button className="btn ghost" onClick={close}>
                关闭
              </button>
            </div>
          </>
        )}

        {state.status === "confirm" && (
          <div data-mise-update-panel="confirm">
            <LifecyclePlanDetails plan={state.plan} />
            <div className="actions">
              {state.plan.available ? (
                <button
                  className="btn primary"
                  data-mise-update-confirm
                  onClick={() => void run(state.plan)}
                >
                  确认更新 · {state.plan.display}
                </button>
              ) : null}
              <button className="btn ghost" data-mise-update-dismiss onClick={close}>
                取消
              </button>
            </div>
            {state.plan.available && (
              <p className="muted note-line">
                点击「确认更新」后会在本机执行上面的命令；执行中可以取消。
              </p>
            )}
          </div>
        )}

        {state.status === "running" && (
          <div data-mise-update-panel="running">
            <LifecycleProgressView
              command={state.plan.display}
              cancelling={state.cancelRequested}
              progress={state.progress}
            />
            <p className="muted note-line">
              取消会终止该命令及其子进程，可能留下未完成的下载目录。
            </p>
            <div className="actions">
              <button
                className="btn"
                data-mise-update-cancel
                disabled={state.cancelRequested}
                onClick={() => void cancelRunning()}
              >
                {state.cancelRequested ? "正在取消…" : "取消执行"}
              </button>
            </div>
          </div>
        )}

        {state.status === "done" && (
          <div data-mise-update-panel="done">
            <p
              className={state.result.outcome.status === "succeeded" ? "strong" : "outcome-alert"}
              role={state.result.outcome.status === "succeeded" ? undefined : "alert"}
              data-mise-update-outcome={state.result.outcome.status}
            >
              {lifecycleOutcomeNote("update", state.result.outcome)}
            </p>
            <p className="muted note-line">
              命令：<span className="mono">{state.result.plan.display}</span>
            </p>
            {(state.result.outcome.stderr || state.result.outcome.stdout) && (
              <details className="warning-details">
                <summary>展开输出尾部</summary>
                <pre className="warning-box">
                  {[state.result.outcome.stdout, state.result.outcome.stderr]
                    .filter(Boolean)
                    .join("\n")}
                </pre>
              </details>
            )}
            <div className="actions">
              <button className="btn" data-mise-update-redetect onClick={onRedetect}>
                重新检测 mise
              </button>
              <button className="btn ghost" data-mise-update-dismiss onClick={onClose}>
                关闭
              </button>
            </div>
          </div>
        )}
      </section>
    </div>
  );
}
