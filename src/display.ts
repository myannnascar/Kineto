import type { BaseItemDto } from "./types";

/** Display-only labels for server-defined types (fallback = raw server value). */
export function typeLabel(t: string): string {
  const map: Record<string, string> = {
    Movie: "电影",
    Episode: "剧集",
    Series: "节目",
    Season: "季",
    BoxSet: "合集",
    MusicArtist: "艺术家",
    MusicAlbum: "专辑",
    MusicVideo: "音乐视频",
    Video: "视频",
    Folder: "文件夹",
    Playlist: "歌单",
  };
  return map[t] ?? t;
}

/** Display-only cleanup of release/file names — never written back (铁律 1).
 *  Jellyfin often stores "名 [BT站]S06E22.1080p..." as Name; strip the
 *  bracketed source tags, season/episode tokens and common release flags. */
export function cleanTitle(name: string): string {
  const s = (name ?? "").trim();
  const cleaned = s
    .replace(/\[[^\]]*\]|【[^】]*】/g, " ")
    .replace(/\([^)]*\)/g, " ")
    .replace(/\bS\d{1,2}\s*E\d{1,4}\b/gi, " ")
    .replace(/\b(?:1080p|720p|2160p|4K|10bit|x26[45]|HEVC|H\.?264|AAC|WEB-?DL|BluRay|BDRip|REMUX|EXTENDED|PROPER|REPACK|AMZN|NF)\b/gi, " ")
    .replace(/[._]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  return cleaned || s;
}

/** Title shown on a poster card. Prefer the server's DisplayTitle when it is
 *  actually set; otherwise fall back to series name (episodes) / cleaned Name. */
export function displayTitle(item: BaseItemDto): string {
  const authoritative = item.DisplayTitle?.trim();
  if (authoritative) return cleanTitle(authoritative);
  return cleanTitle(item.Type === "Episode" && item.SeriesName ? item.SeriesName : item.Name);
}

/** Second line for continue-watching cards: "S06E22 · 集名". */
export function episodeLine(item: BaseItemDto): string {
  if (item.Type !== "Episode") return "";
  const s = item.ParentIndexNumber;
  const e = item.IndexNumber;
  const se = s != null && e != null
    ? `S${String(s).padStart(2, "0")}E${String(e).padStart(2, "0")}`
    : "";
  const name = cleanTitle(item.Name);
  return [se, name].filter(Boolean).join(" · ");
}

/** Backdrop tag for wide artwork: Jellyfin 12 puts it in BackdropImageTags,
 *  not ImageTags["Backdrop"]. Display-only field bridging (铁律 1). */
export function backdropTag(item: BaseItemDto): string | undefined {
  return item.BackdropImageTags?.[0] ?? item.ImageTags?.Backdrop;
}

/** Human-readable file size for the detail page's media-info shelf. */
export function formatFileSize(bytes?: number): string {
  if (!bytes || bytes <= 0) return "";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let n = bytes;
  let i = 0;
  while (n >= 1024 && i < units.length - 1) { n /= 1024; i++; }
  return `${n >= 10 || i === 0 ? Math.round(n) : n.toFixed(1)} ${units[i]}`;
}

/** Which content types to show per server-defined CollectionType (Jellyfin
 *  display convention; unknown collections only hide org nodes). */
export const INCLUDE_BY_COLLECTION: Record<string, string> = {
  movies: "Movie",
  tv: "Series",
  boxsets: "BoxSet",
  music: "MusicArtist",
  musicvideos: "MusicVideo",
  homevideos: "Video",
  playlists: "Playlist",
};

/** M7 彩色库图标：macOS 27 彩色侧栏图标语汇。按 CollectionType 取色，
 *  Type 兜底；未知库返回中性 accent。显示层映射只在此文件（铁律 1）。 */
export function collectionColor(collectionType?: string, type?: string): string {
  const map: Record<string, string> = {
    movies: "#ff453a",       // 电影 红
    tv: "#bf5af2",           // 剧集 紫
    tvshows: "#bf5af2",      // Jellyfin 12 实际 CollectionType
    boxsets: "#5e5ce6",      // 合集 靛
    music: "#30d158",        // 音乐 绿
    musicvideos: "#30d158",
    homevideos: "#64d2ff",   // 家庭视频 蓝
    playlists: "#ff9f0a",    // 歌单 橙
  };
  return (collectionType && map[collectionType]) || (type && map[type]) || "#0a84ff";
}

/** M13: sidebar icon kind per server-defined CollectionType (display-only). */
export type CollectionIconKind =
  | "film" | "tv" | "box" | "music" | "video" | "camera" | "list" | "folder";

export function collectionIconKind(collectionType?: string, type?: string): CollectionIconKind {
  const map: Record<string, CollectionIconKind> = {
    movies: "film",
    Movie: "film",
    tv: "tv",
    tvshows: "tv",   // Jellyfin 12 实际 CollectionType
    Series: "tv",
    boxsets: "box",
    BoxSet: "box",
    music: "music",
    MusicArtist: "music",
    MusicAlbum: "music",
    musicvideos: "video",
    MusicVideo: "video",
    homevideos: "camera",
    Video: "camera",
    playlists: "list",
    Playlist: "list",
  };
  return (collectionType && map[collectionType]) || (type && map[type]) || "folder";
}

/** Organizational container types not shown as posters in content grids. */
export const ORG_TYPES =
  "Folder,Episode,Season,Playlist,UserView,CollectionFolder,Program,Book,Photo,Person,Studio,IsoFormat,AggregateFolder";

/** Types mpv can play directly from a grid click. */
export function isPlayable(item: BaseItemDto): boolean {
  return item.Type === "Movie" || item.Type === "Episode" || item.Type === "Video";
}
