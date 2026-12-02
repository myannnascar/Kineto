import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";

/** 覆盖式自动隐藏滚动条：不占布局，叠加在滚动容器之上。
 *  滚动时显示，停止约 800ms 后淡出；thumb 可拖动。
 *  用法：const { ref, overlay } = useOverlayScrollbar<HTMLDivElement>([deps]);
 *  <div className="outer"><div ref={ref} className="scroller">...</div>{overlay}</div>
 *  outer 需 position:relative；scroller 需 overflow-y:auto 且隐藏原生条。 */
export function useOverlayScrollbar<T extends HTMLElement>(deps: unknown[] = []) {
  const ref = useRef<T>(null);
  const trackRef = useRef<HTMLDivElement>(null);
  const hideTimer = useRef<number | null>(null);
  const [visible, setVisible] = useState(false);
  const [geom, setGeom] = useState({ top: 0, height: 0 });

  const update = useCallback(() => {
    const el = ref.current;
    const track = trackRef.current;
    if (!el || !track || !el.scrollHeight) return;
    const max = el.scrollHeight - el.clientHeight;
    const h = Math.max(
      36,
      Math.min(track.clientHeight, Math.round((el.clientHeight / el.scrollHeight) * track.clientHeight)),
    );
    const top = max > 0 ? Math.round((el.scrollTop / max) * (track.clientHeight - h)) : 0;
    setGeom((prev) => (prev.top === top && prev.height === h ? prev : { top, height: h }));
  }, []);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const onScroll = () => {
      update();
      setVisible(true);
      if (hideTimer.current != null) window.clearTimeout(hideTimer.current);
      hideTimer.current = window.setTimeout(() => setVisible(false), 800);
    };
    el.addEventListener("scroll", onScroll, { passive: true });
    const onResize = () => update();
    window.addEventListener("resize", onResize);
    // 异步加载的图片/列表会改变 scrollHeight，DOM 变化后重算几何。
    const mo = new MutationObserver(update);
    mo.observe(el, { childList: true, subtree: true });
    update();
    return () => {
      el.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onResize);
      mo.disconnect();
      if (hideTimer.current != null) window.clearTimeout(hideTimer.current);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [update, ...deps]);

  const onThumbDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    const el = ref.current;
    const track = trackRef.current;
    if (!el || !track) return;
    setVisible(true);
    const startY = e.clientY;
    const startTop = el.scrollTop;
    const maxScroll = el.scrollHeight - el.clientHeight;
    const maxThumb = Math.max(1, track.clientHeight - geom.height);
    const move = (ev: PointerEvent) => {
      el.scrollTop = Math.max(0, Math.min(maxScroll, startTop + ((ev.clientY - startY) / maxThumb) * maxScroll));
      if (hideTimer.current != null) window.clearTimeout(hideTimer.current);
      hideTimer.current = window.setTimeout(() => setVisible(false), 800);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const overlay: ReactNode = (
    <div
      ref={trackRef}
      className={visible ? "ov-scroll on" : "ov-scroll"}
      aria-hidden="true"
    >
      <div
        className="ov-thumb"
        style={{ top: geom.top, height: geom.height }}
        onPointerDown={onThumbDown}
      />
    </div>
  );

  return { ref, overlay };
}
