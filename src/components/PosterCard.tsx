import { useEffect, useState } from "react";
import { api } from "../api";
import type { BaseItemDto } from "../types";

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

  useEffect(() => {
    if (!tag) return;
    api.imageUrl(item.Id, tag, wide ? 640 : 400).then(setSrc).catch(() => {});
  }, [item.Id, tag, wide]);

  const progress =
    item.UserData?.PlaybackPositionTicks && item.UserData.PlaybackPositionTicks > 0
      ? Math.min(100, (item.UserData.PlaybackPositionTicks / 10_000_000 / ((item.RunTimeTicks ?? 0) / 10_000_000)) * 100)
      : 0;

  return (
    <div className={wide ? "card wide" : "card"} onClick={() => onPlay?.(item)}>
      <div className="poster">
        {src ? (
          <img src={src} loading="lazy" alt={item.Name} />
        ) : (
          <div className="poster-ph">{item.Name.slice(0, 1)}</div>
        )}
        {item.UserData?.Played && <div className="played-dot" title="已观看" />}
        {progress > 0 && (
          <div className="progress">
            <div style={{ width: `${progress}%` }} />
          </div>
        )}
      </div>
      <div className="card-title">{item.Name}</div>
      <div className="card-sub">
        {item.ProductionYear ?? ""}
        {item.SeriesName ? ` · ${item.SeriesName}` : ""}
        {item.CommunityRating ? ` · ★${item.CommunityRating.toFixed(1)}` : ""}
      </div>
    </div>
  );
}
