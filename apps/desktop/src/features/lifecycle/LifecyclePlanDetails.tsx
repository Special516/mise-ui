import { useCallback, useState } from "react";
import type { LifecyclePlan } from "../../api";
import {
  lifecycleAvailabilityNote,
  lifecycleDebugNote,
  lifecycleHasCommand,
  lifecycleHeadline,
  lifecycleScopeNote
} from "../../viewModel";

/**
 * 更新/安装计划详情（M4-03 / M7-22）：命令、可用性、权限与 PATH、影响、风险、回滚。
 *
 * 手动策略下不给命令，也不给复制按钮。诊断页行内表单与概览「一键更新」弹层
 * 共用这一份渲染，保证「确认前看到的计划」两处一致。
 */
export function LifecyclePlanDetails({ plan }: { plan: LifecyclePlan }) {
  const [copied, setCopied] = useState<"idle" | "ok" | "fail">("idle");
  const copyCommand = useCallback(async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied("ok");
    } catch {
      setCopied("fail");
    }
  }, []);

  const debugNote = lifecycleDebugNote(plan);
  return (
    <>
      <p className="strong" data-lifecycle-headline>
        {lifecycleHeadline(plan)}
      </p>
      <dl className="kv">
        <div>
          <dt>命令</dt>
          <dd className="mono" data-lifecycle-command>
            {lifecycleHasCommand(plan) ? plan.display : "不提供命令（手动处理）"}
          </dd>
        </div>
        <div>
          <dt>权限与 PATH</dt>
          <dd>{lifecycleScopeNote(plan)}</dd>
        </div>
        {plan.currentVersion && (
          <div>
            <dt>当前版本</dt>
            <dd className="mono">{plan.currentVersion}</dd>
          </div>
        )}
        <div>
          <dt>官方文档</dt>
          <dd className="mono path">{plan.docUrl}</dd>
        </div>
      </dl>

      {/* 可用性单独一行：路径可能很长，`.kv dd` 会截断，这里必须能换行。 */}
      <p
        className="muted note-line path"
        title={plan.programPath ?? ""}
        data-lifecycle-available={plan.available ? "true" : "false"}
      >
        {lifecycleAvailabilityNote(plan)}
      </p>

      {plan.manualNote && <p className="warning note-line">{plan.manualNote}</p>}
      {debugNote && <p className="warning note-line">{debugNote}</p>}

      <div className="plan-cards">
        <section className="plan-card" data-plan-card="effects">
          <div className="plan-card-head">
            <span className="plan-card-title">影响</span>
            <span className="plan-card-count">{plan.effects.length} 项</span>
          </div>
          <ul className="plan-card-list">
            {plan.effects.map((effect, index) => (
              <li key={`effect-${index}`}>{effect}</li>
            ))}
          </ul>
        </section>
        {plan.risks.length > 0 && (
          <section className="plan-card" data-plan-card="risks">
            <div className="plan-card-head">
              <span className="plan-card-title">风险</span>
              <span className="plan-card-count">{plan.risks.length} 项</span>
            </div>
            <ul className="plan-card-list">
              {plan.risks.map((risk, index) => (
                <li key={`risk-${index}`}>{risk}</li>
              ))}
            </ul>
          </section>
        )}
      </div>

      <p className="muted note-line">{plan.rollback}</p>

      {lifecycleHasCommand(plan) && (
        <div className="actions">
          <button className="btn sm" data-lifecycle-copy onClick={() => void copyCommand(plan.display)}>
            {copied === "ok" ? "已复制" : "复制命令"}
          </button>
          {copied === "fail" && <span className="muted">复制失败，请手动选择命令。</span>}
        </div>
      )}
    </>
  );
}
