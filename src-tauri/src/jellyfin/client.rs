use crate::jellyfin::models::{AuthResult, ItemsResponse, ServerInfo, ViewsResponse};
use reqwest::header::{HeaderMap, HeaderValue};

pub const CLIENT_NAME: &str = "Kineto";
pub const CLIENT_VERSION: &str = "0.1.0";
/// M9: extra ItemFields for homepage metadata (official OpenAPI `fields` param).
const ITEM_FIELDS: &str = "PrimaryImageAspectRatio,Overview,CommunityRating,DisplayTitle,Genres,OfficialRating,DateCreated";

#[derive(Clone)]
pub struct Client {
    pub http: reqwest::Client,
    pub base: String,
    pub token: Option<String>,
    pub device_id: String,
}

/// Item facts needed to start playback correctly (see `Client::item_meta`).
pub struct ItemMeta {
    pub width: i64,
    pub height: i64,
    pub runtime_ticks: i64,
    pub resume_ticks: i64,
    pub played: bool,
    /// Server-authoritative audio streams (Index ascending = container order).
    pub audio_streams: Vec<AudioStream>,
    /// Server-authoritative subtitle streams (Index ascending; internal ones
    /// pair by ordinal with mpv's sub tracks, external ones need `sub-add`).
    pub sub_streams: Vec<SubStream>,
}

/// One subtitle MediaStream. `external` = file next to the video, NOT inside
/// the container: mpv cannot see it, it must be fetched via the server's
/// Subtitles endpoint and handed to `sub-add`.
#[derive(Clone)]
pub struct SubStream {
    pub index: i64,
    pub language: Option<String>,
    pub title: Option<String>,
    /// Server-computed UI name (e.g. 「未定义 - 默认 - ASS」) — exactly what
    /// Jellyfin's own web player shows in its subtitle menu; the subtitle
    /// picker displays it verbatim (用户约定 2026-11-24：不得自造/重编码名字).
    pub display_title: Option<String>,
    pub default: bool,
    pub forced: bool,
    pub external: bool,
    pub codec: Option<String>,
}

/// One audio MediaStream as the server describes it (naming authority for the
/// track menu; `index` is the Jellyfin MediaStream Index, NOT an mpv aid).
#[derive(Clone)]
pub struct AudioStream {
    pub index: i64,
    pub language: Option<String>,
    pub title: Option<String>,
    pub default: bool,
    pub codec: Option<String>,
    pub channels: Option<i64>,
}

fn auth_header(device_id: &str, token: Option<&str>) -> HeaderValue {
    let device_name = crate::platform::device_name();
    let mut s = format!(
        "MediaBrowser Client=\"{CLIENT_NAME}\", Device=\"{device_name}\", DeviceId=\"{device_id}\", Version=\"{CLIENT_VERSION}\""
    );
    if let Some(t) = token {
        s.push_str(&format!(", Token=\"{t}\""));
    }
    HeaderValue::from_str(&s).expect("valid auth header")
}

fn normalize_base(url: &str) -> String {
    let url = url.trim().trim_end_matches('/');
    if url.contains("://") {
        url.to_string()
    } else {
        format!("http://{url}")
    }
}

impl Client {
    /// Unauthenticated client used to probe a server before login.
    /// `device_id` is the app-stable Jellyfin DeviceId (M4-1: persisted in
    /// kineto.json — a random one per launch accumulates devices/sessions on
    /// the server). `insecure_tls` (M4.5-4, 铁律 10：无真机样本，错误路径靠
    /// reqwest 中文报错) skips cert verification for self-signed https servers.
    pub fn anonymous(base: &str, device_id: &str, insecure_tls: bool) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .danger_accept_invalid_certs(insecure_tls)
                .build()
                .unwrap(),
            base: normalize_base(base),
            token: None,
            device_id: device_id.to_string(),
        }
    }

    fn headers(&self) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(
            "Authorization",
            auth_header(&self.device_id, self.token.as_deref()),
        );
        h
    }

    pub async fn probe(
        base: &str,
        device_id: &str,
        insecure_tls: bool,
    ) -> Result<ServerInfo, String> {
        let c = Self::anonymous(base, device_id, insecure_tls);
        // GET / returns { ServerName, Version } on default-config servers.
        if let Ok(si) = c.get::<ServerInfo>("/").await {
            return Ok(si);
        }
        c.get::<ServerInfo>("/system/info/public").await
    }

    pub async fn login(
        base: &str,
        username: &str,
        password: &str,
        device_id: &str,
        insecure_tls: bool,
    ) -> Result<Self, String> {
        let c = Self::anonymous(base, device_id, insecure_tls);
        let headers = c.headers();
        crate::dlog!(
            "[jf-login] POST {}/Users/AuthenticateByName\n  auth={:?}\n  user={username} pwlen={}",
            c.base,
            headers
                .get("Authorization")
                .map(|v| v.to_str().unwrap_or("<bad>").to_string())
                .unwrap_or_default(),
            password.len()
        );
        let resp = c
            .http
            .post(format!("{}/Users/AuthenticateByName", c.base))
            .headers(headers)
            // NOTE: the field is `Pw` per OpenAPI (AuthenticateUserByName);
            // `Password` is silently ignored (additionalProperties:false → empty pw → 401).
            .json(&serde_json::json!({ "Username": username, "Pw": password }))
            .send()
            .await
            .map_err(|e| format!("连接失败: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("登录被拒绝 ({status}): {body}"));
        }
        let res: AuthResult = resp
            .json()
            .await
            .map_err(|e| format!("登录响应解析失败: {e}"))?;
        Ok(Self {
            token: Some(res.access_token),
            ..c
        })
    }

    /// Restore a client from a persisted session.
    pub fn from_session(base: &str, token: &str, device_id: &str, insecure_tls: bool) -> Self {
        Self {
            token: Some(token.to_string()),
            ..Self::anonymous(base, device_id, insecure_tls)
        }
    }

    pub async fn me(&self) -> Result<crate::jellyfin::models::AuthenticateUserByNameUser, String> {
        self.get("/Users/Me").await
    }

    pub async fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        self.http
            .get(format!("{}{}", self.base, path))
            .headers(self.headers())
            .send()
            .await
            .map_err(|e| format!("请求失败 {path}: {e}"))?
            .error_for_status()
            .map_err(|e| format!("请求失败 {path}: {e}"))?
            .json()
            .await
            .map_err(|e| format!("响应解析失败 {path}: {e}"))
    }

    /// GET /UserViews — library list, kinds defined by server (Jellyfin 12.x path).
    pub async fn views(&self) -> Result<ViewsResponse, String> {
        self.get("/UserViews").await
    }

    pub async fn items(
        &self,
        parent_id: Option<&str>,
        include_item_types: Option<&str>,
        exclude_item_types: Option<&str>,
        recursive: bool,
        start: i64,
        limit: i64,
    ) -> Result<ItemsResponse, String> {
        let mut q = format!(
            "/Items?recursive={recursive}&startIndex={start}&limit={limit}&sortBy=SortName&sortOrder=Ascending&fields={ITEM_FIELDS}"
        );
        if let Some(p) = parent_id {
            q.push_str(&format!("&parentId={p}"));
        }
        if let Some(t) = include_item_types {
            q.push_str(&format!("&includeItemTypes={t}"));
        }
        if let Some(t) = exclude_item_types {
            q.push_str(&format!("&excludeItemTypes={t}"));
        }
        self.get(&q).await
    }

    /// M9: GET /Items sorted by DateCreated desc — the server's own "recently
    /// added" order (官方 OpenAPI: sortBy=DateCreated&sortOrder=Descending).
    pub async fn recent(
        &self,
        parent_id: Option<&str>,
        include_item_types: Option<&str>,
        exclude_item_types: Option<&str>,
        limit: i64,
    ) -> Result<ItemsResponse, String> {
        let mut q = format!(
            "/Items?recursive=true&startIndex=0&limit={limit}&sortBy=DateCreated&sortOrder=Descending&fields={ITEM_FIELDS}"
        );
        if let Some(p) = parent_id {
            q.push_str(&format!("&parentId={p}"));
        }
        if let Some(t) = include_item_types {
            q.push_str(&format!("&includeItemTypes={t}"));
        }
        if let Some(t) = exclude_item_types {
            q.push_str(&format!("&excludeItemTypes={t}"));
        }
        self.get(&q).await
    }

    /// Jellyfin 12.x: GET /Shows/{seriesId}/Seasons
    pub async fn seasons(&self, series_id: &str) -> Result<ItemsResponse, String> {
        self.get(&format!(
            "/Shows/{series_id}/Seasons?fields=Overview,PrimaryImageAspectRatio"
        ))
        .await
    }

    /// Jellyfin 12.x: GET /Shows/{seriesId}/Episodes
    pub async fn episodes(
        &self,
        series_id: &str,
        season_id: Option<&str>,
        start: i64,
        limit: i64,
    ) -> Result<ItemsResponse, String> {
        let mut q = format!(
            "/Shows/{series_id}/Episodes?fields=Overview,PrimaryImageAspectRatio&enableUserData=true&startIndex={start}&limit={limit}"
        );
        if let Some(s) = season_id {
            q.push_str(&format!("&seasonId={s}"));
        }
        self.get(&q).await
    }

    /// GET /UserItems/Resume (Jellyfin 12.x path; userId defaults to current user).
    pub async fn resume(&self, limit: i64) -> Result<ItemsResponse, String> {
        self.get(&format!(
            "/UserItems/Resume?limit={limit}&fields={ITEM_FIELDS}&mediaTypes=Video"
        ))
        .await
    }

    /// POST a JSON body expecting 204 No Content (session reporting endpoints
    /// /Sessions/Playing[,/Progress,/Stopped] answer 204 with an empty body).
    pub async fn post_empty(&self, path: &str, body: &serde_json::Value) -> Result<(), String> {
        self.http
            .post(format!("{}{}", self.base, path))
            .headers(self.headers())
            .json(body)
            .send()
            .await
            .map_err(|e| format!("请求失败 {path}: {e}"))?
            .error_for_status()
            .map_err(|e| format!("请求失败 {path}: {e}"))?;
        Ok(())
    }

    /// POST /Items/{id}/PlaybackInfo — server decides playability & resume.
    pub async fn playback_info(&self, item_id: &str) -> Result<serde_json::Value, String> {
        self.http
            .post(format!("{}/Items/{item_id}/PlaybackInfo", self.base))
            .headers(self.headers())
            .json(&serde_json::json!({ "StartTimeTicks": 0 }))
            .send()
            .await
            .map_err(|e| format!("PlaybackInfo 失败: {e}"))?
            .error_for_status()
            .map_err(|e| format!("PlaybackInfo 失败: {e}"))?
            .json()
            .await
            .map_err(|e| format!("PlaybackInfo 解析失败: {e}"))
    }

    /// Everything Kineto needs that PlaybackInfo does NOT give on Jellyfin 12.x:
    /// real video pixel size, runtime and the **resume position**. curl-verified
    /// on 12.1.0: `PlaybackInfo.PlayState` is **null** and
    /// `MediaSources[].UserData` is **null** — the only authoritative resume
    /// point is `Item.UserData.PlaybackPositionTicks`.
    pub async fn item_meta(&self, item_id: &str) -> Option<ItemMeta> {
        let v: serde_json::Value = self
            .get(&format!(
                "/Items/{item_id}?fields=MediaSources,MediaStreams"
            ))
            .await
            .ok()?;
        let ms = v.get("MediaSources")?.get(0)?;
        let gi = |v: &serde_json::Value, k: &str| v.get(k).and_then(serde_json::Value::as_i64);
        let gs = |v: &serde_json::Value, k: &str| {
            v.get(k)
                .and_then(serde_json::Value::as_str)
                .map(String::from)
        };
        let streams: Vec<serde_json::Value> = ms
            .get("MediaStreams")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        let runtime_ticks = gi(&v, "RunTimeTicks")
            .or_else(|| gi(ms, "RunTimeTicks"))
            .unwrap_or(0);
        // MediaSource dims are null on 12.x -> first video MediaStream.
        let mut width = gi(ms, "VideoWidth").unwrap_or(0);
        let mut height = gi(ms, "VideoHeight").unwrap_or(0);
        if width <= 0 || height <= 0 {
            if let Some(s) = streams
                .iter()
                .find(|s| s.get("Type").and_then(serde_json::Value::as_str) == Some("Video"))
            {
                width = gi(s, "Width").unwrap_or(0);
                height = gi(s, "Height").unwrap_or(0);
            }
        }
        // Audio streams, Index ascending (Jellyfin enumerates them in container
        // order — same order mpv's track-list reports, M3-2 pairing basis).
        let mut audio_streams: Vec<AudioStream> = streams
            .iter()
            .filter(|s| s.get("Type").and_then(serde_json::Value::as_str) == Some("Audio"))
            .map(|s| AudioStream {
                index: gi(s, "Index").unwrap_or(-1),
                language: gs(s, "Language"),
                title: gs(s, "Title"),
                default: s
                    .get("Default")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false),
                codec: gs(s, "Codec"),
                channels: gi(s, "Channels"),
            })
            .collect();
        audio_streams.sort_by_key(|a| a.index);
        let mut sub_streams: Vec<SubStream> = streams
            .iter()
            .filter(|s| s.get("Type").and_then(serde_json::Value::as_str) == Some("Subtitle"))
            .map(|s| SubStream {
                index: gi(s, "Index").unwrap_or(-1),
                language: gs(s, "Language"),
                title: gs(s, "Title"),
                display_title: gs(s, "DisplayTitle"),
                default: s
                    .get("Default")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false),
                forced: s
                    .get("Forced")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false),
                external: s
                    .get("IsExternal")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false),
                codec: gs(s, "Codec"),
            })
            .collect();
        sub_streams.sort_by_key(|s| s.index);
        let ud = v.get("UserData");
        Some(ItemMeta {
            width,
            height,
            runtime_ticks,
            resume_ticks: ud.and_then(|u| gi(u, "PlaybackPositionTicks")).unwrap_or(0),
            played: ud
                .and_then(|u| u.get("Played").and_then(serde_json::Value::as_bool))
                .unwrap_or(false),
            audio_streams,
            sub_streams,
        })
    }

    /// Authoritative video pixel size for window sizing (kept for callers that
    /// only need the resolution).
    pub async fn video_size(&self, item_id: &str) -> Option<(i64, i64)> {
        let m = self.item_meta(item_id).await?;
        if m.width > 0 && m.height > 0 {
            Some((m.width, m.height))
        } else {
            None
        }
    }

    /// Direct-play stream URL (Static = no server-side remux/transcode).
    pub fn stream_url(&self, item_id: &str, media_source_id: &str) -> String {
        let key = self.token.clone().unwrap_or_default();
        format!(
            "{}/Videos/{}/stream?Static=true&MediaSourceId={}&api_key={}",
            self.base, item_id, media_source_id, key
        )
    }

    /// HLS playlist URL — the fallback when a source cannot be direct-played
    /// (M4-3). NOT in the official OpenAPI (dynamic HLS route), live-verified on
    /// 12.1.0: `/Videos/{itemId}/master.m3u8?MediaSourceId=&PlaySessionId=&ApiKey=`
    /// -> 200 `application/vnd.apple.mpegurl` whose variants point at
    /// `main.m3u8?...` (relative, so mpv resolves them against this URL) and
    /// whose segment links carry the same query (auth survives the chain).
    ///
    /// GOTCHA (curl-proven): the m3u8 endpoints authorize the query token as
    /// `ApiKey`/`apikey` and answer **401** for `api_key` — unlike the direct
    /// `/Videos/{id}/stream` endpoint, which wants `api_key`. mpv cannot send
    /// headers, so the query form is the only option.
    /// `maxStreamingBitrate` MUST be passed high: the server otherwise defaults
    /// to 640 kbps and happily downscales a 4K remux.
    pub fn hls_url(
        &self,
        item_id: &str,
        media_source_id: &str,
        play_session_id: Option<&str>,
        max_bitrate: Option<i64>,
    ) -> String {
        let key = self.token.clone().unwrap_or_default();
        let mut q = format!(
            "MediaSourceId={media_source_id}&ApiKey={key}&MaxStreamingBitrate={}",
            max_bitrate.unwrap_or(200_000_000).max(1_000_000)
        );
        if let Some(p) = play_session_id {
            q.push_str(&format!("&PlaySessionId={p}"));
        }
        format!("{}/Videos/{item_id}/master.m3u8?{q}", self.base)
    }

    /// Server-converted subtitle stream (OpenAPI
    /// /Videos/{itemId}/{mediaSourceId}/Subtitles/{streamIndex}/{ticks}/{format})
    /// — the only way to reach EXTERNAL subtitle files mpv cannot load itself.
    pub fn subtitle_url(&self, item_id: &str, media_source_id: &str, index: i64) -> String {
        let key = self.token.clone().unwrap_or_default();
        format!(
            "{}/Videos/{}/{}/Subtitles/{}/0/Stream.srt?api_key={}",
            self.base, item_id, media_source_id, index, key
        )
    }

    /// Image URL consumable by <img>: api_key goes in query (header impossible there).
    pub fn image_url(&self, item_id: &str, image_type: &str, tag: &str, width: i64) -> String {
        let base = format!(
            "{}/Items/{}/Images/{image_type}?maxWidth={width}&quality=90&tag={tag}",
            self.base, item_id
        );
        match &self.token {
            Some(t) => format!("{base}&api_key={t}"),
            None => base,
        }
    }
}
