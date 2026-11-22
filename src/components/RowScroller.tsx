import { useRef, type ReactNode } from "react";

/** Horizontal shelf with macOS-style hover arrows (like the official web
 *  paging buttons, but styled to our design). Scrollbar is hidden. */
export function RowScroller({ children }: { children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  const scrollBy = (dir: number) => {
    const el = ref.current;
    if (el) el.scrollBy({ left: dir * el.clientWidth * 0.85, behavior: "smooth" });
  };
  return (
    <div className="row-wrap">
      <div className="row-scroll" ref={ref}>
        {children}
      </div>
      <button className="row-arrow left" onClick={() => scrollBy(-1)} aria-label="上一组">
        ‹
      </button>
      <button className="row-arrow right" onClick={() => scrollBy(1)} aria-label="下一组">
        ›
      </button>
    </div>
  );
}
