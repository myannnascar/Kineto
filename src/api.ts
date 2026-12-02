import { invoke } from "@tauri-apps/api/core";
import type { BaseItemDto, ItemsResponse, Session, ServerInfo, AudioTrackChoice, SubtitleTrackChoice, SubAdj } from "./types";

export const api = {
  platformInfo: () =>
    invoke<{ platform: string; effect: "acrylic" | "mica" | "vibrancy" }>(
      "platform_info",
    ),
  probeServer: (url: string) => invoke<ServerInfo>("jf_probe_server", { url }),
  getInsecure: () => invoke<boolean>("jf_get_insecure"),
  setInsecure: (on: boolean) => invoke<void>("jf_set_insecure", { on }),
  servers: () => invoke<{ url: string; name: string; username: string }[]>("jf_servers"),
  switchServer: (url: string) => invoke<Session | null>("jf_switch_server", { url }),
  removeServer: (url: string) => invoke<boolean>("jf_remove_server", { url }),
  login: (url: string, username: string, password: string, replaceUrl?: string) =>
    invoke<Session>("jf_login", { url, username, password, replaceUrl }),
  restore: () => invoke<Session | null>("jf_restore"),
  logout: () => invoke<void>("jf_logout"),
  views: () => invoke<BaseItemDto[]>("jf_views"),
  items: (
    parentId?: string,
    includeItemTypes?: string,
    excludeItemTypes?: string,
    start = 0,
    limit = 50,
  ) => invoke<ItemsResponse>("jf_items", { parentId, includeItemTypes, excludeItemTypes, start, limit }),
  /// M9: 服务器按 DateCreated 倒序（首页「最近添加」）。
  recent: (parentId?: string, includeItemTypes?: string, excludeItemTypes?: string, limit = 12) =>
    invoke<ItemsResponse>("jf_recent", { parentId, includeItemTypes, excludeItemTypes, limit }),
  seasons: (seriesId: string) => invoke<ItemsResponse>("jf_seasons", { seriesId }),
  item: (itemId: string) => invoke<BaseItemDto>("jf_get_item", { itemId }),
  episodes: (seriesId: string, seasonId?: string, start = 0, limit = 100) =>
    invoke<ItemsResponse>("jf_episodes", { seriesId, seasonId, start, limit }),
  resume: (limit = 20) => invoke<ItemsResponse>("jf_resume", { limit }),
  imageUrl: (itemId: string, tag: string, width = 400, imageType?: string) =>
    invoke<string>("jf_image_url", { itemId, tag, width, imageType }),
  playerOpen: (itemId: string, transcode?: boolean) =>
    invoke<{ positionTicks: number; transcode: boolean }>("player_open", {
      itemId,
      transcode: transcode ?? null,
    }),
  playerMode: () => invoke<{ transcode: boolean }>("player_mode"),
  playerPip: (on: boolean) => invoke<void>("player_pip", { on }),
  playerPending: () => invoke<string | null>("player_pending"),
  playerSetPause: (pause: boolean) => invoke<void>("player_set_pause", { pause }),
  playerSeek: (seconds: number) => invoke<void>("player_seek", { seconds }),
  playerSetVolume: (volume: number) => invoke<void>("player_set_volume", { volume }),
  playerFrame: (back: boolean) => invoke<void>("player_frame", { back }),
  playerStop: () => invoke<void>("player_stop"),
  playerSet: (key: string, value: string) => invoke<void>("player_set", { key, value }),
  playerGet: (key: string) => invoke<string | null>("player_get", { key }),
  playerAudioTracks: () =>
    invoke<{ tracks: AudioTrackChoice[]; current: string | null }>("player_audio_tracks"),
  playerSubtitleTracks: () =>
    invoke<{ tracks: SubtitleTrackChoice[]; sid: string | null }>("player_subtitle_tracks"),
  playerSelectSubtitle: (index: number | null) =>
    invoke<void>("player_select_subtitle", { index }),
  playerSubAdjGet: () => invoke<SubAdj>("player_sub_adj_get"),
  playerSubAdjSet: (adj: SubAdj) => invoke<void>("player_sub_adj_set", { adj }),
  playerSpeedGet: () => invoke<number>("player_speed_get"),
  playerSpeedSet: (v: number) => invoke<void>("player_speed_set", { v }),
  playerFrcGet: () => invoke<boolean>("player_frc_get"),
  playerFrcSet: (on: boolean) => invoke<void>("player_frc_set", { on }),
  playerFrcModeGet: () => invoke<string>("player_frc_mode_get"),
  playerFrcModeSet: (mode: string) => invoke<void>("player_frc_mode_set", { mode }),
  playerStats: () => invoke<Record<string, unknown>>("player_stats"),
  playerTrack: () => invoke<void>("player_track"),
  playerShowHost: (show: boolean) => invoke<void>("player_show_host", { show }),
  /** M21-9: park the popup and minimize in ONE round trip (no frozen frame,
   *  no full-size video flash over the desktop). */
  playerMinimize: () => invoke<void>("player_minimize"),
  /** iOS PoC: server-authoritative stream URL + resume point for the native bridge. */
  iosStreamUrl: (itemId: string) =>
    invoke<{ url: string; startSeconds: number; subtitleUrl: string | null }>(
      "ios_stream_url",
      { itemId },
    ),
  iosProgress: (seconds: number) => invoke<void>("ios_player_progress", { seconds }),
  iosStopSession: (seconds: number) => invoke<void>("ios_player_stop", { seconds }),
};
