mod adapters;
mod extractor;
mod platform;
mod subtitles;

use axum::{
    body::Body,
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use adapters::{EmbeddedPlayback};
use extractor::{extract_facebook_video, FbVideoInfo};
use qrcode::{render::svg, QrCode};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::SocketAddr,
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{Emitter, Manager};
use tokio::{io::AsyncWriteExt, sync::broadcast};

fn default_lang() -> String { "es".to_string() }
fn default_model() -> String { "base".to_string() }
fn default_dl_mode() -> String { "mp4_vtt".to_string() }
fn default_sub_size() -> String { "medium".to_string() }

#[derive(Clone, Serialize, Deserialize)]
struct HistoryItem {
    id: String,
    fb_url: String,
    title: String,
    uploader: String,
    thumbnail: String,
    position: u64,
    #[serde(default)]
    duration: u64,
    favorite: bool,
    display_mode: String,
    rotation: u16,
    mirror: bool,
    updated_at: u64,
}

#[derive(Clone, Serialize, Deserialize)]
struct QueueEntry {
    fb_url: String,
    title: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct CustomListItem {
    fb_url: String,
    title: String,
    watched: bool,
    #[serde(default)]
    note: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct CustomList {
    id: String,
    name: String,
    items: Vec<CustomListItem>,
}

fn default_dev_kind() -> String { "sfb2tv".to_string() }

#[derive(Clone, Serialize, Deserialize)]
struct SavedDevice {
    name: String,
    ip: String,
    #[serde(default = "default_dev_kind")]
    kind: String,
    #[serde(default)]
    pin: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct AppSettings {
    auto_subs: bool,
    cache_dir: String,
    #[serde(default = "default_lang")]
    sub_lang: String,
    #[serde(default = "default_model")]
    whisper_model: String,
    #[serde(default)]
    download_dir: String,
    #[serde(default = "default_dl_mode")]
    download_mode: String,
    #[serde(default = "default_sub_size")]
    sub_size: String,
    #[serde(default)]
    saved_devices: Vec<SavedDevice>,
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct NowPlaying {
    fb_url: String,
    title: String,
    position: u64,
    duration: u64,
    paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    platform: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    playback_mode: Option<String>,
}

#[derive(Clone)]
struct AppState {
    data_dir: PathBuf,
    default_videos_dir: PathBuf,
    pin: String,
    streams: Arc<Mutex<HashMap<String, String>>>,
    stream_refs: Arc<Mutex<HashMap<String, String>>>,
    vtts: Arc<Mutex<HashMap<String, String>>>,
    sub_status: Arc<Mutex<HashMap<String, String>>>,
    active_run: Arc<Mutex<(String, u64)>>,
    run_counter: Arc<Mutex<u64>>,
    queue: Arc<Mutex<Vec<QueueEntry>>>,
    lists: Arc<Mutex<Vec<CustomList>>>,
    settings: Arc<Mutex<AppSettings>>,
    now_playing: Arc<Mutex<Option<NowPlaying>>>,
    download_status: Arc<Mutex<String>>,
    client: reqwest::Client,
    ws_tx: broadcast::Sender<String>,
    app_handle: tauri::AppHandle,
}

#[derive(Serialize)]
struct OpenResult {
    info: FbVideoInfo,
    local_stream_url: String,
    local_vtt_url: String,
    has_native_subs: bool,
    whisper_supported: bool,
}

#[derive(Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
enum OpenMediaResult {
    Direct {
        info: FbVideoInfo,
        local_stream_url: String,
        local_vtt_url: String,
        has_native_subs: bool,
        whisper_supported: bool,
    },
    Embedded {
        platform: String,
        id: String,
        source_url: String,
        title: String,
        embed_html: Option<String>,
        embed_url: Option<String>,
        diagnostic: Option<String>,
    },
}

impl From<EmbeddedPlayback> for OpenMediaResult {
    fn from(embed: EmbeddedPlayback) -> Self {
        Self::Embedded {
            platform: embed.platform,
            id: embed.id,
            source_url: embed.source_url,
            title: embed.title,
            embed_html: embed.embed_html,
            embed_url: embed.embed_url,
            diagnostic: embed.diagnostic,
        }
    }
}

#[derive(Deserialize)]
struct CastPayload {
    pin: String,
    fb_url: String,
    position: Option<u64>,
}

#[derive(Deserialize)]
struct PinQuery {
    pin: Option<String>,
}

fn load_json<T: for<'de> Deserialize<'de>>(path: &PathBuf, default: T) -> T {
    if let Ok(s) = std::fs::read_to_string(path) {
        if let Ok(v) = serde_json::from_str::<T>(&s) {
            return v;
        }
    }
    default
}

fn save_json<T: Serialize>(path: &PathBuf, val: &T) -> Result<(), String> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(val).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

fn build_sync_payload(state: &AppState) -> String {
    let queue = state.queue.lock().unwrap().clone();
    let lists = state.lists.lock().unwrap().clone();
    let history: Vec<HistoryItem> = load_json(&state.data_dir.join("history.json"), vec![]);
    let now_playing = state.now_playing.lock().unwrap().clone();
    let download_status = state.download_status.lock().unwrap().clone();
    let saved_devices = state.settings.lock().unwrap().saved_devices.clone();
    serde_json::json!({
        "type": "sync",
        "saved_devices": saved_devices,
        "queue": queue,
        "history": history,
        "lists": lists,
        "now_playing": now_playing,
        "download_status": download_status
    })
    .to_string()
}

fn broadcast_sync(state: &AppState) {
    let payload = build_sync_payload(state);
    let _ = state.ws_tx.send(payload);
    let _ = state.app_handle.emit("state-updated", ());
}

fn next_run_id(state: &AppState, vid: &str) -> u64 {
    let mut c = state.run_counter.lock().unwrap();
    *c += 1;
    let rid = *c;
    *state.active_run.lock().unwrap() = (vid.to_string(), rid);
    rid
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() { "video_facebook".to_string() } else { trimmed.chars().take(75).collect() }
}

fn vtt_to_srt(vtt: &str) -> String {
    let mut out = String::new();
    let mut idx = 1usize;
    for block in vtt.replace("\r\n", "\n").split("\n\n") {
        let lines: Vec<&str> = block.lines().collect();
        if let Some(pos) = lines.iter().position(|l| l.contains("-->")) {
            let timing = lines[pos].replace('.', ",");
            let text = lines[pos + 1..].join("\n");
            if !text.trim().is_empty() {
                out.push_str(&format!("{idx}\n{timing}\n{text}\n\n"));
                idx += 1;
            }
        }
    }
    out
}

#[tauri::command]
fn identify_media_platform(url: String) -> Result<String, String> {
    Ok(platform::detect_media_platform(&url)?.as_str().to_string())
}

#[tauri::command]
async fn open_facebook_video(
    fb_url: String,
    auto_subs: bool,
    sub_lang: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<OpenResult, String> {
    let info = extract_facebook_video(fb_url.trim()).await?;
    let rid = next_run_id(&state, &info.id);
    state.streams.lock().unwrap().insert(info.id.clone(), info.stream_url.clone());
    state.stream_refs.lock().unwrap().insert(info.id.clone(), info.fb_url.clone());

    let (cfg_lang, cfg_model) = {
        let s = state.settings.lock().unwrap();
        (sub_lang.unwrap_or_else(|| s.sub_lang.clone()), s.whisper_model.clone())
    };

    let has_native_subs = if let Some(vtt) = &info.native_vtt {
        state.vtts.lock().unwrap().insert(info.id.clone(), vtt.clone());
        state.sub_status.lock().unwrap().insert(info.id.clone(), "done".into());
        true
    } else {
        if auto_subs && cfg_lang != "off" && cfg!(feature = "local-whisper") {
            let vid = info.id.clone();
            let s_url = info.stream_url.clone();
            let dir = state.data_dir.clone();
            let vtts = state.vtts.clone();
            let statuses = state.sub_status.clone();
            let active = state.active_run.clone();
            statuses.lock().unwrap().insert(vid.clone(), "processing".into());
            tauri::async_runtime::spawn(async move {
                subtitles::generate_whisper_vtt_chunked(
                    vid, rid, s_url, dir, cfg_lang, cfg_model, vtts, statuses, active,
                ).await;
            });
        } else {
            state.sub_status.lock().unwrap().insert(info.id.clone(), "none".into());
        }
        false
    };

    Ok(OpenResult {
        local_stream_url: format!("http://127.0.0.1:9876/stream/{}", info.id),
        local_vtt_url: format!("http://127.0.0.1:9876/subs/{}.vtt", info.id),
        info,
        has_native_subs,
        whisper_supported: cfg!(feature = "local-whisper"),
    })
}

#[tauri::command]
async fn open_media(
    url: String,
    auto_subs: bool,
    sub_lang: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<OpenMediaResult, String> {
    let platform = platform::detect_media_platform(&url)?;
    if platform == platform::MediaPlatform::Facebook {
        return match open_facebook_video(url.clone(), auto_subs, sub_lang, state).await {
            Ok(direct) => Ok(OpenMediaResult::Direct {
                info: direct.info,
                local_stream_url: direct.local_stream_url,
                local_vtt_url: direct.local_vtt_url,
                has_native_subs: direct.has_native_subs,
                whisper_supported: direct.whisper_supported,
            }),
            Err(direct_error) => match adapters::resolve_embedded(platform, &url).await {
                Ok(mut embed) => {
                    embed.diagnostic = Some(direct_error);
                    Ok(embed.into())
                }
                Err(embed_error) => Err(format!(
                    "Facebook: falló la extracción directa: {direct_error} Fallback oficial: {embed_error}"
                )),
            },
        };
    }

    Ok(adapters::resolve_embedded(platform, &url).await?.into())
}

#[tauri::command]
async fn open_media_embed(url: String) -> Result<OpenMediaResult, String> {
    let platform = platform::detect_media_platform(&url)?;
    Ok(adapters::resolve_embedded(platform, &url).await?.into())
}

#[tauri::command]
async fn restart_subtitles(id: String, lang: String, state: tauri::State<'_, AppState>) -> Result<(), String> {
    if lang == "off" {
        next_run_id(&state, "");
        state.sub_status.lock().unwrap().insert(id, "none".into());
        return Ok(());
    }
    let stream_url = state.streams.lock().unwrap().get(&id).cloned()
        .ok_or_else(|| "No hay flujo activo".to_string())?;
    let model_tier = state.settings.lock().unwrap().whisper_model.clone();
    let rid = next_run_id(&state, &id);
    state.vtts.lock().unwrap().remove(&id);
    state.sub_status.lock().unwrap().insert(id.clone(), "processing".into());

    let dir = state.data_dir.clone();
    let vtts = state.vtts.clone();
    let statuses = state.sub_status.clone();
    let active = state.active_run.clone();
    tauri::async_runtime::spawn(async move {
        subtitles::generate_whisper_vtt_chunked(
            id, rid, stream_url, dir, lang, model_tier, vtts, statuses, active,
        ).await;
    });
    Ok(())
}

#[tauri::command]
async fn prefetch_facebook_video(fb_url: String, state: tauri::State<'_, AppState>) -> Result<(), String> {
    if let Ok(info) = extract_facebook_video(fb_url.trim()).await {
        state.streams.lock().unwrap().insert(info.id.clone(), info.stream_url);
        state.stream_refs.lock().unwrap().insert(info.id.clone(), info.fb_url.clone());
        if let Some(vtt) = info.native_vtt { state.vtts.lock().unwrap().insert(info.id, vtt); }
    }
    Ok(())
}

async fn download_video_task(state: AppState, fb_url: String) {
    *state.download_status.lock().unwrap() = "Preparando descarga en PC...".to_string();
    broadcast_sync(&state);

    let info = match extract_facebook_video(fb_url.trim()).await {
        Ok(i) => i,
        Err(e) => {
            *state.download_status.lock().unwrap() = format!("Error: {e}");
            broadcast_sync(&state);
            return;
        }
    };

    let (dl_dir, dl_mode) = {
        let s = state.settings.lock().unwrap();
        let base = if s.download_dir.trim().is_empty() { state.default_videos_dir.clone() } else { PathBuf::from(s.download_dir.trim()) };
        (base, s.download_mode.clone())
    };
    if let Err(e) = std::fs::create_dir_all(&dl_dir) {
        *state.download_status.lock().unwrap() = format!("Error carpeta: {e}");
        broadcast_sync(&state);
        return;
    }

    let safe_title = sanitize_filename(&info.title);
    let mp4_path = dl_dir.join(format!("{safe_title}.mp4"));
    let vtt_path = dl_dir.join(format!("{safe_title}.vtt"));
    let srt_path = dl_dir.join(format!("{safe_title}.srt"));
    let mkv_path = dl_dir.join(format!("{safe_title}.mkv"));

    let mut resp = match state.client.get(&info.stream_url)
        .header("User-Agent", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/124.0.0.0 Safari/537.36")
        .header("Referer", &info.fb_url)
        .send().await {
        Ok(r) => r,
        Err(e) => {
            *state.download_status.lock().unwrap() = format!("Error red: {e}");
            broadcast_sync(&state);
            return;
        }
    };

    let total = resp.content_length().unwrap_or(0);
    let Ok(mut file) = tokio::fs::File::create(&mp4_path).await else {
        *state.download_status.lock().unwrap() = "Error creando archivo".to_string();
        broadcast_sync(&state);
        return;
    };

    let mut downloaded: u64 = 0;
    let mut last_pct: u64 = 999;
    while let Ok(Some(chunk)) = resp.chunk().await {
        if file.write_all(&chunk).await.is_err() {
            *state.download_status.lock().unwrap() = "Error escribiendo disco".to_string();
            broadcast_sync(&state);
            return;
        }
        downloaded += chunk.len() as u64;
        if total > 0 {
            let pct = (downloaded * 100) / total;
            if pct / 5 != last_pct / 5 {
                last_pct = pct;
                *state.download_status.lock().unwrap() = format!("Descargando en PC: {pct}%");
                broadcast_sync(&state);
            }
        }
    }
    let _ = file.flush().await;

    let vtt_content = state.vtts.lock().unwrap().get(&info.id).cloned().or(info.native_vtt);
    if let Some(vtt) = vtt_content {
        let _ = std::fs::write(&vtt_path, &vtt);
        let srt = vtt_to_srt(&vtt);
        if !srt.is_empty() { let _ = std::fs::write(&srt_path, &srt); }
        if dl_mode == "mkv_embedded" {
            *state.download_status.lock().unwrap() = "Empaquetando MKV con subtítulos...".to_string();
            broadcast_sync(&state);
            let ok = Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-i", mp4_path.to_str().unwrap(), "-i", vtt_path.to_str().unwrap(), "-c", "copy", "-c:s", "srt", mkv_path.to_str().unwrap()])
                .status().map(|s| s.success()).unwrap_or(false);
            if ok {
                let _ = std::fs::remove_file(&mp4_path);
                let _ = std::fs::remove_file(&vtt_path);
                let _ = std::fs::remove_file(&srt_path);
                *state.download_status.lock().unwrap() = format!("✅ Guardado: {}", mkv_path.display());
                broadcast_sync(&state);
                return;
            }
        }
    }

    *state.download_status.lock().unwrap() = format!("✅ Guardado: {}", mp4_path.display());
    broadcast_sync(&state);
}

#[tauri::command]
fn download_video_to_pc(fb_url: String, state: tauri::State<'_, AppState>) {
    let st = state.inner().clone();
    tauri::async_runtime::spawn(async move { download_video_task(st, fb_url).await; });
}

#[tauri::command]
fn get_download_status(state: tauri::State<'_, AppState>) -> String { state.download_status.lock().unwrap().clone() }

#[tauri::command]
fn report_player_state(now: Option<NowPlaying>, state: tauri::State<'_, AppState>) {
    *state.now_playing.lock().unwrap() = now;
    let _ = state.ws_tx.send(build_sync_payload(&state));
}

#[tauri::command]
fn get_sub_status(id: String, state: tauri::State<'_, AppState>) -> String {
    state.sub_status.lock().unwrap().get(&id).cloned().unwrap_or_else(|| "idle".to_string())
}

#[tauri::command]
fn stop_active_video(state: tauri::State<'_, AppState>) {
    *state.active_run.lock().unwrap() = (String::new(), 0);
    *state.now_playing.lock().unwrap() = None;
    let _ = state.ws_tx.send(build_sync_payload(&state));
}

#[tauri::command]
fn get_history(state: tauri::State<'_, AppState>) -> Vec<HistoryItem> {
    load_json(&state.data_dir.join("history.json"), vec![])
}

#[tauri::command]
fn save_history_item(item: HistoryItem, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let path = state.data_dir.join("history.json");
    let mut items: Vec<HistoryItem> = load_json(&path, vec![]);
    let mut item = item;
    if let Some(pos) = items.iter().position(|x| x.fb_url == item.fb_url) {
        item.favorite = items[pos].favorite || item.favorite;
        if item.duration == 0 { item.duration = items[pos].duration; }
        items.remove(pos);
    }
    items.insert(0, item);
    if items.len() > 200 { items.truncate(200); }
    save_json(&path, &items)?;
    let _ = state.ws_tx.send(build_sync_payload(&state));
    Ok(())
}

#[tauri::command]
fn toggle_favorite(fb_url: String, state: tauri::State<'_, AppState>) -> Result<Vec<HistoryItem>, String> {
    let path = state.data_dir.join("history.json");
    let mut items: Vec<HistoryItem> = load_json(&path, vec![]);
    if let Some(it) = items.iter_mut().find(|x| x.fb_url == fb_url) { it.favorite = !it.favorite; }
    save_json(&path, &items)?;
    broadcast_sync(&state);
    Ok(items)
}

#[tauri::command]
fn clear_history(state: tauri::State<'_, AppState>) -> Result<(), String> {
    save_json(&state.data_dir.join("history.json"), &Vec::<HistoryItem>::new())?;
    broadcast_sync(&state);
    Ok(())
}

#[tauri::command]
fn get_queue(state: tauri::State<'_, AppState>) -> Vec<QueueEntry> { state.queue.lock().unwrap().clone() }

#[tauri::command]
fn add_to_queue(fb_url: String, title: Option<String>, state: tauri::State<'_, AppState>) -> Vec<QueueEntry> {
    let mut q = state.queue.lock().unwrap();
    q.push(QueueEntry { fb_url, title: title.unwrap_or_else(|| "Video en cola".to_string()) });
    let res = q.clone();
    drop(q);
    let _ = save_json(&state.data_dir.join("queue.json"), &res);
    broadcast_sync(&state);
    res
}

#[tauri::command]
fn remove_from_queue(index: usize, state: tauri::State<'_, AppState>) -> Vec<QueueEntry> {
    let mut q = state.queue.lock().unwrap();
    if index < q.len() { q.remove(index); }
    let res = q.clone();
    drop(q);
    let _ = save_json(&state.data_dir.join("queue.json"), &res);
    broadcast_sync(&state);
    res
}

#[tauri::command]
fn pop_next_from_queue(state: tauri::State<'_, AppState>) -> Option<QueueEntry> {
    let mut q = state.queue.lock().unwrap();
    if q.is_empty() { return None; }
    let item = q.remove(0);
    let res = q.clone();
    drop(q);
    let _ = save_json(&state.data_dir.join("queue.json"), &res);
    broadcast_sync(&state);
    Some(item)
}

#[tauri::command]
fn get_lists(state: tauri::State<'_, AppState>) -> Vec<CustomList> { state.lists.lock().unwrap().clone() }

#[tauri::command]
fn create_list(name: String, state: tauri::State<'_, AppState>) -> Vec<CustomList> {
    let mut lists = state.lists.lock().unwrap();
    let id = format!("l_{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis());
    lists.push(CustomList { id, name: name.trim().to_string(), items: vec![] });
    let res = lists.clone();
    drop(lists);
    let _ = save_json(&state.data_dir.join("lists.json"), &res);
    broadcast_sync(&state);
    res
}

#[tauri::command]
fn delete_list(list_id: String, state: tauri::State<'_, AppState>) -> Vec<CustomList> {
    let mut lists = state.lists.lock().unwrap();
    lists.retain(|l| l.id != list_id);
    let res = lists.clone();
    drop(lists);
    let _ = save_json(&state.data_dir.join("lists.json"), &res);
    broadcast_sync(&state);
    res
}

#[tauri::command]
fn add_to_list(list_id: String, fb_url: String, title: String, note: Option<String>, state: tauri::State<'_, AppState>) -> Vec<CustomList> {
    let mut lists = state.lists.lock().unwrap();
    if let Some(l) = lists.iter_mut().find(|l| l.id == list_id) {
        if !l.items.iter().any(|i| i.fb_url == fb_url) {
            l.items.push(CustomListItem { fb_url, title, watched: false, note: note.unwrap_or_default() });
        }
    }
    let res = lists.clone();
    drop(lists);
    let _ = save_json(&state.data_dir.join("lists.json"), &res);
    broadcast_sync(&state);
    res
}

#[tauri::command]
fn toggle_list_item_watched(list_id: String, index: usize, state: tauri::State<'_, AppState>) -> Vec<CustomList> {
    let mut lists = state.lists.lock().unwrap();
    if let Some(l) = lists.iter_mut().find(|l| l.id == list_id) {
        if let Some(it) = l.items.get_mut(index) { it.watched = !it.watched; }
    }
    let res = lists.clone();
    drop(lists);
    let _ = save_json(&state.data_dir.join("lists.json"), &res);
    broadcast_sync(&state);
    res
}

#[tauri::command]
fn remove_from_list(list_id: String, index: usize, state: tauri::State<'_, AppState>) -> Vec<CustomList> {
    let mut lists = state.lists.lock().unwrap();
    if let Some(l) = lists.iter_mut().find(|l| l.id == list_id) {
        if index < l.items.len() { l.items.remove(index); }
    }
    let res = lists.clone();
    drop(lists);
    let _ = save_json(&state.data_dir.join("lists.json"), &res);
    broadcast_sync(&state);
    res
}

#[tauri::command]
fn export_list_file(list_id: String, ext: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let lists = state.lists.lock().unwrap().clone();
    let list = lists.into_iter().find(|l| l.id == list_id).ok_or("Lista no encontrada")?;
    let dir = {
        let s = state.settings.lock().unwrap();
        if s.download_dir.trim().is_empty() { state.default_videos_dir.clone() } else { PathBuf::from(s.download_dir.trim()) }
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let safe = sanitize_filename(&list.name);
    let is_md = ext == "md";
    let path = dir.join(format!("{safe}.{}", if is_md { "md" } else { "txt" }));

    let mut out = if is_md { format!("# {}\n\n", list.name) } else { format!("📺 {}\n\n", list.name) };
    for (i, it) in list.items.iter().enumerate() {
        if is_md {
            let chk = if it.watched { "x" } else { " " };
            out.push_str(&format!("- [{chk}] **{}** — {}\n", it.title, it.fb_url));
        } else {
            let chk = if it.watched { "✅ " } else { "" };
            out.push_str(&format!("{}. {chk}{}\n   {}\n", i + 1, it.title, it.fb_url));
        }
    }
    std::fs::write(&path, out).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[tauri::command]
fn get_settings(state: tauri::State<'_, AppState>) -> AppSettings {
    let mut s = state.settings.lock().unwrap().clone();
    if s.download_dir.trim().is_empty() { s.download_dir = state.default_videos_dir.display().to_string(); }
    s
}

#[tauri::command]
fn save_settings(settings: AppSettings, state: tauri::State<'_, AppState>) -> Result<(), String> {
    *state.settings.lock().unwrap() = settings.clone();
    save_json(&state.data_dir.join("settings.json"), &settings)?;
    broadcast_sync(&state);
    Ok(())
}

#[tauri::command]
fn clear_temp_cache(state: tauri::State<'_, AppState>) {
    let custom = state.settings.lock().unwrap().cache_dir.trim().to_string();
    let root = if !custom.is_empty() { PathBuf::from(custom).join("smartfb2tv_cache") } else { std::env::temp_dir().join("smartfb2tv_cache") };
    let _ = std::fs::remove_dir_all(root);
}

#[tauri::command]
fn get_remote_pairing(state: tauri::State<'_, AppState>) -> serde_json::Value {
    let ip = detect_local_ip();
    let url = format!("http://{ip}:9876/?pin={}", state.pin);
    let svg = QrCode::new(url.as_bytes()).map(|c| {
        c.render::<svg::Color>().min_dimensions(220, 220).dark_color(svg::Color("#000000")).light_color(svg::Color("#ffffff")).build()
    }).unwrap_or_default();
    serde_json::json!({ "ip": ip, "pin": state.pin, "url": url, "svg": svg })
}

#[tauri::command]
fn build_share_qr_svg(url: String) -> Result<String, String> {
    let code = QrCode::new(url.as_bytes()).map_err(|e| e.to_string())?;
    Ok(code.render::<svg::Color>().min_dimensions(220, 220).dark_color(svg::Color("#000000")).light_color(svg::Color("#ffffff")).build())
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    { Command::new("xdg-open").arg(&url).spawn().map_err(|e| e.to_string())?; return Ok(()); }
    #[cfg(not(target_os = "linux"))]
    { let _ = url; Err("Escanea el código QR con tu celular.".to_string()) }
}

#[tauri::command]
async fn cast_to_roku(
    roku_ip: String,
    id: String,
    fb_url: String,
    title: String,
    position: u64,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    if platform::detect_media_platform(&fb_url)? != platform::MediaPlatform::Facebook {
        return Err("Roku solo admite enlaces Facebook que puedan resolverse a un flujo MP4 directo.".to_string());
    }
    let ip = roku_ip.trim();
    let cached_url = { state.streams.lock().unwrap().get(&id).cloned() };
    let stream_url = match cached_url {
        Some(u) => u,
        None => extract_facebook_video(fb_url.trim()).await?.stream_url,
    };

    let has_subs = state.vtts.lock().unwrap().contains_key(&id);
    let sub_url = if has_subs {
        format!("http://{}:9876/subs/{id}.srt", detect_local_ip())
    } else {
        String::new()
    };

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .build()
        .map_err(|e| e.to_string())?;

    let active_body = client
        .get(format!("http://{ip}:8060/query/active-app"))
        .send()
        .await
        .map_err(|e| format!("No responde Roku en {ip}:8060 ({e})"))?
        .text()
        .await
        .unwrap_or_default();

    let path = if active_body.contains("id=\"dev\"") { "input" } else { "launch/dev" };
    let endpoint = format!(
        "http://{ip}:8060/{path}?streamUrl={}&title={}&subUrl={}&pos={position}",
        urlencoding::encode(&stream_url),
        urlencoding::encode(&title),
        urlencoding::encode(&sub_url),
    );

    client
        .post(endpoint)
        .send()
        .await
        .map_err(|e| format!("Error enviando a Roku: {e}"))?;
    Ok(())
}

#[tauri::command]
async fn cast_to_ip(target_ip: String, target_pin: String, fb_url: String, position: u64) -> Result<(), String> {
    if target_pin.trim().len() != 6 || !target_pin.trim().chars().all(|c| c.is_ascii_digit()) {
        return Err("Falta el PIN de 6 dígitos del dispositivo de destino. Vuelve a registrarlo desde su pantalla Control QR.".into());
    }
    let endpoint = format!("http://{}:9876/cast", target_ip.trim());
    reqwest::Client::new().post(endpoint).json(&serde_json::json!({
        "pin": target_pin.trim(),
        "fb_url": fb_url,
        "position": position
    }))
        .send().await.map_err(|e| format!("No se pudo conectar con {target_ip}: {e}"))?
        .error_for_status().map_err(|e| format!("El dispositivo rechazó la conexión: {e}"))?;
    Ok(())
}

fn detect_local_ip() -> String {
    #[cfg(target_os = "linux")]
    if let Ok(out) = Command::new("hostname").arg("-I").output() {
        let txt = String::from_utf8_lossy(&out.stdout);
        let ips: Vec<&str> = txt.split_whitespace().collect();
        if let Some(ip) = ips.iter().find(|i| i.starts_with("192.168.")) { return ip.to_string(); }
        if let Some(ip) = ips.iter().find(|i| i.starts_with("10.")) { return ip.to_string(); }
    }
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() { return addr.ip().to_string(); }
        }
    }
    "127.0.0.1".to_string()
}

async fn proxy_stream(Path(id): Path<String>, headers: HeaderMap, State(state): State<AppState>) -> impl IntoResponse {
    let target = { state.streams.lock().unwrap().get(&id).cloned() };
    let Some(target) = target else { return (StatusCode::NOT_FOUND, "Stream no encontrado").into_response(); };
    let referer = state.stream_refs.lock().unwrap().get(&id).cloned()
        .unwrap_or_else(|| "https://www.facebook.com/".to_string());

    let mut req = state.client.get(&target)
        .header("User-Agent", "Mozilla/5.0 (Linux; Android 13; Mobile) AppleWebKit/537.36 Chrome/124.0.0.0 Mobile Safari/537.36")
        .header("Referer", referer);
    if let Some(r) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) { req = req.header(header::RANGE, r); }

    let res = match req.send().await {
        Ok(response) => response,
        Err(_) => {
            let _ = state.app_handle.emit("stream-error", serde_json::json!({
                "id": id,
                "stage": "cdn",
                "status": 502,
                "category": "network",
                "message": "No se pudo establecer conexión con el servidor multimedia."
            }));
            return (StatusCode::BAD_GATEWAY, "Error de red CDN").into_response();
        }
    };

    let upstream_status = res.status();
    if !upstream_status.is_success() {
        let content_type = res.headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("no indicado");
        let _ = state.app_handle.emit("stream-error", serde_json::json!({
            "id": id,
            "stage": "cdn",
            "status": upstream_status.as_u16(),
            "category": "http",
            "content_type": content_type
        }));
    }
    let status = StatusCode::from_u16(upstream_status.as_u16()).unwrap_or(StatusCode::OK);
    let mut out = HeaderMap::new();
    out.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".parse().unwrap());
    for h in [header::CONTENT_TYPE, header::CONTENT_LENGTH, header::CONTENT_RANGE, header::ACCEPT_RANGES] {
        if let Some(v) = res.headers().get(&h) { out.insert(h, v.clone()); }
    }
    if !out.contains_key(header::CONTENT_TYPE) { out.insert(header::CONTENT_TYPE, "video/mp4".parse().unwrap()); }
    (status, out, Body::from_stream(res.bytes_stream())).into_response()
}

async fn serve_vtt(Path(file): Path<String>, State(state): State<AppState>) -> impl IntoResponse {
    let is_srt = file.ends_with(".srt");
    let id = file.trim_end_matches(".vtt").trim_end_matches(".srt");
    let vtt = state.vtts.lock().unwrap().get(id).cloned();
    let mut h = HeaderMap::new();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".parse().unwrap());
    if is_srt {
        h.insert(header::CONTENT_TYPE, "text/plain; charset=utf-8".parse().unwrap());
        match vtt {
            Some(c) => (StatusCode::OK, h, vtt_to_srt(&c)).into_response(),
            None => (StatusCode::NOT_FOUND, h, String::new()).into_response(),
        }
    } else {
        h.insert(header::CONTENT_TYPE, "text/vtt; charset=utf-8".parse().unwrap());
        match vtt {
            Some(c) => (StatusCode::OK, h, c).into_response(),
            None => (StatusCode::NOT_FOUND, h, "WEBVTT\n\n").into_response(),
        }
    }
}

async fn receive_cast(State(state): State<AppState>, Json(payload): Json<CastPayload>) -> impl IntoResponse {
    if payload.pin != state.pin {
        return (StatusCode::UNAUTHORIZED, [("Access-Control-Allow-Origin", "*")], "PIN incorrecto").into_response();
    }
    let _ = state.app_handle.emit("remote-cmd", serde_json::json!({
        "action": "play_now", "fb_url": payload.fb_url, "position": payload.position.unwrap_or(0)
    }));
    (StatusCode::OK, [("Access-Control-Allow-Origin", "*")], "ok").into_response()
}

async fn ws_handler(ws: WebSocketUpgrade, Query(q): Query<PinQuery>, State(state): State<AppState>) -> impl IntoResponse {
    if q.pin.as_deref() != Some(state.pin.as_str()) { return (StatusCode::UNAUTHORIZED, "PIN incorrecto").into_response(); }
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(mut socket: WebSocket, state: AppState) {
    let mut rx = state.ws_tx.subscribe();
    let _ = socket.send(Message::Text(build_sync_payload(&state))).await;

    loop {
        tokio::select! {
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Text(txt))) => {
                        if let Ok(cmd) = serde_json::from_str::<serde_json::Value>(&txt) {
                            match cmd["action"].as_str().unwrap_or("") {
                                "add_queue" => if let Some(u) = cmd["fb_url"].as_str() {
                                    let t = cmd["title"].as_str().unwrap_or("Enviado desde Control QR").to_string();
                                    let mut q = state.queue.lock().unwrap();
                                    q.push(QueueEntry { fb_url: u.to_string(), title: t });
                                    let res = q.clone(); drop(q);
                                    let _ = save_json(&state.data_dir.join("queue.json"), &res);
                                    broadcast_sync(&state);
                                },
                                "remove_queue" => if let Some(idx) = cmd["index"].as_u64() {
                                    let mut q = state.queue.lock().unwrap();
                                    if (idx as usize) < q.len() { q.remove(idx as usize); }
                                    let res = q.clone(); drop(q);
                                    let _ = save_json(&state.data_dir.join("queue.json"), &res);
                                    broadcast_sync(&state);
                                },
                                "move_queue" => if let (Some(idx), Some(dir)) = (cmd["index"].as_u64(), cmd["dir"].as_i64()) {
                                    let i = idx as usize;
                                    let mut q = state.queue.lock().unwrap();
                                    if dir < 0 && i > 0 && i < q.len() { q.swap(i, i - 1); }
                                    else if dir > 0 && i + 1 < q.len() { q.swap(i, i + 1); }
                                    let res = q.clone(); drop(q);
                                    let _ = save_json(&state.data_dir.join("queue.json"), &res);
                                    broadcast_sync(&state);
                                },
                                "download_pc" => if let Some(u) = cmd["fb_url"].as_str() {
                                    let st = state.clone(); let url = u.to_string();
                                    tauri::async_runtime::spawn(async move { download_video_task(st, url).await; });
                                },
                                "list_create" => if let Some(name) = cmd["name"].as_str() {
                                    let mut lists = state.lists.lock().unwrap();
                                    let id = format!("l_{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis());
                                    lists.push(CustomList { id, name: name.trim().to_string(), items: vec![] });
                                    let res = lists.clone(); drop(lists);
                                    let _ = save_json(&state.data_dir.join("lists.json"), &res);
                                    broadcast_sync(&state);
                                },
                                "list_add" => if let (Some(lid), Some(u)) = (cmd["list_id"].as_str(), cmd["fb_url"].as_str()) {
                                    let title = cmd["title"].as_str().unwrap_or("Video").to_string();
                                    let mut lists = state.lists.lock().unwrap();
                                    if let Some(l) = lists.iter_mut().find(|l| l.id == lid) {
                                        if !l.items.iter().any(|x| x.fb_url == u) {
                                            l.items.push(CustomListItem { fb_url: u.to_string(), title, watched: false, note: String::new() });
                                        }
                                    }
                                    let res = lists.clone(); drop(lists);
                                    let _ = save_json(&state.data_dir.join("lists.json"), &res);
                                    broadcast_sync(&state);
                                },
                                "list_toggle_watched" => if let (Some(lid), Some(idx)) = (cmd["list_id"].as_str(), cmd["index"].as_u64()) {
                                    let mut lists = state.lists.lock().unwrap();
                                    if let Some(l) = lists.iter_mut().find(|l| l.id == lid) {
                                        if let Some(it) = l.items.get_mut(idx as usize) { it.watched = !it.watched; }
                                    }
                                    let res = lists.clone(); drop(lists);
                                    let _ = save_json(&state.data_dir.join("lists.json"), &res);
                                    broadcast_sync(&state);
                                },
                                "list_remove" => if let (Some(lid), Some(idx)) = (cmd["list_id"].as_str(), cmd["index"].as_u64()) {
                                    let mut lists = state.lists.lock().unwrap();
                                    if let Some(l) = lists.iter_mut().find(|l| l.id == lid) {
                                        if (idx as usize) < l.items.len() { l.items.remove(idx as usize); }
                                    }
                                    let res = lists.clone(); drop(lists);
                                    let _ = save_json(&state.data_dir.join("lists.json"), &res);
                                    broadcast_sync(&state);
                                },
                                "cast_roku" => if let (Some(rip), Some(u)) = (cmd["roku_ip"].as_str(), cmd["fb_url"].as_str()) {
                                    let st = state.clone();
                                    let roku_ip = rip.trim().to_string();
                                    let fb_url = u.trim().to_string();
                                    let pos = cmd["position"].as_u64().unwrap_or(0);
                                    tauri::async_runtime::spawn(async move {
                                        *st.download_status.lock().unwrap() = "🟣 Enviando a Roku...".to_string();
                                        broadcast_sync(&st);
                                        let roku_source = match platform::detect_media_platform(&fb_url) {
                                            Ok(platform::MediaPlatform::Facebook) => extract_facebook_video(&fb_url).await,
                                            Ok(_) => Err("Roku solo admite enlaces Facebook con flujo MP4 directo.".to_string()),
                                            Err(error) => Err(error),
                                        };
                                        match roku_source {
                                            Ok(info) => {
                                                let mut sub_url = String::new();
                                                if let Some(vtt) = &info.native_vtt {
                                                    st.vtts.lock().unwrap().insert(info.id.clone(), vtt.clone());
                                                    sub_url = format!("http://{}:9876/subs/{}.srt", detect_local_ip(), info.id);
                                                }
                                                let h_path = st.data_dir.join("history.json");
                                                let mut items: Vec<HistoryItem> = load_json(&h_path, vec![]);
                                                items.retain(|x| x.fb_url != info.fb_url);
                                                items.insert(0, HistoryItem {
                                                    id: info.id.clone(), fb_url: info.fb_url.clone(), title: info.title.clone(),
                                                    uploader: info.uploader, thumbnail: info.thumbnail, position: pos, duration: 0,
                                                    favorite: false, display_mode: "normal".into(), rotation: 0, mirror: false,
                                                    updated_at: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),
                                                });
                                                let _ = save_json(&h_path, &items);

                                                let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(4)).build().unwrap();
                                                let active_body = client.get(format!("http://{roku_ip}:8060/query/active-app"))
                                                    .send().await.ok();
                                                let active_txt = match active_body { Some(r) => r.text().await.unwrap_or_default(), None => String::new() };
                                                let ep_path = if active_txt.contains("id=\"dev\"") { "input" } else { "launch/dev" };
                                                let endpoint = format!(
                                                    "http://{roku_ip}:8060/{ep_path}?streamUrl={}&title={}&subUrl={}&pos={pos}",
                                                    urlencoding::encode(&info.stream_url),
                                                    urlencoding::encode(&info.title),
                                                    urlencoding::encode(&sub_url),
                                                );
                                                match client.post(endpoint).send().await {
                                                    Ok(_) => *st.download_status.lock().unwrap() = format!("🟣 Reproduciendo en Roku: {}", info.title),
                                                    Err(e) => *st.download_status.lock().unwrap() = format!("Error Roku: {e}"),
                                                }
                                                broadcast_sync(&st);
                                            }
                                            Err(e) => {
                                                *st.download_status.lock().unwrap() = format!("Error: {e}");
                                                broadcast_sync(&st);
                                            }
                                        }
                                    });
                                },
                                "roku_key" => if let (Some(rip), Some(k)) = (cmd["roku_ip"].as_str(), cmd["key"].as_str()) {
                                    let allowed = ["Play","Rev","Fwd","Back","VolumeUp","VolumeDown","VolumeMute","Info","Home"];
                                    if allowed.contains(&k) {
                                        let url = format!("http://{}:8060/keypress/{k}", rip.trim());
                                        tauri::async_runtime::spawn(async move {
                                            let _ = reqwest::Client::new().post(url).send().await;
                                        });
                                    }
                                },
                                _ => { let _ = state.app_handle.emit("remote-cmd", cmd); }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
            ev = rx.recv() => {
                if let Ok(text) = ev {
                    if socket.send(Message::Text(text)).await.is_err() { break; }
                }
            }
        }
    }
}

async fn mobile_remote_page() -> impl IntoResponse {
    (StatusCode::OK, [(header::CONTENT_TYPE, "text/html; charset=utf-8")], include_str!("remote_ui.html"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir().expect("No app data dir");
            let default_videos_dir = app.path().video_dir().unwrap_or_else(|_| data_dir.join("Downloads")).join("SFb2TV");
            let saved_queue: Vec<QueueEntry> = load_json(&data_dir.join("queue.json"), vec![]);
            let saved_lists: Vec<CustomList> = load_json(&data_dir.join("lists.json"), vec![]);
            let saved_settings: AppSettings = load_json(&data_dir.join("settings.json"), AppSettings {
                auto_subs: true, cache_dir: String::new(), sub_lang: "es".to_string(),
                whisper_model: "base".to_string(), download_dir: default_videos_dir.display().to_string(),
                download_mode: "mp4_vtt".to_string(), sub_size: "medium".to_string(), saved_devices: vec![],
            });
            let pin_path = data_dir.join("pairing_pin.json");
            let mut pin: String = load_json(&pin_path, String::new());
            if pin.len() != 6 || !pin.chars().all(|c| c.is_ascii_digit()) {
                use rand::Rng;
                pin = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000u32));
                let _ = save_json(&pin_path, &pin);
            }
            let (ws_tx, _) = broadcast::channel::<String>(64);

            let state = AppState {
                data_dir, default_videos_dir, pin,
                streams: Arc::new(Mutex::new(HashMap::new())),
                stream_refs: Arc::new(Mutex::new(HashMap::new())),
                vtts: Arc::new(Mutex::new(HashMap::new())),
                sub_status: Arc::new(Mutex::new(HashMap::new())),
                active_run: Arc::new(Mutex::new((String::new(), 0))),
                run_counter: Arc::new(Mutex::new(0)),
                queue: Arc::new(Mutex::new(saved_queue)),
                lists: Arc::new(Mutex::new(saved_lists)),
                settings: Arc::new(Mutex::new(saved_settings)),
                now_playing: Arc::new(Mutex::new(None)),
                download_status: Arc::new(Mutex::new(String::new())),
                client: reqwest::Client::builder().redirect(reqwest::redirect::Policy::limited(10)).build().unwrap(),
                ws_tx, app_handle: app.handle().clone(),
            };
            app.manage(state.clone());

            tauri::async_runtime::spawn(async move {
                let router = Router::new()
                    .route("/", get(mobile_remote_page))
                    .route("/ws", get(ws_handler))
                    .route("/stream/:id", get(proxy_stream))
                    .route("/subs/:file", get(serve_vtt))
                    .route("/cast", post(receive_cast))
                    .with_state(state);
                let addr = SocketAddr::from(([0, 0, 0, 0], 9876));
                if let Ok(listener) = tokio::net::TcpListener::bind(addr).await {
                    let _ = axum::serve(listener, router).await;
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            identify_media_platform, open_facebook_video, open_media, open_media_embed,
            restart_subtitles, prefetch_facebook_video,
            download_video_to_pc, get_download_status, report_player_state,
            get_sub_status, stop_active_video, get_history, save_history_item,
            toggle_favorite, clear_history, get_queue, add_to_queue,
            remove_from_queue, pop_next_from_queue, get_lists, create_list,
            delete_list, add_to_list, toggle_list_item_watched, remove_from_list,
            export_list_file, get_settings, save_settings, clear_temp_cache,
            get_remote_pairing, build_share_qr_svg, open_external_url, cast_to_roku,
            cast_to_ip,
        ])
        .run(tauri::generate_context!())
        .expect("Error ejecutando SFb2TV");
}

#[cfg(test)]
mod compatibility_tests {
    use super::NowPlaying;

    #[test]
    fn now_playing_accepts_legacy_remote_payload_without_platform_fields() {
        let legacy = r#"{
            "fb_url": "https://www.facebook.com/watch/?v=123",
            "title": "Prueba",
            "position": 15,
            "duration": 60,
            "paused": false
        }"#;
        let state: NowPlaying = serde_json::from_str(legacy).unwrap();
        assert_eq!(state.position, 15);
        assert!(state.platform.is_none());
        assert!(state.playback_mode.is_none());
    }

    #[test]
    fn now_playing_roundtrips_platform_and_playback_mode() {
        let state = NowPlaying {
            fb_url: "https://www.tiktok.com/@creator/video/123456789".into(),
            title: "Video".into(),
            position: 10,
            duration: 45,
            paused: false,
            platform: Some("tiktok".into()),
            playback_mode: Some("embedded".into()),
        };
        let json = serde_json::to_string(&state).unwrap();
        let decoded: NowPlaying = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.platform.as_deref(), Some("tiktok"));
        assert_eq!(decoded.playback_mode.as_deref(), Some("embedded"));
    }
}
