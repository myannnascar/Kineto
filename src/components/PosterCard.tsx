import { useEffect, useState } from "react";
import { api } from "../api";
import { effectiveUserData, useSessionOverride } from "../sessionBus";
import type { BaseItemDto } from "../types";
import { displayTitle, episodeLine } from "../display";

/** Poster card. Aspect ratio & Type come from server fields, no local guess. */
export function PosterCard({
  item,
  wide = false,
  onPlay,
}: {
  item: BaseItemDto;
  wide?: boolean;
  onPlay?: (item: BaseItemDto) => void;
}) {
  const [src, setSrc] = useState<string | null>(null);
  const tag = item.ImageTags?.Primary;
  // Live playback state reported by the Rust session module.
  const ud = effectiveUserData(item.UserData, useSessionOverride(item.Id));

  useEffect(() => {
    if (!tag) return;
    api.imageUrl(item.Id, tag, wide ? 640 : 400).then(setSrc).catch(() => {});
  }, [item.Id, tag, wide]);

  const progress =
    ud?.PlaybackPositionTicks && ud.PlaybackPositionTicks > 0
      ? Math.min(100, (ud.PlaybackPositionTicks / 10_000_000 / ((item.RunTimeTicks ?? 0) / 10_000_000)) * 100)
      : 0;

  return (
    <div className={wide ? "card wide" : "card"} onClick={() => onPlay?.(item)}>
      <div className="poster">
        {src ? (
          <img src={src} loading="lazy" alt={item.Name} />
        ) : (
          <div className="poster-ph">{item.Name.slice(0, 1)}</div>
        )}
        {ud?.Played ? (
          <div className="played-badge" title="已观看">✓</div>
        ) : null}
        {progress > 0 && (
          <div className="progress">
            <div style={{ width: `${progress}%` }} />
          </div>
        )}
        {wide && <div className="play-badge" aria-hidden>▶</div>}
      </div>
      <div className="card-title">{displayTitle(item)}</div>
      <div className="card-sub">
        {wide && item.Type === "Episode"
          ? episodeLine(item)
          : `${item.ProductionYear ?? ""}${item.SeriesName ? ` · ${item.SeriesName}` : ""}${item.CommunityRating ? ` · ★${item.CommunityRating.toFixed(1)}` : ""}`}
      </div>
    </div>
  );
}
