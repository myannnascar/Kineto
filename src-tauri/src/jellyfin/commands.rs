use crate::AppState;
use crate::jellyfin::models::{BaseItemDto, ItemsResponse, ServerInfo};
use crate::jellyfin::{Client, store::Session};
use tauri::State;

fn save_store(app: &State<'_, AppState>) {
    let store = app.store.lock().unwrap();
    store.save(&app.config_dir);
}

/// M4-1: the DeviceId sent in every auth header is persisted (a random one per
/// launch makes the server accumulate a new device/session forever).
fn device_id(app: &State<'_, AppState>) -> String {
    app.store.lock().unwrap().device_id.clone()
}

/// M4.5-4: self-signed https 「忽略证书」开关（持久化在 kineto.json）。
fn insecure_tls(app: &State<'_, AppState>) -> bool {
    app.store.lock().unwrap().insecure_tls
}

#[tauri::command]
pub fn jf_get_insecure(app: State<'_, AppState>) -> bool {
    insecure_tls(&app)
}

/// M4.5+ UI 重设：侧边栏账户菜单需要已存服务器列表（连接页登录成功时
/// 会自动追加，见 jf_login）。
#[tauri::command]
pub fn jf_servers(app: State<'_, AppState>) -> Vec<crate::jellyfin::store::ServerEntry> {
    app.store.lock().unwrap().servers.clone()
}

#[tauri::command]
pub fn jf_set_insecure(on: bool, app: State<'_, AppState>) -> Result<(), String> {
    app.store.lock().unwrap().insecure_tls = on;
    save_store(&app);
    Ok(())
}

#[tauri::command]
pub async fn jf_probe_server(url: String, app: State<'_, AppState>) -> Result<ServerInfo, String> {
    Client::probe(&url, &device_id(&app), insecure_tls(&app)).await
}

#[tauri::command]
pub async fn jf_login(
    url: String,
    username: String,
    password: String,
    // 编辑服务器（改地址/密码）：登录成功后用新条目替换这个旧 url 的条目，
    // 并删旧地址的保险库 token（地址变了时）。普通登录传 None。
    replace_url: Option<String>,
    app: State<'_, AppState>,
) -> Result<Session, String> {
    let did = device_id(&app);
    let client = Client::login(&url, &username, &password, &did, insecure_tls(&app)).await?;
    let info = Client::probe(&url, &did, insecure_tls(&app))
        .await
        .unwrap_or(ServerInfo {
            server_name: None,
            version: None,
        });
    let base = client.base.clone();
    let token = client.token.clone().unwrap();
    let me = client.me().await?;

    let mut session = Session {
        server_url: base,
        user_id: me.id,
        username: me.name,
        access_token: token,
    };
    {
        let mut store = app.store.lock().unwrap();
        let name = info.server_name.unwrap_or_else(|| "Jellyfin".into());
        // 编辑模式：成功才替换旧条目（失败时旧会话/旧条目原样保留）。
        if let Some(old) = replace_url.as_deref() {
            store.servers.retain(|s| s.url != old);
            if old != session.server_url {
                crate::platform::credential_delete(&crate::jellyfin::store::token_target(old));
            }
        }
        match store
            .servers
            .iter_mut()
            .find(|s| s.url == session.server_url)
        {
            Some(e) => {
                e.name = name;
                e.username = session.username.clone();
            }
            None => store.servers.push(crate::jellyfin::store::ServerEntry {
                url: session.server_url.clone(),
                name,
                username: session.username.clone(),
            }),
        }
        store.session = Some(session.clone());
    }
    *app.client.lock().unwrap() = Some(client);
    save_store(&app);
    // The webview has no business holding the access token (every request goes
    // through the Rust client, M4-2) — hand back the session without it.
    session.access_token = String::new();
    Ok(session)
}

#[tauri::command]
pub async fn jf_restore(app: State<'_, AppState>) -> Result<Option<Session>, String> {
    let session = app.store.lock().unwrap().session.clone();
    let Some(mut s) = session else {
        return Ok(None);
    };
    let client = Client::from_session(
        &s.server_url,
        &s.access_token,
        &device_id(&app),
        insecure_tls(&app),
    );
    // Validate token by hitting an authed endpoint.
    match client.views().await {
        Ok(_) => {
            *app.client.lock().unwrap() = Some(client);
            s.access_token = String::new();
            Ok(Some(s))
        }
        Err(_) => Ok(None),
    }
}

#[tauri::command]
pub fn jf_logout(app: State<'_, AppState>) -> Result<(), String> {
    *app.client.lock().unwrap() = None;
    // Also removes the token from the OS vault (M4-2).
    app.store.lock().unwrap().clear_session();
    save_store(&app);
    Ok(())
}

/// 账户菜单切服务器：该服务器在保险库里存过 token → 直接验证并切换，
/// 不再要求帐密（老服务器 token 留在保险库，切回同样免登录）。
/// Ok(None) = 没存凭据/token 失效/暂时不可达 → 前端退回预填连接页；
/// **不删**保险库条目（可能只是暂时离线）。
#[tauri::command]
pub async fn jf_switch_server(
    url: String,
    app: State<'_, AppState>,
) -> Result<Option<Session>, String> {
    let known = app
        .store
        .lock()
        .unwrap()
        .servers
        .iter()
        .any(|s| s.url == url);
    if !known {
        return Err("服务器不在已保存列表中".into());
    }
    if url == current_server_url(&app) {
        return Err("已经在该服务器上".into());
    }
    // 正在播放时不能换服务器：PlaybackInfo/Progress 上报还挂在旧 client 上。
    if app.session.lock().unwrap().is_some() {
        return Err("正在播放，请先关闭播放器再切换服务器".into());
    }
    let Some(token) = crate::platform::credential_load(&crate::jellyfin::store::token_target(&url))
    else {
        return Ok(None);
    };
    let client = Client::from_session(&url, &token, &device_id(&app), insecure_tls(&app));
    if client.views().await.is_err() {
        return Ok(None);
    }
    let me = client.me().await?;
    let mut session = Session {
        server_url: url.clone(),
        user_id: me.id,
        username: me.name.clone(),
        access_token: token,
    };
    {
        let mut store = app.store.lock().unwrap();
        if let Some(e) = store.servers.iter_mut().find(|s| s.url == url) {
            e.username = me.name;
        }
        store.session = Some(session.clone());
    }
    *app.client.lock().unwrap() = Some(client);
    save_store(&app);
    session.access_token = String::new();
    Ok(Some(session))
}

fn current_server_url(app: &State<'_, AppState>) -> String {
    app.store
        .lock()
        .unwrap()
        .session
        .as_ref()
        .map(|s| s.server_url.clone())
        .unwrap_or_default()
}

/// 删除一台已存服务器：条目 + 它的保险库 token 一起清。删的是当前登录
/// 服务器时连带退出登录（前端按退出后的 UI 流程走）。
#[tauri::command]
pub fn jf_remove_server(url: String, app: State<'_, AppState>) -> Result<bool, String> {
    let was_current = current_server_url(&app) == url;
    if was_current && app.session.lock().unwrap().is_some() {
        return Err("正在播放，请先关闭播放器再删除当前服务器".into());
    }
    {
        let mut store = app.store.lock().unwrap();
        store.servers.retain(|s| s.url != url);
        if was_current {
            store.clear_session(); // 同时清会话 + 删保险库 token
        } else {
            crate::platform::credential_delete(&crate::jellyfin::store::token_target(&url));
        }
    }
    if was_current {
        *app.client.lock().unwrap() = None;
    }
    save_store(&app);
    Ok(was_current)
}

#[tauri::command]
pub async fn jf_views(app: State<'_, AppState>) -> Result<Vec<BaseItemDto>, String> {
    let client = app.client.lock().unwrap().clone().ok_or("未登录")?;
    Ok(client.views().await?.items)
}

#[tauri::command]
pub async fn jf_items(
    parent_id: Option<String>,
    include_item_types: Option<String>,
    exclude_item_types: Option<String>,
    start: i64,
    limit: i64,
    app: State<'_, AppState>,
) -> Result<ItemsResponse, String> {
    let client = app.client.lock().unwrap().clone().ok_or("未登录")?;
    client
        .items(
            parent_id.as_deref(),
            include_item_types.as_deref(),
            exclude_item_types.as_deref(),
            true,
            start,
            limit,
        )
        .await
}

/// M9: 首页「最近添加」行——服务器按 DateCreated 倒序，分类仍由服务器决定。
#[tauri::command]
pub async fn jf_recent(
    parent_id: Option<String>,
    include_item_types: Option<String>,
    exclude_item_types: Option<String>,
    limit: i64,
    app: State<'_, AppState>,
) -> Result<ItemsResponse, String> {
    let client = app.client.lock().unwrap().clone().ok_or("未登录")?;
    client
        .recent(
            parent_id.as_deref(),
            include_item_types.as_deref(),
            exclude_item_types.as_deref(),
            limit,
        )
        .await
}

#[tauri::command]
pub async fn jf_seasons(
    series_id: String,
    app: State<'_, AppState>,
) -> Result<ItemsResponse, String> {
    let client = app.client.lock().unwrap().clone().ok_or("未登录")?;
    client.seasons(&series_id).await
}

#[tauri::command]
pub async fn jf_get_item(item_id: String, app: State<'_, AppState>) -> Result<BaseItemDto, String> {
    let client = app.client.lock().unwrap().clone().ok_or("未登录")?;
    // Chapters = 进度条章节刻度（M3-7）；MediaStreams/MediaSources = 统计面板的
    // 权威媒体信息（码率/像素格式/位深/声道等，用户 2026-11-24：服务器能拿到的
    // 就用服务器）。
    client
        .get(&format!(
            "/Items/{item_id}?fields=Chapters,MediaSources,MediaStreams,People,Studios,ExternalUrls"
        ))
        .await
}

#[tauri::command]
pub async fn jf_episodes(
    series_id: String,
    season_id: Option<String>,
    start: i64,
    limit: i64,
    app: State<'_, AppState>,
) -> Result<ItemsResponse, String> {
    let client = app.client.lock().unwrap().clone().ok_or("未登录")?;
    client
        .episodes(&series_id, season_id.as_deref(), start, limit)
        .await
}

#[tauri::command]
pub async fn jf_resume(limit: i64, app: State<'_, AppState>) -> Result<ItemsResponse, String> {
    let client = app.client.lock().unwrap().clone().ok_or("未登录")?;
    client.resume(limit).await
}

#[tauri::command]
pub fn jf_image_url(
    item_id: String,
    tag: String,
    width: i64,
    image_type: Option<String>,
    app: State<'_, AppState>,
) -> Result<String, String> {
    let client = app.client.lock().unwrap().clone().ok_or("未登录")?;
    Ok(client.image_url(
        &item_id,
        &image_type.unwrap_or_else(|| "Primary".into()),
        &tag,
        width,
    ))
}
