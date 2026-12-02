//! Types mirror the Jellyfin server DTOs 1:1 (PascalCase).
//! Classification is 100% server-defined: never infer Type locally.

export interface UserItemData {
  Played: boolean;
  PlaybackPositionTicks?: number;
}

export interface BaseItemDto {
  Id: string;
  Name: string;
  /// M9: requested via `fields=DisplayTitle,Genres,OfficialRating,DateCreated`.
  DisplayTitle?: string;
  Genres?: string[];
  OfficialRating?: string;
  DateCreated?: string;
  Type: string; // Movie | Episode | Series | Audio | BoxSet | ... (server value)
  // fields=MediaSources,MediaStreams 时返回（统计面板权威数据，PascalCase 透传）。
  MediaStreams?: MediaStreamDto[];
  MediaSources?: MediaSourceDto[];
  ServerId?: string;
  IndexNumber?: number;
  ParentId?: string;
  ParentPrimaryImageTag?: string;
  SeriesName?: string;
  SeriesId?: string;
  SeasonId?: string; // Episode：所属季 Id（M3-6 连播找同季下一集）
  ParentIndexNumber?: number; // Episode：所属季号（跨季连播用）
  ProductionYear?: number;
  CommunityRating?: number;
  RunTimeTicks?: number;
  Width?: number; // video pixel size (PiP aspect hint, M4-4)
  Height?: number;
  Overview?: string;
  ImageTags: Record<string, string>;
  /// 服务器把 backdrop tag 放在这里，ImageTags["Backdrop"] 通常不存在。
  BackdropImageTags?: string[];
  /// jf_get_item?fields=People 返回的演职人员（PascalCase 透传）。
  People?: { Name?: string; Role?: string; Type?: string; PrimaryImageTag?: string }[];
  /// jf_get_item?fields=Studios,ExternalUrls（PascalCase 透传）。
  Studios?: { Name?: string; Id?: string }[];
  ExternalUrls?: { Name?: string; Url?: string }[];
  UserData?: UserItemData;
  CollectionType?: string; // only on views: movies | tv | boxsets | music | ...
  PrimaryImageAspectRatio?: number;
  // 仅 jf_get_item 请求（fields=Chapters，OpenAPI ItemFields=Chapters）：进度条章节刻度
  Chapters?: { Name?: string; StartPositionTicks: number }[];
}

export interface ItemsResponse {
  Items: BaseItemDto[];
  TotalRecordCount: number;
  StartIndex: number;
}

// MediaStream/MediaSource 关键字段子集（PascalCase 与服务器 1:1，统计面板用）。
export interface MediaStreamDto {
  Index: number;
  Type: string; // Video | Audio | Subtitle
  Codec?: string;
  Profile?: string;
  Bitrate?: number; // bit/s
  Width?: number;
  Height?: number;
  PixelFormat?: string;
  BitDepth?: number;
  AverageFrameRate?: number;
  RealFrameRate?: number;
  SampleRate?: number;
  Channels?: number;
  ChannelLayout?: string; // 如 "5.1(side)"
  VideoRange?: string; // SDR | HDR | Unknown
  Language?: string;
  Title?: string;
  DisplayTitle?: string;
}

export interface MediaSourceDto {
  Id: string;
  Container?: string; // mkv / mp4 …
  Size?: number; // bytes
  Bitrate?: number; // bit/s（整体）
  FormatName?: string;
}

export interface Session {
  serverUrl: string;
  userId: string;
  username: string;
  accessToken: string;
}

export interface ServerInfo {
  ServerName?: string;
  Version?: string;
}

// player_sub_adj_get/set 的客户端自有 DTO（M3-4，非服务器 DTO）：
// 直接映射 mpv sub-delay(ms)/sub-font-size/sub-pos/sub-color/sub-border-color/sub-back-color。
// 颜色为 mpv 色串：#RRGGBB 或 name|alpha（alpha 0=全透明，255=不透明）。
export interface SubAdj {
  delayMs: number;
  fontSize: number;
  pos: number;
  color: string;
  borderColor: string;
  backColor: string;
}

// player_audio_tracks 的客户端自有 DTO（非服务器 DTO，camelCase 刻意为之）：
// aid = mpv 音轨 id（player_set("aid") 的值），index = Jellyfin MediaStream Index。
export interface AudioTrackChoice {
  aid: number;
  index: number | null;
  lang: string | null;
  title: string | null;
  name: string;
  default: boolean;
  selected: boolean;
  codec: string | null;
}

// player_subtitle_tracks 的客户端自有 DTO：index = Jellyfin MediaStream Index
// （选择字幕用它），aid = mpv sid（外挂未加载前为 null）。
export interface SubtitleTrackChoice {
  index: number;
  name: string;
  lang: string | null;
  forced: boolean;
  default: boolean;
  external: boolean;
  aid: number | null;
  selected: boolean;
}
