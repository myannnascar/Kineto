import { useEffect, useRef, useState } from "react";
import { getThemeMode, onThemeChange, setThemeMode, type ThemeMode } from "../theme";
import { api } from "../api";
import type { BaseItemDto, Session } from "../types";
import { PosterCard } from "../components/PosterCard";
import { RowScroller } from "../components/RowScroller";
import { useOverlayScrollbar } from "../components/OverlayScrollbar";
import {
  IconPencil, IconTrash, IconHome, IconFilm, IconTv, IconBoxSet, IconMusicNote,
  IconVideo, IconCamera, IconListPlay, IconFolder,
  IconChevronLeft, IconChevronRight,
} from "../components/icons";
import { Detail } from "./Detail";
import { onPlaybackStopped } from "../sessionBus";
import { toastErr } from "../toast";
import {
  INCLUDE_BY_COLLECTION, ORG_TYPES, backdropTag, collectionIconKind,
  displayTitle, episodeLine, typeLabel,
} from "../display";

const PAGE = 60;

const LIB_ICONS = {
  film: IconFilm,
  tv: IconTv,
  box: IconBoxSet,
  music: IconMusicNote,
  video: IconVideo,
  camera: IconCamera,
  list: IconListPlay,
  folder: IconFolder,
};

function fmtDur(ticks?: number): string {
  if (!ticks) return "";
  // 1 tick = 100ns → 1 分钟 = 600,000,000 ticks（旧 6e7 会放大 10 倍）。
  const m = Math.round(ticks / 6e8);
  return m >= 60 ? `${Math.floor(m / 60)}h${m % 60}m` : `${m}m`;
}

/** 首页全宽 Hero：静态 backdrop + 暗遮罩 + 玻璃信息卡（不自动播视频）。
 *  选片只从续播列表取，所有字段都是服务器权威 DTO。 */
function HomeHero({
  items,
  onPlay,
}: {
  items: BaseItemDto[];
  onPlay: (item: BaseItemDto) => void;
}) {
  const [index, setIndex] = useState(0);
  const [src, setSrc] = useState<string | null>(null);
  const item = items.length ? items[index % items.length] : null;

  useEffect(() => {
    setSrc(null);
    if (!item) return;
    let live = true;
    const tag = backdropTag(item) ?? item.ImageTags?.Primary;
    if (tag) {
      const type = backdropTag(item) ? "Backdrop" : undefined;
      api.imageUrl(item.Id, tag, 1600, type).then((u) => {
        if (live) setSrc(u);
      }).catch(() => {});
    }
    return () => {
      live = false;
    };
  }, [item?.Id]);

  if (!item) return null;
  const count = items.length;
  const go = (d: number) => setIndex((i) => (i + d + count) % count);
  const meta = [
    item.Type === "Episode" ? episodeLine(item) : "",
    item.OfficialRating ?? "",
    item.CommunityRating ? `★ ${item.CommunityRating.toFixed(1)}` : "",
    item.ProductionYear ? String(item.ProductionYear) : "",
    item.Genres?.slice(0, 2).join(" / ") ?? "",
    typeLabel(item.Type),
    // 单集不显示 RunTimeTicks：Jellyfin 可能给整季/系列的累计时长。
    item.Type === "Episode" ? "" : fmtDur(item.RunTimeTicks),
  ].filter(Boolean).join(" · ");

  return (
    <section
      className="home-hero"
      style={src ? { backgroundImage: `url(${src})` } : undefined}
      aria-label="推荐内容"
    >
      {count > 1 && (
        <>
          <button className="hero-arrow left" aria-label="上一项推荐" onClick={() => go(-1)}>
            <IconChevronLeft s={18} />
          </button>
          <button className="hero-arrow right" aria-label="下一项推荐" onClick={() => go(1)}>
            <IconChevronRight s={18} />
          </button>
        </>
      )}
      <div className="home-hero-mask">
        <div className="home-hero-info glass">
          <div className="hero-kicker">继续观看 · 为你推荐</div>
          <h1>{displayTitle(item)}</h1>
          <div className="hero-meta">{meta}</div>
          {item.Overview && <p className="hero-overview">{item.Overview}</p>}
          <button className="hero-cta" onClick={() => onPlay(item)}>▶ 继续播放</button>
        </div>
        {items.length > 1 && (
          <div className="hero-dots">
            {items.map((it, i) => (
              <button
                key={it.Id}
                className={i === index ? "on" : ""}
                aria-label={`第 ${i + 1} 项推荐`}
                onClick={() => setIndex(i)}
              />
            ))}
          </div>
        )}
      </div>
    </section>
  );
}

export function Library({
  session,
  onPlay,
  onLogout,
  onSwitchServer,
  onSwitched,
  onEditServer,
}: {
  session: Session;
  onPlay: (item: BaseItemDto) => void;
  onLogout: () => void;
  // 免登录直切失败/无凭据 → 退回预填连接页（带已存用户名）。
  onSwitchServer: (url: string, user: string) => void;
  // 保险库 token 直切成功 → 直接替换会话（App 用 key={serverUrl} 重挂载）。
  onSwitched: (s: Session) => void;
  // 编辑地址/密码 → 连接页编辑模式（登录成功后替换旧条目+旧凭据）。
  onEditServer: (url: string, user: string) => void;
}) {
  const [views, setViews] = useState<BaseItemDto[]>([]);
  const [active, setActive] = useState<string | null>(null); // null = 首页
  const [items, setItems] = useState<BaseItemDto[]>([]);
  const [resume, setResume] = useState<BaseItemDto[]>([]);
  const [recent, setRecent] = useState<Record<string, BaseItemDto[]>>({});
  const [detail, setDetail] = useState<BaseItemDto | null>(null);
  const [total, setTotal] = useState(0);
  const sentinel = useRef<HTMLDivElement>(null);
  const loading = useRef(false);
  // M15：覆盖式滚动条改为共用 hook（详情/连接页同款）
  const { ref: contentRef, overlay: contentScrollbar } = useOverlayScrollbar<HTMLElement>([
    active, views, resume, recent, items,
  ]);
  // 账户/服务器 popover（macOS 风）：打开时才拉已存服务器列表。
  const [meOpen, setMeOpen] = useState(false);
  const [servers, setServers] = useState<{ url: string; name: string; username: string }[]>([]);
  const [switching, setSwitching] = useState<string | null>(null);
  const [delConfirm, setDelConfirm] = useState<string | null>(null);
  // M7-4 外观三态（跟随系统/深/浅），跨窗口同步
  const [themeMode, setThemeModeState] = useState<ThemeMode>(getThemeMode());
  useEffect(() => onThemeChange((m) => setThemeModeState(m)), []);
  function toggleMe() {
    const next = !meOpen;
    setMeOpen(next);
    if (next) api.servers().then(setServers).catch(toastErr);
  }
  // 点外部关闭
  useEffect(() => {
    if (!meOpen) return;
    const onDoc = (e: MouseEvent) => {
      if (!(e.target as Element)?.closest?.(".sidebar-foot")) {
        setMeOpen(false);
        setDelConfirm(null);
      }
    };
    document.addEventListener("mousedown", onDoc);
    return () => document.removeEventListener("mousedown", onDoc);
  }, [meOpen]);
  const serverName =
    servers.find((s) => s.url === session.serverUrl)?.name ?? session.serverUrl;
  const heroItems = resume
    .filter((it) => it.ImageTags?.Backdrop || it.ImageTags?.Primary)
    .slice(0, 5);

  // 切服务器：先试免登录直切（该服务器的 token 在系统保险库里），
  // 失败才退回预填连接页；不删凭据（可能只是暂时离线）。
  async function pickServer(s: { url: string; username: string }) {
    if (s.url === session.serverUrl || switching) return;
    setSwitching(s.url);
    try {
      const sess = await api.switchServer(s.url);
      setSwitching(null);
      if (sess) {
        setMeOpen(false);
        onSwitched(sess);
        return;
      }
    } catch (e) {
      // 后端明确拒绝（正在播放/不在列表）：只提示，不退回登录页。
      setSwitching(null);
      toastErr(`切换失败：${String(e)}`);
      return;
    }
    setMeOpen(false);
    onSwitchServer(s.url, s.username);
  }

  // 两步确认删除（菜单内变红“确认删除”，不弹系统对话框）。
  async function removeServer(url: string) {
    setMeOpen(false);
    setDelConfirm(null);
    try {
      const wasCurrent = await api.removeServer(url);
      setServers((xs) => xs.filter((x) => x.url !== url));
      if (wasCurrent) onLogout(); // 删的是当前服务器 → 连带退出登录
    } catch (e) {
      toastErr(`删除服务器失败：${String(e)}`);
    }
  }

  function open(item: BaseItemDto) {
    // Official-web behavior: any grid poster opens the detail page first;
    // playback is triggered from the detail page (or directly from 继续观看).
    setDetail(item);
  }

  useEffect(() => {
    api.views().then(setViews).catch(toastErr);
    api.resume(20).then((r) => setResume(r.Items)).catch(toastErr);
    // 账户行副标题要显示服务器名，挂载时就取已存列表。
    api.servers().then(setServers).catch(() => {});
  }, []);

  // 首页内容行：使用服务器 DateCreated 倒序（M9 jf_recent），标题才叫「最近添加」。
  useEffect(() => {
    if (!views.length) return;
    let live = true;
    Promise.all(
      views.map(async (v) => {
        const include = v.CollectionType ? INCLUDE_BY_COLLECTION[v.CollectionType] : undefined;
        const r = await api.recent(v.Id, include, include ? undefined : ORG_TYPES, 12);
        return [v.Id, r.Items] as const;
      }),
    )
      .then((rows) => {
        if (live) setRecent(Object.fromEntries(rows));
      })
      .catch(toastErr);
    return () => {
      live = false;
    };
  }, [views]);

  // Playback stopped (any close path) -> the server just got the new position,
  // so refresh 继续观看 immediately instead of after an app reload.
  useEffect(
    () =>
      onPlaybackStopped(() => {
        api.resume(20).then((r) => setResume(r.Items)).catch(toastErr);
      }),
    [],
  );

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
      .catch(toastErr);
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
      try {
        const r = await api.items(active, include, include ? undefined : ORG_TYPES, items.length, PAGE);
        // 分页重叠 / HMR 重载竞态可能把同一 Id 追加两次 → React duplicate key。
        // 显示层按 Id 去重（铁律 1：不改服务器数据，只做合并防护），保留首次顺序。
        setItems((prev) => {
          const seen = new Set(prev.map((x) => x.Id));
          const fresh = r.Items.filter((x) => {
            if (seen.has(x.Id)) return false;
            seen.add(x.Id);
            return true;
          });
          return fresh.length ? [...prev, ...fresh] : prev;
        });
      } catch (e) {
        toastErr(e); // 分页失败也要可见，且不能永久锁住 loading
      } finally {
        loading.current = false;
      }
    });
    io.observe(el);
    return () => io.disconnect();
  }, [active, items.length, total]);

  return (
    <div className="shell">
      <aside className="sidebar glass">
        <div className="traffic" />
        <nav>
          <button
            className={active === null ? "nav active" : "nav"}
            onClick={() => setActive(null)}
          >
            <span className="nav-ico" aria-hidden><IconHome s={15} /></span> 首页
          </button>
          <div className="nav-group">媒体库</div>
          {views.map((v) => {
            const LibIcon = LIB_ICONS[collectionIconKind(v.CollectionType, v.Type)];
            return (
              <button
                key={v.Id}
                className={active === v.Id ? "nav active" : "nav"}
                onClick={() => setActive(v.Id)}
                title={v.CollectionType ?? v.Type}
              >
                <span className="nav-lib" aria-hidden>
                  <LibIcon s={14} />
                </span>
                {v.Name}
              </button>
            );
          })}
        </nav>
        <div className="sidebar-foot">
          {meOpen && (
            <div className="me-menu glass">
              <div className="me-head">
                <div className="me-head-name">{session.username}</div>
                <div className="me-head-sub">
                  {serverName} · {session.serverUrl.replace(/^https?:\/\//, "")}
                </div>
              </div>
              <div className="me-sep" />
              <div className="me-label">外观</div>
              <div className="theme-seg" role="group" aria-label="外观模式">
                {([
                  ["system", "跟随系统"],
                  ["dark", "深色"],
                  ["light", "浅色"],
                ] as [ThemeMode, string][]).map(([m, label]) => (
                  <button
                    key={m}
                    className={themeMode === m ? "theme-opt on" : "theme-opt"}
                    onClick={() => setThemeMode(m)}
                  >
                    {label}
                  </button>
                ))}
              </div>
              <div className="me-sep" />
              <div className="me-label">切换服务器（已登录免帐密直切）</div>
              {servers.map((s) =>
                delConfirm === s.url ? (
                  <div key={s.url} className="me-srv">
                    <span className="me-srv-main" style={{ cursor: "default" }}>
                      <span className="me-check" />
                      <span className="me-item-name">{s.name}</span>
                    </span>
                    <span className="me-confirm">删除？</span>
                    <button
                      className="me-ico confirm"
                      onClick={() => removeServer(s.url)}
                    >
                      确认删除
                    </button>
                    <button className="me-ico confirm" style={{ color: "var(--text2)" }} onClick={() => setDelConfirm(null)}>
                      取消
                    </button>
                  </div>
                ) : (
                  <div key={s.url} className="me-srv">
                    <button className="me-srv-main" title={s.url} onClick={() => pickServer(s)}>
                      <span className="me-check">{s.url === session.serverUrl ? "✓" : ""}</span>
                      <span className="me-item-name">{s.name}</span>
                      {switching === s.url && <span className="me-spin">连接中…</span>}
                    </button>
                    <button
                      className="me-ico"
                      title="编辑地址 / 密码"
                      onClick={() => {
                        setMeOpen(false);
                        onEditServer(s.url, s.username);
                      }}
                    >
                      <IconPencil />
                    </button>
                    <button
                      className="me-ico"
                      title="删除服务器（含已存凭据）"
                      onClick={() => setDelConfirm(s.url)}
                    >
                      <IconTrash />
                    </button>
                  </div>
                ),
              )}
              <button
                className="me-item"
                onClick={() => {
                  setMeOpen(false);
                  onSwitchServer("", "");
                }}
              >
                <span className="me-check" />
                <span className="me-item-name">添加服务器…</span>
              </button>
              <div className="me-sep" />
              <button
                className="me-item danger"
                onClick={() => {
                  setMeOpen(false);
                  onLogout();
                }}
              >
                <span className="me-check" />
                <span className="me-item-name">退出登录 / 换账号</span>
              </button>
            </div>
          )}
          <div className={meOpen ? "me open" : "me"} onClick={toggleMe}>
            <span className="me-av">{(session.username || "?").slice(0, 1).toUpperCase()}</span>
            <span className="me-txt">
              <span className="me-name">{session.username}</span>
              <span className="me-sub">{serverName}</span>
            </span>
          </div>
        </div>
      </aside>

      <div className="content-wrap">
        <main className="content" ref={contentRef}>
          <header className="topbar glass">
          <h2>{active === null ? "首页" : views.find((v) => v.Id === active)?.Name}</h2>
        </header>

        {active === null ? (
          <>
            <HomeHero items={heroItems} onPlay={onPlay} />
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
            {views
              .filter((v) => recent[v.Id]?.length)
              .map((v) => (
                <section key={v.Id}>
                  <h3>最近添加 · {v.Name}</h3>
                  <RowScroller>
                    {recent[v.Id].map((it) => (
                      <PosterCard key={it.Id} item={it} onPlay={open} />
                    ))}
                  </RowScroller>
                </section>
              ))}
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
        {contentScrollbar}
      </div>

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
