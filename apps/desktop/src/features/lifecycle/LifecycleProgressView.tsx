import type { LifecycleProgress } from "../../viewModel";

/**
 * 生命周期命令执行中的进度条：解析出百分比时显示确定进度，否则显示流动条。
 * 下方最新输出行只是提示（可能来自 brew / winget / scoop / mise），解析失败也能看。
 */
export function LifecycleProgressView({
  command,
  cancelling,
  progress
}: {
  command: string;
  cancelling: boolean;
  progress: LifecycleProgress | null;
}) {
  const percent = progress?.percent ?? null;
  return (
    <div className="lifecycle-progress" data-lifecycle-progress>
      <div className="lifecycle-progress-head">
        <span className="strong">
          正在执行 <span className="mono">{command}</span>
          {cancelling ? " · 正在取消…" : "…"}
        </span>
        {percent !== null && <span className="lifecycle-progress-percent">{percent}%</span>}
      </div>
      <div
        className={`lifecycle-bar${percent === null ? " is-indeterminate" : ""}`}
        role="progressbar"
        aria-label={`${command} 执行进度`}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent ?? undefined}
      >
        {percent === null ? <span /> : <span style={{ width: `${percent}%` }} />}
      </div>
      {progress?.text && (
        <p className="lifecycle-progress-line mono" title={progress.text}>
          {progress.text}
        </p>
      )}
    </div>
  );
}
