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

/** Organizational container types not shown as posters in content grids. */
export const ORG_TYPES =
  "Folder,Episode,Season,Playlist,UserView,CollectionFolder,Program,Book,Photo,Person,Studio,IsoFormat,AggregateFolder";

/** Types mpv can play directly from a grid click. */
export function isPlayable(item: BaseItemDto): boolean {
  return item.Type === "Movie" || item.Type === "Episode" || item.Type === "Video";
}
