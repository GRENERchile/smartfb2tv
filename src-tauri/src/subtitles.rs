use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[cfg(feature = "local-whisper")]
pub async fn generate_whisper_vtt_chunked(
    vid: String,
    run_id: u64,
    stream_url: String,
    data_dir: PathBuf,
    lang: String,
    model_tier: String,
    vtts: Arc<Mutex<HashMap<String, String>>>,
    statuses: Arc<Mutex<HashMap<String, String>>>,
    active_run: Arc<Mutex<(String, u64)>>,
) {
    use std::process::Command;
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

    let model_dir = data_dir.join("models");
    if let Err(e) = std::fs::create_dir_all(&model_dir) {
        statuses.lock().unwrap().insert(vid, format!("error: {e}"));
        return;
    }

    let (model_filename, model_url) = if model_tier == "tiny" {
        ("ggml-tiny.bin", "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin")
    } else {
        ("ggml-base.bin", "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin")
    };
    let model_path = model_dir.join(model_filename);

    if !model_path.exists() {
        statuses.lock().unwrap().insert(vid.clone(), "downloading_model".into());
        match reqwest::get(model_url).await {
            Ok(resp) => match resp.bytes().await {
                Ok(bytes) => {
                    if let Err(e) = std::fs::write(&model_path, &bytes) {
                        statuses.lock().unwrap().insert(vid, format!("error: {e}"));
                        return;
                    }
                }
                Err(e) => {
                    statuses.lock().unwrap().insert(vid, format!("error: {e}"));
                    return;
                }
            },
            Err(e) => {
                statuses.lock().unwrap().insert(vid, format!("error: {e}"));
                return;
            }
        }
    }

    if *active_run.lock().unwrap() != (vid.clone(), run_id) {
        return;
    }

    statuses.lock().unwrap().insert(vid.clone(), "processing".into());
    let model_str = model_path.to_string_lossy().to_string();

    let _ = tokio::task::spawn_blocking(move || {
        let Ok(ctx) = WhisperContext::new_with_params(&model_str, WhisperContextParameters::default()) else {
            statuses.lock().unwrap().insert(vid, "error: no cargo modelo Whisper".into());
            return;
        };

        let mut acc_vtt = String::from("WEBVTT\n\n");
        let chunk_secs: u64 = 30;
        let tmp_wav = std::env::temp_dir().join(format!("sfb2tv_{}_{}.wav", vid, run_id));

        let translate_to_en = lang == "translate_en";
        let lang_code: Option<&str> = match lang.as_str() {
            "auto" | "translate_en" => None,
            other => Some(other),
        };

        for idx in 0..400u64 {
            if *active_run.lock().unwrap() != (vid.clone(), run_id) {
                break;
            }
            let start_sec = idx * chunk_secs;
            let status = Command::new("ffmpeg")
                .args([
                    "-y", "-loglevel", "error",
                    "-ss", &start_sec.to_string(),
                    "-t", &chunk_secs.to_string(),
                    "-i", &stream_url,
                    "-vn", "-acodec", "pcm_s16le", "-ar", "16000", "-ac", "1",
                    tmp_wav.to_str().unwrap(),
                ])
                .status();

            if !matches!(status, Ok(s) if s.success()) {
                break;
            }
            let Ok(wav_bytes) = std::fs::read(&tmp_wav) else { break; };
            let _ = std::fs::remove_file(&tmp_wav);
            if wav_bytes.len() <= 44 {
                break;
            }

            let samples: Vec<f32> = wav_bytes[44..]
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
                .collect();

            if let Ok(mut state) = ctx.create_state() {
                let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
                params.set_n_threads(4);
                params.set_language(lang_code);
                params.set_translate(translate_to_en);
                params.set_no_context(true);
                params.set_print_special(false);
                params.set_print_progress(false);
                params.set_print_realtime(false);
                params.set_print_timestamps(false);

                if state.full(params, &samples).is_ok() {
                    let n = state.full_n_segments().unwrap_or(0);
                    let offset_ms = (start_sec as i64) * 1000;
                    for i in 0..n {
                        if let Ok(text) = state.full_get_segment_text(i) {
                            let clean = text.replace("-->", "-").trim().to_string();
                            if clean.is_empty() {
                                continue;
                            }
                            let t0 = (state.full_get_segment_t0(i).unwrap_or(0) * 10).max(0) + offset_ms;
                            let t1 = (state.full_get_segment_t1(i).unwrap_or(0) * 10).max(0) + offset_ms;
                            if t1 > t0 {
                                acc_vtt.push_str(&format!("{} --> {}\n{}\n\n", fmt_ms(t0), fmt_ms(t1), clean));
                            }
                        }
                    }
                    if *active_run.lock().unwrap() == (vid.clone(), run_id) {
                        vtts.lock().unwrap().insert(vid.clone(), acc_vtt.clone());
                        statuses.lock().unwrap().insert(vid.clone(), format!("ready:{}", idx + 1));
                    }
                }
            }
        }
        let _ = std::fs::remove_file(&tmp_wav);
        if *active_run.lock().unwrap() == (vid.clone(), run_id) {
            statuses.lock().unwrap().insert(vid, "done".into());
        }
    })
    .await;
}

#[cfg(feature = "local-whisper")]
fn fmt_ms(ms: i64) -> String {
    let total_s = ms / 1000;
    let rem_ms = ms % 1000;
    let h = total_s / 3600;
    let m = (total_s % 3600) / 60;
    let s = total_s % 60;
    format!("{:02}:{:02}:{:02}.{:03}", h, m, s, rem_ms)
}

#[cfg(not(feature = "local-whisper"))]
pub async fn generate_whisper_vtt_chunked(
    vid: String,
    _run_id: u64,
    _stream_url: String,
    _data_dir: PathBuf,
    _lang: String,
    _model_tier: String,
    _vtts: Arc<Mutex<HashMap<String, String>>>,
    statuses: Arc<Mutex<HashMap<String, String>>>,
    _active_run: Arc<Mutex<(String, u64)>>,
) {
    statuses.lock().unwrap().insert(vid, "none".into());
}
