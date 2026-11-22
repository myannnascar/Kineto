//! Types mirror the Jellyfin server DTOs 1:1 (PascalCase).
//! Classification is 100% server-defined: never infer Type locally.

export interface BaseItemDto {
  Id: string;
  Name: string;
  Type: string; // Movie | Episode | Series | Audio | BoxSet | ... (server value)
  ServerId?: string;
  IndexNumber?: number;
  ParentId?: string;
  ParentPrimaryImageTag?: string;
  SeriesName?: string;
  SeriesId?: string;
  ProductionYear?: number;
  CommunityRating?: number;
  RunTimeTicks?: number;
  Overview?: string;
  ImageTags: Record<string, string>;
  UserData?: { Played: boolean; PlaybackPositionTicks?: number };
  CollectionType?: string; // only on views: movies | tv | boxsets | music | ...
  PrimaryImageAspectRatio?: number;
}

export interface ItemsResponse {
  Items: BaseItemDto[];
  TotalRecordCount: number;
  StartIndex: number;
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
