//! Models mirror the Jellyfin DTOs as-is (PascalCase JSON) so the frontend
//! consumes exactly what the server defines — no local re-typing.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct BaseItemDto {
    pub id: String,
    pub name: String,
    #[serde(rename = "Type")]
    pub item_type: String,
    /// M9: requested via `fields=DisplayTitle,Genres,OfficialRating,DateCreated`.
    #[serde(default)]
    pub display_title: Option<String>,
    #[serde(default)]
    pub genres: Option<Vec<String>>,
    #[serde(default)]
    pub official_rating: Option<String>,
    #[serde(default)]
    pub date_created: Option<String>,
    #[serde(default)]
    pub server_id: Option<String>,
    #[serde(default)]
    pub index_number: Option<i64>,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub parent_primary_image_tag: Option<String>,
    #[serde(default)]
    pub series_name: Option<String>,
    #[serde(default)]
    pub series_id: Option<String>,
    #[serde(default)]
    pub production_year: Option<i64>,
    #[serde(default)]
    pub community_rating: Option<f64>,
    #[serde(default)]
    pub run_time_ticks: Option<i64>,
    #[serde(default)]
    pub overview: Option<String>,
    #[serde(default)]
    pub image_tags: HashMap<String, String>,
    /// Jellyfin stores backdrop tags here, NOT in ImageTags["Backdrop"].
    /// Without this field the detail hero silently falls back to the 2:3 poster.
    #[serde(default)]
    pub backdrop_image_tags: Vec<String>,
    /// Raw People[] from `fields=People` (cast/crew section on the detail page).
    #[serde(default)]
    pub people: Option<Vec<serde_json::Value>>,
    /// Raw Studios[] / ExternalUrls[] from `fields=Studios,ExternalUrls`.
    #[serde(default)]
    pub studios: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub external_urls: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub user_data: Option<UserData>,
    /// 统计面板用（fields=MediaSources,MediaStreams）：故意 **raw 透传**——不建模
    /// 几十个字段，前端按 PascalCase 直取（铁律 4）。
    #[serde(default)]
    pub media_streams: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub media_sources: Option<Vec<serde_json::Value>>,
    /// Only present on library views; the server decides library kind.
    #[serde(default)]
    pub collection_type: Option<String>,
    #[serde(default)]
    #[serde(rename = "PrimaryImageAspectRatio")]
    pub primary_image_aspect_ratio: Option<f64>,
    /// Chapter markers — only present when requested (`fields=Chapters`,
    /// jf_get_item does so for the player's progress-bar ticks, M3-7).
    #[serde(default)]
    pub chapters: Option<Vec<ChapterInfo>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ChapterInfo {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub start_position_ticks: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct UserData {
    #[serde(default)]
    pub played: bool,
    #[serde(default)]
    pub playback_position_ticks: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ItemsResponse {
    pub items: Vec<BaseItemDto>,
    pub total_record_count: i64,
    pub start_index: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ViewsResponse {
    pub items: Vec<BaseItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AuthResult {
    pub user: AuthenticateUserByNameUser,
    pub access_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AuthenticateUserByNameUser {
    pub id: String,
    pub name: String,
}

/// Response of `GET /` (public server info; may be hidden by server config).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ServerInfo {
    #[serde(default)]
    pub server_name: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}
