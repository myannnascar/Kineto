use crate::AppState;
use crate::jellyfin::models::{BaseItemDto, ItemsResponse, ServerInfo};
use crate::jellyfin::{Client, store::Session};
use tauri::State;

fn save_store(app: &State<'_, AppState>) {
    let store = app.store.lock().unwrap();
    store.save(&app.config_dir);
}

#[tauri::command]
pub async fn jf_probe_server(url: String) -> Result<ServerInfo, String> {
    Client::probe(&url).await
}

#[tauri::command]
pub async fn jf_login(
    url: String,
    username: String,
    password: String,
    app: State<'_, AppState>,
) -> Result<Session, String> {
    let client = Client::login(&url, &username, &password).await?;
    let info = Client::probe(&url).await.unwrap_or(ServerInfo {
        server_name: None,
        version: None,
    });
    let base = client.base.clone();
    let token = client.token.clone().unwrap();
    let me = client.me().await?;

    let session = Session {
        server_url: base,
        user_id: me.id,
        username: me.name,
        access_token: token,
    };
    {
        let mut store = app.store.lock().unwrap();
        let name = info.server_name.unwrap_or_else(|| "Jellyfin".into());
        if !store.servers.iter().any(|s| s.url == session.server_url) {
            store.servers.push(crate::jellyfin::store::ServerEntry {
                url: session.server_url.clone(),
                name,
            });
        }
        store.session = Some(session.clone());
    }
    *app.client.lock().unwrap() = Some(client);
    save_store(&app);
    Ok(session)
}

#[tauri::command]
pub async fn jf_restore(app: State<'_, AppState>) -> Result<Option<Session>, String> {
    let session = app.store.lock().unwrap().session.clone();
    let Some(s) = session else { return Ok(None) };
    let client = Client::from_session(&s.server_url, &s.access_token);
    // Validate token by hitting an authed endpoint.
    match client.views().await {
        Ok(_) => {
            *app.client.lock().unwrap() = Some(client);
            Ok(Some(s))
        }
        Err(_) => Ok(None),
    }
}

#[tauri::command]
pub fn jf_logout(app: State<'_, AppState>) -> Result<(), String> {
    *app.client.lock().unwrap() = None;
    app.store.lock().unwrap().session = None;
    save_store(&app);
    Ok(())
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
    client.get(&format!("/Items/{item_id}")).await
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
