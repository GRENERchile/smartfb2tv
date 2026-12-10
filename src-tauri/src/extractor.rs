use regex::Regex;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct FbVideoInfo {
    pub id: String,
    pub fb_url: String,
    pub title: String,
    pub uploader: String,
    pub thumbnail: String,
    pub stream_url: String,
    pub native_vtt: Option<String>,
}

fn unescape_fb_str(raw: &str) -> String {
    raw.replace("\\/", "/")
        .replace("\\u0025", "%")
        .replace("\\u0026", "&")
        .replace("\\u003C", "<")
        .replace("\\u003E", ">")
        .replace("&amp;", "&")
}

fn first_match(haystack: &str, patterns: &[&str]) -> Option<String> {
    for pat in patterns {
        if let Ok(re) = Regex::new(pat) {
            if let Some(caps) = re.captures(haystack) {
                if let Some(m) = caps.get(1) {
                    let cleaned = unescape_fb_str(m.as_str());
                    if cleaned.starts_with("http") {
                        return Some(cleaned);
                    }
                }
            }
        }
    }
    None
}

pub fn simple_hash(s: &str) -> String {
    let mut h: u64 = 14695981039346656037;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    format!("{:012x}", h)
}

fn srt_to_vtt(srt: &str) -> String {
    let re = Regex::new(r"(\d{2}:\d{2}:\d{2}),(\d{3})").unwrap();
    let body = re.replace_all(srt, "$1.$2");
    format!("WEBVTT\n\n{}", body.trim())
}

pub async fn extract_facebook_video(fb_url: &str) -> Result<FbVideoInfo, String> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(fb_url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        )
        .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
        .header("Accept-Language", "es-ES,es;q=0.9,en;q=0.8")
        .header("Sec-Fetch-Mode", "navigate")
        .send()
        .await
        .map_err(|e| format!("Error de red: {e}"))?;

    let final_url = resp.url().to_string();
    let html = resp.text().await.map_err(|e| format!("Error leyendo respuesta: {e}"))?;

    let stream_url = first_match(
        &html,
        &[
            r#""browser_native_hd_url"\s*:\s*"([^"]+)""#,
            r#""playable_url_quality_hd"\s*:\s*"([^"]+)""#,
            r#""hd_src"\s*:\s*"([^"]+)""#,
            r#""browser_native_sd_url"\s*:\s*"([^"]+)""#,
            r#""playable_url"\s*:\s*"([^"]+)""#,
            r#""sd_src"\s*:\s*"([^"]+)""#,
            r#"<meta\s+property="og:video(?::url)?"\s+content="([^"]+)""#,
        ],
    )
    .ok_or_else(|| {
        "No se encontró flujo público de video. Verifica que el video sea público y el enlace válido.".to_string()
    })?;

    let title = Regex::new(r#"<meta\s+property="og:title"\s+content="([^"]+)""#)
        .ok()
        .and_then(|re| re.captures(&html))
        .and_then(|c| c.get(1))
        .map(|m| unescape_fb_str(m.as_str()))
        .unwrap_or_else(|| "Video de Facebook".to_string());

    let thumbnail = first_match(
        &html,
        &[
            r#"<meta\s+property="og:image"\s+content="([^"]+)""#,
            r#""preferred_thumbnail"\s*:\s*\{"image"\s*:\s*\{"uri"\s*:\s*"([^"]+)""#,
        ],
    )
    .unwrap_or_default();

    let captions_url = first_match(&html, &[r#""captions_url"\s*:\s*"([^"]+)""#]);
    let mut native_vtt = None;
    if let Some(cap_url) = captions_url {
        if let Ok(cap_resp) = client.get(&cap_url).send().await {
            if let Ok(text) = cap_resp.text().await {
                if text.trim_start().starts_with("WEBVTT") {
                    native_vtt = Some(text);
                } else if text.contains("-->") {
                    native_vtt = Some(srt_to_vtt(&text));
                }
            }
        }
    }

    Ok(FbVideoInfo {
        id: simple_hash(&final_url),
        fb_url: final_url,
        title,
        uploader: "Facebook".to_string(),
        thumbnail,
        stream_url,
        native_vtt,
    })
}
