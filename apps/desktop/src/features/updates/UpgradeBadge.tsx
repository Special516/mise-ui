import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState, type FocusEvent } from "react";
import { createPortal } from "react-dom";
import type { ToolUpdate } from "../../api";
import { updatePolicyShort } from "../../viewModel";

/** 浮层与触发图标之间的间距；本身也作为悬停桥接区（鼠标穿过不收起）。 */
const GAP = 6;
/** 浮层与视口边缘的最小留白。 */
const MARGIN = 8;
/** 鼠标离开后延迟收起，留出从图标移到浮层按钮的时间。 */
const CLOSE_DELAY = 140;

/**
 * 已安装卡片的升级入口（M11）。
 *
 * 主升级块不再常驻卡片正文占一行高度：工具名后只放一个升级图标，
 * 鼠标移上/键盘聚焦时用 portal 浮层展示原来的 `.tool-card-update` 标识框
 * （目标版本 + 「升级 / 忽略」）。
 *
 * 浮层用 fixed 定位并夹在视口内，避免被卡片或滚动容器裁掉；从图标移到
 * 浮层上有 140ms 缓冲，鼠标进入浮层会取消收起。
 */
export function UpgradeBadge({
  tool,
  update,
  onUpgrade,
  onIgnore
}: {
  tool: string;
  update: ToolUpdate;
  onUpgrade: () => void;
  onIgnore: () => void;
}) {
  const [open, setOpen] = useState(false);
  const [placed, setPlaced] = useState<{ left: number; top: number } | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const popRef = useRef<HTMLDivElement | null>(null);
  const timerRef = useRef<number | null>(null);
  const popId = useId();

  const cancelClose = useCallback(() => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  }, []);

  const show = useCallback(() => {
    cancelClose();
    setOpen(true);
  }, [cancelClose]);

  const close = useCallback(() => {
    cancelClose();
    setOpen(false);
    setPlaced(null);
  }, [cancelClose]);

  const closeSoon = useCallback(() => {
    cancelClose();
    timerRef.current = window.setTimeout(() => {
      timerRef.current = null;
      // 键盘聚焦仍在图标上时不要被鼠标移出带走；失焦或点外部会关闭。
      if (triggerRef.current?.contains(document.activeElement)) return;
      setOpen(false);
      setPlaced(null);
    }, CLOSE_DELAY);
  }, [cancelClose]);

  useEffect(() => cancelClose, [cancelClose]);

  useLayoutEffect(() => {
    if (!open) return;
    const trigger = triggerRef.current;
    const pop = popRef.current;
    if (!trigger || !pop) return;

    const rect = trigger.getBoundingClientRect();
    const width = pop.offsetWidth;
    const height = pop.offsetHeight;
    const viewportWidth = document.documentElement.clientWidth;
    const viewportHeight = document.documentElement.clientHeight;

    const centered = rect.left + rect.width / 2 - width / 2;
    const left = Math.min(
      Math.max(centered, MARGIN),
      Math.max(MARGIN, viewportWidth - width - MARGIN)
    );
    const below = rect.bottom + GAP;
    const above = rect.top - GAP - height;
    const top =
      below + height <= viewportHeight - MARGIN ? below : Math.max(MARGIN, above);
    setPlaced({ left, top });
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      close();
      triggerRef.current?.focus({ preventScroll: true });
    };
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Node;
      if (triggerRef.current?.contains(target) || popRef.current?.contains(target)) return;
      close();
    };
    // 滚动/缩放视口会让 fixed 浮层与图标错位，直接收起比追着重算更稳。
    const onViewportChange = () => close();
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("scroll", onViewportChange, true);
    window.addEventListener("resize", onViewportChange);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("scroll", onViewportChange, true);
      window.removeEventListener("resize", onViewportChange);
    };
  }, [open, close]);

  /** 焦点在图标与浮层之间移动时不收起；移到别处才关闭。 */
  const onBlur = (event: FocusEvent) => {
    const next = event.relatedTarget as Node | null;
    if (
      next &&
      (triggerRef.current?.contains(next) || popRef.current?.contains(next))
    ) {
      return;
    }
    close();
  };

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        className="tool-upgrade-trigger"
        data-tool-upgrade-badge={tool}
        aria-label={`可升级到 ${update.target}`}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? popId : undefined}
        onMouseEnter={show}
        onMouseLeave={closeSoon}
        onFocus={show}
        onBlur={onBlur}
        onClick={show}
      >
        <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true" focusable="false">
          <path
            d="M8 12.5V3.5M4 7.5 8 3.5l4 4"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      </button>
      {open &&
        createPortal(
          <div
            ref={popRef}
            id={popId}
            className="tool-card-update tool-upgrade-pop"
            role="dialog"
            aria-label={`${tool} 可升级`}
            data-tool-update={tool}
            style={{
              left: placed?.left ?? 0,
              top: placed?.top ?? 0,
              visibility: placed ? "visible" : "hidden"
            }}
            onMouseEnter={cancelClose}
            onMouseLeave={closeSoon}
            onBlur={onBlur}
          >
            <span className="tool-card-update-text">
              可升级到 <span className="mono strong">{update.target}</span>
              <span className="muted"> · {updatePolicyShort(update)}</span>
            </span>
            <span className="tool-card-update-actions">
              <button
                className="btn sm"
                data-tool-upgrade={tool}
                onClick={() => {
                  close();
                  onUpgrade();
                }}
              >
                升级
              </button>
              <button
                className="btn sm ghost"
                data-tool-upgrade-ignore={tool}
                title="忽略这个工具的当前升级提示；有新版本时会再提醒"
                onClick={() => {
                  onIgnore();
                  close();
                }}
              >
                忽略
              </button>
            </span>
          </div>,
          document.body
        )}
    </>
  );
}
