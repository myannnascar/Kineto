import { invoke } from "@tauri-apps/api/core";
import type { BaseItemDto, ItemsResponse, Session, ServerInfo } from "./types";

export const api = {
  platformInfo: () =>
    invoke<{ platform: string; effect: "acrylic" | "mica" | "vibrancy" | "none" }>(
      "platform_info",
    ),
  probeServer: (url: string) => invoke<ServerInfo>("jf_probe_server", { url }),
  login: (url: string, username: string, password: string) =>
    invoke<Session>("jf_login", { url, username, password }),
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
  seasons: (seriesId: string) => invoke<ItemsResponse>("jf_seasons", { seriesId }),
  item: (itemId: string) => invoke<BaseItemDto>("jf_get_item", { itemId }),
  episodes: (seriesId: string, seasonId?: string, start = 0, limit = 100) =>
    invoke<ItemsResponse>("jf_episodes", { seriesId, seasonId, start, limit }),
  resume: (limit = 20) => invoke<ItemsResponse>("jf_resume", { limit }),
  imageUrl: (itemId: string, tag: string, width = 400, imageType?: string) =>
    invoke<string>("jf_image_url", { itemId, tag, width, imageType }),
  playerOpen: (itemId: string) =>
    invoke<{ positionTicks: number }>("player_open", { itemId }),
  playerPending: () => invoke<string | null>("player_pending"),
  playerSetPause: (pause: boolean) => invoke<void>("player_set_pause", { pause }),
  playerSeek: (seconds: number) => invoke<void>("player_seek", { seconds }),
  playerSetVolume: (volume: number) => invoke<void>("player_set_volume", { volume }),
  playerStop: () => invoke<void>("player_stop"),
  playerSet: (key: string, value: string) => invoke<void>("player_set", { key, value }),
  playerGet: (key: string) => invoke<string | null>("player_get", { key }),
  playerTrack: () => invoke<void>("player_track"),
  playerShowHost: (show: boolean) => invoke<void>("player_show_host", { show }),
};
