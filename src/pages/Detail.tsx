import { useEffect, useState } from "react";
import { api } from "../api";
import type { BaseItemDto } from "../types";
import { PosterCard } from "../components/PosterCard";
import { RowScroller } from "../components/RowScroller";
import { useOverlayScrollbar } from "../components/OverlayScrollbar";
import { effectiveUserData, onPlaybackStopped, useSessionOverride } from "../sessionBus";
import { toastErr } from "../toast";
import { backdropTag, cleanTitle, displayTitle, formatFileSize, ORG_TYPES, isPlayable, typeLabel } from "../display";
import { IconPlay, IconBack } from "../components/icons";
import { openUrl } from "@tauri-apps/plugin-opener";

function fmtDur(ticks?: number): string {
  if (!ticks) return "";
  // 1 tick = 100ns → 1 分钟 = 600,000,000 ticks（旧 6e7 放大 10 倍，M9 修）。
  const m = Math.round(ticks / 6e8);
  return m >= 60 ? `${Math.floor(m / 60)}h${m % 60}m` : `${m}m`;
}

/** Detail page: full-bleed backdrop hero (Jellyfin BackdropImageTags) + our
 *  macOS-style content shelves. Everything (seasons, episodes, children, cast)
 *  stays server-authoritative (铁律 1). */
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
  const [full, setFull] = useState<BaseItemDto | null>(null);
  const [hero, setHero] = useState<string | null>(null);
  const [logo, setLogo] = useState<string | null>(null);

  const isSeries = item.Type === "Series";
  const isSeason = item.Type === "Season";
  const seriesId = isSeries ? item.Id : isSeason ? item.SeriesId : undefined;
  // 季页用所属剧集的 Logo/Backdrop/演职人员，电影等用自身条目。
  const brand = full ?? item;
  const heroTag = backdropTag(brand);
  const stillEp = eps.find((e) => e.ImageTags?.Primary);
  const logoT = brand.ImageTags?.Logo;

  // M15：详情页也用覆盖式自动隐藏滚动条
  const { ref: pageRef, overlay } = useOverlayScrollbar<HTMLDivElement>([
    item.Id, seasons, season, eps, children, hero, logo,
  ]);

  // 完整条目（fields=People）：季页读剧集，其它读自身。
  useEffect(() => {
    let live = true;
    const id = isSeason && item.SeriesId ? item.SeriesId : item.Id;
    setFull(null);
    api.item(id).then((r) => live && setFull(r)).catch(toastErr);
    return () => { live = false; };
  }, [item.Id, isSeason, item.SeriesId]);

  useEffect(() => {
    let live = true;
    setHero(null);
    // 宽幅 backdrop 优先；没有则用分集剧照（16:9），最后才回退封面海报。
    const tag = heroTag ?? stillEp?.ImageTags?.Primary ?? brand.ImageTags?.Primary;
    const id = !heroTag && stillEp ? stillEp.Id : brand.Id;
    if (tag) {
      api.imageUrl(id, tag, 1920, heroTag ? "Backdrop" : undefined)
        .then((u) => live && setHero(u)).catch(() => {});
    }
    return () => { live = false; };
  }, [brand.Id, heroTag, stillEp?.Id]);

  useEffect(() => {
    let live = true;
    setLogo(null);
    if (logoT) {
      api.imageUrl(brand.Id, logoT, 480, "Logo")
        .then((u) => live && setLogo(u)).catch(() => {});
    }
    return () => { live = false; };
  }, [brand.Id, logoT]);

  useEffect(() => {
    if (!seriesId) { setSeasons([]); setSeason(null); return; }
    api.seasons(seriesId)
      .then((r) => {
        const ss = r.Items.filter((s) => s.IndexNumber != null);
        setSeasons(ss);
        // 直接从季入口进来时，保留用户点进来的那一季。
        setSeason((isSeason ? ss.find((s) => s.Id === item.Id) : undefined) ?? ss[0] ?? null);
      })
      .catch(toastErr);
  }, [seriesId, item.Id, isSeason]);

  useEffect(() => {
    if (seriesId && season) {
      api.episodes(seriesId, season.Id)
        .then((r) => setEps(r.Items))
        .catch(toastErr);
    } else if (!seriesId) {
      api.items(item.Id, undefined, ORG_TYPES, 0, 200)
        .then((r) => setChildren(r.Items))
        .catch(toastErr);
    }
  }, [seriesId, season?.Id, item.Id]);

  // Playback stopped -> re-read the server's UserData for this page, so the
  // progress bars / watched marks update without reloading the app.
  useEffect(
    () =>
      onPlaybackStopped(() => {
        if (seriesId) {
          api.episodes(seriesId, season?.Id).then((r) => setEps(r.Items)).catch(toastErr);
        } else {
          api.items(item.Id, undefined, ORG_TYPES, 0, 200)
            .then((r) => setChildren(r.Items)).catch(toastErr);
        }
      }),
    [item.Id, seriesId, season?.Id],
  );

  const playTarget = seriesId
    ? (eps.find((e) => !e.UserData?.Played) ?? eps[0] ?? null)
    : isPlayable(item) ? item : null;
  const resumeTicks = playTarget?.UserData?.PlaybackPositionTicks ?? 0;
  const meta = [
    brand.CommunityRating ? `★ ${brand.CommunityRating.toFixed(1)}` : "",
    brand.OfficialRating ?? "",
    brand.ProductionYear ? String(brand.ProductionYear) : "",
    seriesId && seasons.length ? `共 ${seasons.length} 季` : "",
    fmtDur(brand.RunTimeTicks),
    ...(brand.Genres?.slice(0, 2) ?? []),
  ].filter(Boolean).join(" · ");
  const people = (brand.People ?? []).filter((p) => p.Type === "Actor" && p.Name).slice(0, 18);
  const overview = brand.Overview || item.Overview;
  const studios = (brand.Studios ?? []).map((s) => s.Name).filter(Boolean) as string[];
  const links = (brand.ExternalUrls ?? []).filter((l) => l.Name && l.Url);
  const streams = brand.MediaStreams ?? [];
  const video = streams.find((s) => s.Type === "Video");
  const audio = streams.find((s) => s.Type === "Audio");
  const subs = streams.filter((s) => s.Type === "Subtitle");
  const source = brand.MediaSources?.[0];
  const hasMedia = video || audio || subs.length > 0 || source;
  const videoDetail = [
    video?.Width && video.Height ? `${video.Width}×${video.Height}` : "",
    video?.VideoRange && video.VideoRange !== "Unknown" ? video.VideoRange : "",
  ].filter(Boolean).join(" · ");
  const audioDetail = [
    audio?.ChannelLayout ?? (audio?.Channels ? `${audio.Channels} 声道` : ""),
    audio?.Language ?? "",
  ].filter(Boolean).join(" · ");
  const subDetail = subs.slice(0, 2).map((s) => s.DisplayTitle || s.Language || "字幕").join(" · ");
  const fileDetail = [source?.Container?.toUpperCase(), formatFileSize(source?.Size)].filter(Boolean).join(" · ");

  return (
    <div className="detail-outer">
      <div className="detail-page" ref={pageRef}>
        {hero && (
          <div
            className="detail-ambient"
            style={{ backgroundImage: `url(${hero})` }}
            aria-hidden="true"
          />
        )}
        <section
          className={`detail-hero${logo ? " has-logo" : ""}`}
          style={hero ? { backgroundImage: `url(${hero})` } : undefined}
          aria-label="作品信息"
        >
          <div className="detail-hero-shade" />
          <button className="detail-back" onClick={onBack} aria-label="返回" title="返回">
            <IconBack s={20} />
          </button>
          <div className="detail-hero-body">
            <div className="detail-brand">
              {logo && (
                <img
                  className="detail-logo"
                  src={logo}
                  alt={displayTitle(brand)}
                  onError={() => setLogo(null)}
                />
              )}
              <h1 className="detail-name">{displayTitle(brand)}</h1>
            </div>
            {meta && <div className="detail-meta">{meta}</div>}
            {overview && <p className="detail-desc">{overview}</p>}
            {playTarget && (
              <button className="detail-play" onClick={() => onPlay(playTarget)}>
                <IconPlay s={15} /> {resumeTicks > 0 ? "继续播放" : "播放"}
              </button>
            )}
          </div>
        </section>

        {seriesId && eps.length > 0 && (
          <section className="detail-section">
            <div className="detail-section-head">
              <div className="section-titles">
                <h2>{season?.Name ?? "剧集"}</h2>
                <span className="section-count">共 {eps.length} 集</span>
              </div>
              {seasons.length > 1 && (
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
            </div>
            <RowScroller>
              {eps.map((e, i) => (
                <EpisodeCard key={e.Id} item={e} number={i + 1} onPlay={() => onPlay(e)} />
              ))}
            </RowScroller>
          </section>
        )}

        {!seriesId && children.length > 0 && (
          <section className="detail-section">
            <div className="detail-section-head">
              <div className="section-titles">
                <h2>内容</h2>
                <span className="section-count">共 {children.length} 项</span>
              </div>
            </div>
            <div className="grid">
              {children.map((c) => (
                <PosterCard key={c.Id} item={c} onPlay={() => clickChild(c)} />
              ))}
            </div>
          </section>
        )}

        {(studios.length > 0 || links.length > 0) && (
          <section className="detail-section">
            <div className="detail-section-head">
              <div className="section-titles"><h2>作品信息</h2></div>
            </div>
            <div className="info-pills">
              {studios.map((name, i) => (
                <span className="info-pill" key={`${name}-${i}`}>{name}</span>
              ))}
              {links.map((l, i) => {
                const url = l.Url!;
                return (
                  <button
                    className="info-pill link"
                    key={`${l.Name}-${i}`}
                    onClick={() => openUrl(url).catch(toastErr)}
                  >
                    {l.Name} ↗
                  </button>
                );
              })}
            </div>
          </section>
        )}

        {people.length > 0 && (
          <section className="detail-section cast-section">
            <div className="detail-section-head">
              <div className="section-titles"><h2>演职人员</h2></div>
            </div>
            <RowScroller>
              {people.map((p, i) => (
                <div className="cast-card" key={`${p.Name}-${i}`}>
                  <div className="cast-avatar">{p.Name?.slice(0, 1)}</div>
                  <div className="cast-name">{p.Name}</div>
                  <div className="cast-role">{p.Role ?? typeLabel(p.Type ?? "")}</div>
                </div>
              ))}
            </RowScroller>
          </section>
        )}

        {hasMedia && (
          <section className="detail-section">
            <div className="detail-section-head">
              <div className="section-titles"><h2>媒体信息</h2></div>
            </div>
            <div className="media-grid">
              {video && (
                <div className="media-card">
                  <span className="media-label">视频</span>
                  <strong>{video.Codec ?? "—"}</strong>
                  <small>{videoDetail}</small>
                </div>
              )}
              {audio && (
                <div className="media-card">
                  <span className="media-label">音频</span>
                  <strong>{audio.Codec ?? "—"}</strong>
                  <small>{audioDetail}</small>
                </div>
              )}
              {subs.length > 0 && (
                <div className="media-card">
                  <span className="media-label">字幕</span>
                  <strong>{subs.length} 条</strong>
                  <small>{subDetail}</small>
                </div>
              )}
              {source && (
                <div className="media-card">
                  <span className="media-label">文件</span>
                  <strong>{source.Container?.toUpperCase() ?? "—"}</strong>
                  <small>{fileDetail}</small>
                </div>
              )}
            </div>
          </section>
        )}
      </div>
      {overlay}
    </div>
  );

  function clickChild(c: BaseItemDto) {
    if (isPlayable(c)) onPlay(c);
    else onOpen(c);
  }
}

function EpisodeCard({
  item,
  number,
  onPlay,
}: {
  item: BaseItemDto;
  number: number;
  onPlay: () => void;
}) {
  const [src, setSrc] = useState<string | null>(null);

  useEffect(() => {
    const own = item.ImageTags?.Primary;
    if (own) {
      api.imageUrl(item.Id, own, 640).then(setSrc).catch(() => {});
      return;
    }
    if (item.SeriesId) {
      api.item(item.SeriesId)
        .then((s) => {
          const b = backdropTag(s);
          if (b) return api.imageUrl(s.Id, b, 640, "Backdrop");
          const p = s.ImageTags?.Primary;
          return p ? api.imageUrl(s.Id, p, 640) : null;
        })
        .then((u) => u && setSrc(u))
        .catch(() => {});
    }
  }, [item.Id, item.SeriesId]);

  const ud = effectiveUserData(item.UserData, useSessionOverride(item.Id));
  const pos = ud?.PlaybackPositionTicks ?? 0;
  const rt = item.RunTimeTicks ?? 0;
  const pct = pos > 0 && rt > 0 ? Math.min(100, (pos / rt) * 100) : 0;

  return (
    <button className="ep-card" onClick={onPlay}>
      <div className="ep-thumb">
        {src ? <img src={src} loading="lazy" /> : <div className="poster-ph">{number}</div>}
        {pct > 0 && <div className="progress"><div style={{ width: `${pct}%` }} /></div>}
        {ud?.Played && <span className="ep-played" aria-label="已观看">✓</span>}
        {fmtDur(rt) && <span className="ep-dur">{fmtDur(rt)}</span>}
        <span className="ep-hover-play"><IconPlay s={14} /></span>
      </div>
      <div className="ep-head">
        <span className="ep-no">{number}.</span>
        <span className="ep-name">{cleanTitle(item.Name)}</span>
      </div>
      <div className="ep-overview">{item.Overview}</div>
    </button>
  );
}
