import { useEffect, useState } from "react";
import { api } from "../api";
import type { BaseItemDto } from "../types";
import { PosterCard } from "../components/PosterCard";
import { ORG_TYPES, isPlayable } from "../display";

function fmtDur(ticks?: number): string {
  if (!ticks) return "";
  const m = Math.round(ticks / 6e7);
  return m >= 60 ? `${Math.floor(m / 60)}h${m % 60}m` : `${m}m`;
}

/** Detail page for non-playable items (Series/Season/BoxSet/Folder...).
 *  Everything (seasons, episodes, children) is fetched from the server. */
export function Detail({
  item,
  onBack,
  onOpen,
  onPlay,
}: {
  item: BaseItemDto;
  onBack: () => void;
  onOpen: (it: BaseItemDto) => void;
  onPlay: (it: BaseItemDto) => void;
}) {
  const [seasons, setSeasons] = useState<BaseItemDto[]>([]);
  const [season, setSeason] = useState<BaseItemDto | null>(null);
  const [eps, setEps] = useState<BaseItemDto[]>([]);
  const [children, setChildren] = useState<BaseItemDto[]>([]);
  const [hero, setHero] = useState<string | null>(null);

  const isSeries = item.Type === "Series";
  const isSeason = item.Type === "Season";

  useEffect(() => {
    // hero: Backdrop if present, else Primary
    const b = item.ImageTags?.Backdrop;
    if (b) api.imageUrl(item.Id, b, 1600, "Backdrop").then(setHero).catch(() => {});
    else if (item.ImageTags?.Primary)
      api.imageUrl(item.Id, item.ImageTags.Primary, 1600).then(setHero).catch(() => {});

    if (isSeries) {
      api
        .seasons(item.Id)
        .then((r) => {
          const ss = r.Items.filter((s) => s.IndexNumber != null);
          setSeasons(ss);
          setSeason(ss[0] ?? null);
        })
        .catch(console.error);
    } else if (isSeason) {
      if (item.SeriesId)
        api
          .episodes(item.SeriesId, item.Id)
          .then((r) => setEps(r.Items))
          .catch(console.error);
    } else {
      api
        .items(item.Id, undefined, ORG_TYPES, 0, 200)
        .then((r) => setChildren(r.Items))
        .catch(console.error);
    }
  }, [item.Id]);

  useEffect(() => {
    if (isSeries && season && item.Id) {
      api
        .episodes(item.Id, season.Id)
        .then((r) => setEps(r.Items))
        .catch(console.error);
    }
  }, [season, isSeries, item.Id]);

  function clickChild(it: BaseItemDto) {
    if (isPlayable(it)) onPlay(it);
    else onOpen(it);
  }

  return (
    <div className="detail-page">
      <div className="detail-hero" style={hero ? { backgroundImage: `url(${hero})` } : undefined}>
        <div className="detail-hero-mask">
          <button className="icon-btn" onClick={onBack}>
            ←
          </button>
          {isPlayable(item) && (
            <button className="hero-play" onClick={() => onPlay(item)}>
              ▶
            </button>
          )}
          <div className="detail-title">
            <h1>{item.Name}</h1>
            <div className="detail-meta">
              {item.ProductionYear ?? ""}
              {item.RunTimeTicks ? ` · ${fmtDur(item.RunTimeTicks)}` : ""}
              {item.CommunityRating ? ` · ★${item.CommunityRating.toFixed(1)}` : ""}
              {` · ${item.Type}`}
            </div>
          </div>
        </div>
      </div>

      {item.Overview && <p className="detail-overview">{item.Overview}</p>}

      {isSeries && seasons.length > 0 && (
        <div className="season-pills">
          {seasons.map((s) => (
            <button
              key={s.Id}
              className={season?.Id === s.Id ? "pill active" : "pill"}
              onClick={() => setSeason(s)}
            >
              {s.Name}
            </button>
          ))}
        </div>
      )}

      {(isSeries || isSeason) && (
        <div className="ep-list">
          {eps.map((e) => (
            <EpisodeCard key={e.Id} item={e} onPlay={() => onPlay(e)} />
          ))}
        </div>
      )}

      {!isSeries && !isSeason && (
        <div className="grid">
          {children.map((c) => (
            <PosterCard key={c.Id} item={c} onPlay={clickChild} />
          ))}
        </div>
      )}
    </div>
  );
}

function EpisodeCard({ item, onPlay }: { item: BaseItemDto; onPlay: () => void }) {
  const [src, setSrc] = useState<string | null>(null);

  useEffect(() => {
    // episode thumb: its own Primary → series Backdrop → series Primary
    const own = item.ImageTags?.Primary;
    if (own) {
      api.imageUrl(item.Id, own, 640).then(setSrc).catch(() => {});
      return;
    }
    if (item.SeriesId) {
      api
        .item(item.SeriesId)
        .then((s) => {
          const b = s.ImageTags?.Backdrop;
          if (b) return api.imageUrl(s.Id, b, 640, "Backdrop");
          const p = s.ImageTags?.Primary;
          if (p) return api.imageUrl(s.Id, p, 640);
          return null;
        })
        .then((u) => u && setSrc(u))
        .catch(() => {});
    }
  }, [item.Id, item.SeriesId]);

  const pos = item.UserData?.PlaybackPositionTicks ?? 0;
  const rt = item.RunTimeTicks ?? 0;
  const pct = pos > 0 && rt > 0 ? Math.min(100, (pos / rt) * 100) : 0;

  return (
    <div className="ep-row" onClick={onPlay}>
      <div className="ep-thumb">
        {src ? <img src={src} loading="lazy" /> : <div className="poster-ph">{item.IndexNumber ?? ""}</div>}
        {pct > 0 && (
          <div className="progress">
            <div style={{ width: `${pct}%` }} />
          </div>
        )}
      </div>
      <div className="ep-info">
        <div className="ep-head">
          <span className="ep-no">{item.IndexNumber ?? ""}</span>
          <span className="ep-name">{item.Name}</span>
          <span className="ep-dur">{fmtDur(item.RunTimeTicks)}</span>
        </div>
        <div className="ep-overview">{item.Overview}</div>
      </div>
    </div>
  );
}
