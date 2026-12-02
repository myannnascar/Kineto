//! Playback session state machine. The server is the single source of truth
//! for watch progress (铁律 3), so progress sync across devices is free.
//!
//! Flow: POST /Items/{id}/PlaybackInfo (resume) -> mpv `start` ->
//! POST /Sessions/Playing -> POST /Sessions/Playing/Progress every 5s ->
//! POST /Sessions/Playing/Stopped (close / switch item / eof-reached).
//!
//! Body shapes verified against Jellyfin 12 OpenAPI + live 12.1.0 curl probe:
//!  * PlaybackStartInfo / PlaybackProgressInfo use **PositionTicks**.
//!  * PlaybackStopInfo also uses **PositionTicks** (12.x has NO
//!    `PlayedPositionTicks` — older docs mention it, do not send it).
//!  * All three return 204 No Content; Progress already persists
//!    UserData.PlaybackPositionTicks, so a crash loses at most 5s.
use crate::AppState;
use crate::jellyfin::Client;
use serde_json::{Value, json};
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub const PROGRESS_INTERVAL_SECS: u64 = 5;

/// One playback session (the item currently reported to the server).
#[derive(Clone)]
pub struct Session {
    pub item_id: String,
    pub media_source_id: String,
    /// Opaque id handed out by PlaybackInfo; echoes back for correlation.
    pub play_session_id: Option<String>,
    pub can_seek: bool,
}

/// Snapshot of the player state that the server cares about.
#[derive(Clone, Default)]
pub struct PlayerState {
    pub ticks: i64,
    pub paused: bool,
    pub muted: bool,
    pub volume: i32,
    pub aid: Option<i64>,
    pub sid: Option<i64>,
}

fn mpv_str(state: &AppState, key: &str) -> Option<String> {
    let mut guard = state.player.lock().unwrap();
    guard.as_mut().and_then(|p| p.get_string(key))
}

fn mpv_num(state: &AppState, key: &str) -> Option<f64> {
    mpv_str(state, key).and_then(|v| v.trim().parse::<f64>().ok())
}

/// mpv track ids ("no" when disabled) parsed to i64 — NOT Jellyfin indexes.
fn mpv_index(state: &AppState, key: &str) -> Option<i64> {
    mpv_str(state, key).and_then(|v| v.trim().parse::<i64>().ok())
}

/// mpv aid/sid -> Jellyfin MediaStream Index for the server report. The maps
/// are filled by the M3-2/M3-3 track pairing; until then report the raw id
/// (harmless: servers only display it, and direct-play order usually
/// coincides — but never rely on that once menus have been opened).
fn jf_stream_index(state: &AppState, key: &str) -> Option<i64> {
    let raw = mpv_index(state, key)?;
    let is_sub = key == "sid";
    let empty = if is_sub {
        state.sub_map.lock().unwrap().is_empty()
    } else {
        state.track_map.lock().unwrap().is_empty()
    };
    if empty {
        if is_sub {
            crate::player::commands::refresh_sub_map(state);
        } else {
            crate::player::commands::refresh_track_map(state);
        }
    }
    if is_sub {
        let m = state.sub_map.lock().unwrap();
        Some(*m.get(&raw).unwrap_or(&raw))
    } else {
        let m = state.track_map.lock().unwrap();
        Some(*m.get(&raw).unwrap_or(&raw))
    }
}

pub fn player_state(state: &AppState) -> PlayerState {
    PlayerState {
        ticks: (mpv_num(state, "time-pos").unwrap_or(0.0).max(0.0) * 1e7) as i64,
        paused: mpv_str(state, "pause").as_deref() == Some("yes"),
        muted: mpv_str(state, "mute").as_deref() == Some("yes"),
        volume: mpv_num(state, "volume").unwrap_or(100.0).clamp(0.0, 100.0) as i32,
        aid: jf_stream_index(state, "aid"),
        sid: jf_stream_index(state, "sid"), // "no" -> None -> field omitted
    }
}

fn state_body(sess: &Session, st: &PlayerState) -> Value {
    let mut b = json!({
        "ItemId": sess.item_id,
        "MediaSourceId": sess.media_source_id,
        "CanSeek": sess.can_seek,
        "PlayMethod": "DirectPlay",
        "PositionTicks": st.ticks,
        "IsPaused": st.paused,
        "IsMuted": st.muted,
        "VolumeLevel": st.volume,
    });
    if let Some(p) = &sess.play_session_id {
        b["PlaySessionId"] = json!(p);
    }
    if let Some(a) = st.aid {
        b["AudioStreamIndex"] = json!(a);
    }
    if let Some(s) = st.sid {
        b["SubtitleStreamIndex"] = json!(s);
    }
    b
}

fn post(client: Client, path: &'static str, body: Value) {
    tauri::async_runtime::spawn(async move {
        if let Err(e) = client.post_empty(path, &body).await {
            eprintln!("[session] {path}: {e}");
        }
    });
}

/// PlaybackStopped deserves better than a spawned future: when the player
/// window is the LAST one, the process exits right after the window event and
/// the future would be dropped (progress lost). So it goes to a worker thread
/// that finishes the request, and `flush_pending` waits for it on exit.
fn post_blocking(state: &AppState, client: Client, body: Value, item_id: String, ticks: i64) {
    let app = state.app_handle.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let r =
            tauri::async_runtime::block_on(client.post_empty("/Sessions/Playing/Stopped", &body));
        if let Err(e) = r {
            eprintln!("[session] /Sessions/Playing/Stopped: {e}");
        }
        // Notify the UI only after the server saw it, so the refetch that
        // follows reads the final state (Played / cleared resume).
        use tauri::Emitter;
        let _ = app.emit(
            "session-changed",
            json!({ "itemId": item_id, "positionTicks": ticks }),
        );
        let _ = tx.send(());
    });
    *state.pending_stop.lock().unwrap() = Some(rx);
}

/// Wait (bounded) for the last PlaybackStopped to reach the server.
pub fn flush_pending(state: &AppState) {
    if let Some(rx) = state.pending_stop.lock().unwrap().take() {
        let _ = rx.recv_timeout(std::time::Duration::from_millis(1500));
    }
}

/// Tell the main window that server-side watch state changed so poster/episode
/// progress bars and the 继续观看 row refresh without a manual reload.
fn notify(state: &AppState, event: &str, payload: Value) {
    use tauri::Emitter;
    let _ = state.app_handle.emit(event, payload);
}

/// Start (or replace) the reported session. Reports PlaybackStart.
/// Call BEFORE mpv `loadfile` so the previous item's position is still
/// readable for its Stopped report.
pub fn begin(
    state: &AppState,
    item_id: &str,
    media_source_id: &str,
    play_session_id: Option<String>,
    start_ticks: i64,
) {
    stop(state, None); // close whatever was playing before
    let sess = Session {
        item_id: item_id.to_string(),
        media_source_id: media_source_id.to_string(),
        play_session_id,
        can_seek: true,
    };
    *state.session.lock().unwrap() = Some(sess.clone());
    if let Some(client) = state.client.lock().unwrap().clone() {
        // Real player state (a reused window still holds the previous item's
        // volume/pause), but with the position we are about to start at.
        let st = PlayerState {
            ticks: start_ticks,
            ..player_state(state)
        };
        post(client, "/Sessions/Playing", state_body(&sess, &st));
    }
}

/// Report PlaybackProgress. `ticks` = position override (used right after a
/// seek, when mpv's time-pos has not caught up yet); None -> read mpv.
pub fn progress(state: &AppState, ticks: Option<i64>) {
    let sess = match state.session.lock().unwrap().as_ref() {
        Some(s) => s.clone(),
        None => return,
    };
    let client = match state.client.lock().unwrap().clone() {
        Some(c) => c,
        None => return,
    };
    let st = match ticks {
        Some(t) => PlayerState {
            ticks: t,
            ..player_state(state)
        },
        None => player_state(state),
    };
    post(client, "/Sessions/Playing/Progress", state_body(&sess, &st));
    notify(
        state,
        "session-progress",
        json!({ "itemId": sess.item_id, "positionTicks": st.ticks }),
    );
}

/// Report PlaybackStopped and clear the session (idempotent: the session is
/// taken out, so a second call is a no-op). `ticks` must be captured BEFORE
/// mpv `stop` wipes time-pos.
pub fn stop(state: &AppState, ticks: Option<i64>) {
    let sess = match state.session.lock().unwrap().take() {
        Some(s) => s,
        None => return,
    };
    let client = match state.client.lock().unwrap().clone() {
        Some(c) => c,
        None => return,
    };
    let ticks = ticks.unwrap_or_else(|| player_state(state).ticks);
    let mut body = json!({
        "ItemId": sess.item_id,
        "MediaSourceId": sess.media_source_id,
        "PositionTicks": ticks,
        "Failed": false,
    });
    if let Some(p) = &sess.play_session_id {
        body["PlaySessionId"] = json!(p);
    }
    post_blocking(state, client, body, sess.item_id.clone(), ticks);
}

/// Long-lived progress loop: every 5s push Progress; on eof-reached report
/// Stopped at the full duration so the server marks the item Played.
pub fn spawn_pump(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(PROGRESS_INTERVAL_SECS));
            let state = app.state::<AppState>();
            if state.session.lock().unwrap().is_none() {
                continue;
            }
            if mpv_str(&state, "eof-reached").as_deref() == Some("yes") {
                let dur = mpv_num(&state, "duration").unwrap_or(0.0);
                stop(&state, Some((dur * 1e7) as i64));
            } else {
                progress(&state, None);
            }
        }
    });
}
