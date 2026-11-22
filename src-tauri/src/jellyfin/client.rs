use crate::jellyfin::models::{AuthResult, ItemsResponse, ServerInfo, ViewsResponse};
use reqwest::header::{HeaderMap, HeaderValue};

pub const CLIENT_NAME: &str = "Kineto";
pub const CLIENT_VERSION: &str = "0.1.0";

#[derive(Clone)]
pub struct Client {
    pub http: reqwest::Client,
    pub base: String,
    pub token: Option<String>,
    pub device_id: String,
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
    pub fn anonymous(base: &str) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .unwrap(),
            base: normalize_base(base),
            token: None,
            device_id: uuid::Uuid::new_v4().to_string(),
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

    pub async fn probe(base: &str) -> Result<ServerInfo, String> {
        let c = Self::anonymous(base);
        // GET / returns { ServerName, Version } on default-config servers.
        if let Ok(si) = c.get::<ServerInfo>("/").await {
            return Ok(si);
        }
        c.get::<ServerInfo>("/system/info/public").await
    }

    pub async fn login(base: &str, username: &str, password: &str) -> Result<Self, String> {
        let c = Self::anonymous(base);
        let headers = c.headers();
        eprintln!(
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
    pub fn from_session(base: &str, token: &str) -> Self {
        Self {
            token: Some(token.to_string()),
            ..Self::anonymous(base)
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
            "/Items?recursive={recursive}&startIndex={start}&limit={limit}&sortBy=SortName&sortOrder=Ascending&fields=PrimaryImageAspectRatio,Overview,CommunityRating"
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
            "/UserItems/Resume?limit={limit}&fields=PrimaryImageAspectRatio,Overview&mediaTypes=Video"
        ))
        .await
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

    /// Authoritative video pixel size for window sizing. Jellyfin 12 returns
    /// VideoWidth/Height = null in PlaybackInfo, so read the first Video
    /// *MediaStream* (verified against 12.1.0 with curl).
    pub async fn video_size(&self, item_id: &str) -> Option<(i64, i64)> {
        let v: serde_json::Value = self
            .get(&format!("/Items/{item_id}?fields=MediaSources,MediaStreams"))
            .await
            .ok()?;
        let ms = v.get("MediaSources")?.get(0)?;
        let direct = || -> Option<(i64, i64)> {
            let w = ms.get("VideoWidth")?.as_i64()?;
            let h = ms.get("VideoHeight")?.as_i64()?;
            (w > 0 && h > 0).then_some((w, h))
        };
        if let s @ Some(_) = direct() {
            return s;
        }
        ms.get("MediaStreams")?
            .as_array()?
            .iter()
            .find(|s| s.get("Type").and_then(serde_json::Value::as_str) == Some("Video"))
            .and_then(|s| Some((s.get("Width")?.as_i64()?, s.get("Height")?.as_i64()?)))
            .filter(|(w, h)| *w > 0 && *h > 0)
    }

    /// Direct-play stream URL (Static = no server-side remux/transcode).
    pub fn stream_url(&self, item_id: &str, media_source_id: &str) -> String {
        let key = self.token.clone().unwrap_or_default();
        format!(
            "{}/Videos/{}/stream?Static=true&MediaSourceId={}&api_key={}",
            self.base, item_id, media_source_id, key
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
