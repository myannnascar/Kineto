import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import type { BaseItemDto, Session } from "../types";
import { PosterCard } from "../components/PosterCard";
import { RowScroller } from "../components/RowScroller";
import { Detail } from "./Detail";
import { INCLUDE_BY_COLLECTION, ORG_TYPES, typeLabel } from "../display";

const PAGE = 60;

export function Library({
  session,
  onPlay,
  onLogout,
}: {
  session: Session;
  onPlay: (item: BaseItemDto) => void;
  onLogout: () => void;
}) {
  const [views, setViews] = useState<BaseItemDto[]>([]);
  const [active, setActive] = useState<string | null>(null); // null = 首页
  const [items, setItems] = useState<BaseItemDto[]>([]);
  const [resume, setResume] = useState<BaseItemDto[]>([]);
  const [detail, setDetail] = useState<BaseItemDto | null>(null);
  const [total, setTotal] = useState(0);
  const sentinel = useRef<HTMLDivElement>(null);
  const loading = useRef(false);

  function open(item: BaseItemDto) {
    // Official-web behavior: any grid poster opens the detail page first;
    // playback is triggered from the detail page (or directly from 继续观看).
    setDetail(item);
  }

  useEffect(() => {
    api.views().then(setViews).catch(console.error);
    api.resume(20).then((r) => setResume(r.Items)).catch(() => {});
  }, []);

  // Load first page when a view is selected (content types per server CollectionType).
  useEffect(() => {
    if (active === null) {
      setItems([]);
      setTotal(0);
      return;
    }
    const view = views.find((v) => v.Id === active);
    const include = view?.CollectionType ? INCLUDE_BY_COLLECTION[view.CollectionType] : undefined;
    setItems([]);
    api
      .items(active, include, include ? undefined : ORG_TYPES, 0, PAGE)
      .then((r) => {
        setItems(r.Items);
        setTotal(r.TotalRecordCount);
      })
      .catch(console.error);
  }, [active, views]);

  // Infinite scroll.
  useEffect(() => {
    const el = sentinel.current;
    if (!el) return;
    const io = new IntersectionObserver(async (entries) => {
      if (!entries[0].isIntersecting || loading.current) return;
      if (active === null || items.length >= total) return;
      loading.current = true;
      const view = views.find((v) => v.Id === active);
      const include = view?.CollectionType ? INCLUDE_BY_COLLECTION[view.CollectionType] : undefined;
      const r = await api.items(active, include, include ? undefined : ORG_TYPES, items.length, PAGE);
      setItems((prev) => [...prev, ...r.Items]);
      loading.current = false;
    });
    io.observe(el);
    return () => io.disconnect();
  }, [active, items.length, total]);

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="traffic" />
        <nav>
          <button
            className={active === null ? "nav active" : "nav"}
            onClick={() => setActive(null)}
          >
            <span className="nav-ico">⌂</span> 首页
          </button>
          <div className="nav-group">媒体库</div>
          {views.map((v) => (
            <button
              key={v.Id}
              className={active === v.Id ? "nav active" : "nav"}
              onClick={() => setActive(v.Id)}
              title={v.CollectionType ?? v.Type}
            >
              <span className="nav-ico">▤</span> {v.Name}
            </button>
          ))}
        </nav>
        <div className="sidebar-foot">
          <span>{session.username}</span>
          <button className="secondary" onClick={onLogout}>
            退出
          </button>
        </div>
      </aside>

      <main className="content">
        <header className="topbar">
          <h2>{active === null ? "首页" : views.find((v) => v.Id === active)?.Name}</h2>
        </header>

        {active === null ? (
          <>
            {resume.length > 0 && (
              <section>
                <h3>继续观看</h3>
                <RowScroller>
                  {resume.map((it) => (
                    <PosterCard key={it.Id} item={it} wide onPlay={onPlay} />
                  ))}
                </RowScroller>
              </section>
            )}
            <section>
              <h3>媒体库</h3>
              <div className="grid">
                {views.map((v) => (
                  <button key={v.Id} className="lib-tile" onClick={() => setActive(v.Id)}>
                    <span className="lib-name">{v.Name}</span>
                    {/* CollectionType/Type come straight from the server */}
                    <span className="lib-type">
                      {v.CollectionType ?? typeLabel(v.Type)}
                    </span>
                  </button>
                ))}
              </div>
            </section>
          </>
        ) : (
          <div className="grid">
            {items.map((it) => (
              <PosterCard key={it.Id} item={it} onPlay={open} />
            ))}
            <div ref={sentinel} className="sentinel" />
          </div>
        )}
      </main>

      {detail && (
        <Detail
          item={detail}
          onBack={() => setDetail(null)}
          onOpen={setDetail}
          // Playing opens a separate window — the main window must NOT
          // navigate away; keep whatever page (detail included) as-is.
          onPlay={onPlay}
        />
      )}
    </div>
  );
}
