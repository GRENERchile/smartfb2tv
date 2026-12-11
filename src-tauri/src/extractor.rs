use regex::Regex;
use serde::Serialize;
use std::time::Duration;
use url::Url;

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

fn is_facebook_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "facebook.com"
        || host.ends_with(".facebook.com")
        || host == "fb.com"
        || host.ends_with(".fb.com")
        || host == "fb.watch"
}

fn normalize_facebook_url(raw: &str) -> Result<Url, String> {
    let candidate = raw
        .split_whitespace()
        .find(|part| part.starts_with("http://") || part.starts_with("https://"))
        .unwrap_or(raw)
        .trim_matches(|c: char| matches!(c, '"' | '\'' | '<' | '>' | '(' | ')' | '[' | ']' | ',' | ';' | '.'));

    let with_scheme = if candidate.contains("://") {
        candidate.to_string()
    } else {
        format!("https://{candidate}")
    };

    let mut url = Url::parse(&with_scheme)
        .map_err(|_| "El enlace no tiene un formato URL válido.".to_string())?;

    if !matches!(url.scheme(), "http" | "https") {
        return Err("Solo se admiten enlaces HTTP o HTTPS de Facebook.".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("El enlace contiene credenciales no permitidas.".into());
    }

    let host = url.host_str().unwrap_or_default();
    if !is_facebook_host(host) {
        return Err("El enlace no pertenece a Facebook ni a fb.watch.".into());
    }

    if let Some(port) = url.port() {
        if port != 80 && port != 443 {
            return Err("El enlace contiene un puerto no permitido.".into());
        }
    }

    if url.scheme() == "http" {
        url.set_scheme("https").map_err(|_| "No se pudo normalizar el enlace HTTPS.".to_string())?;
    }
    url.set_fragment(None);
    Ok(url)
}

fn unescape_fb_str(raw: &str) -> String {
    let mut value = raw
        .replace("\\/", "/")
        .replace("\\u0025", "%")
        .replace("\\u0026", "&")
        .replace("\\u003C", "<")
        .replace("\\u003E", ">")
        .replace("&quot;", "\"")
        .replace("&#34;", "\"")
        .replace("&#x2F;", "/")
        .replace("&#47;", "/")
        .replace("&#x26;", "&")
        .replace("&amp;", "&")
        .replace("&apos;", "'");

    let unicode_re = Regex::new(r"\\u([0-9a-fA-F]{4})").unwrap();
    value = unicode_re
        .replace_all(&value, |caps: &regex::Captures<'_>| {
            u32::from_str_radix(&caps[1], 16)
                .ok()
                .and_then(char::from_u32)
                .unwrap_or('\u{FFFD}')
                .to_string()
        })
        .into_owned();
    value
}

fn json_string_field(haystack: &str, field: &str) -> Option<String> {
    let pattern = format!(
        r#""{}"\s*:\s*"((?:\\.|[^"\\])*)""#,
        regex::escape(field)
    );
    let re = Regex::new(&pattern).ok()?;
    let value = re.captures(haystack)?.get(1)?.as_str();
    let value = unescape_fb_str(value);
    let value = if value.starts_with("//") {
        format!("https:{value}")
    } else {
        value
    };
    value.starts_with("http").then_some(value)
}

fn meta_content(html: &str, wanted: &str) -> Option<String> {
    let tag_re = Regex::new(r"(?is)<meta\b[^>]*>").ok()?;
    let attr_re = Regex::new(r#"(?is)([a-zA-Z_:][-a-zA-Z0-9_:.]*)\s*=\s*(?:"([^"]*)"|'([^']*)')"#).ok()?;

    for tag in tag_re.find_iter(html) {
        let mut property = String::new();
        let mut name = String::new();
        let mut content = String::new();

        for attr in attr_re.captures_iter(tag.as_str()) {
            let key = attr.get(1)?.as_str().to_ascii_lowercase();
            let value = attr.get(2).or_else(|| attr.get(3))
                .map(|m| unescape_fb_str(m.as_str()))
                .unwrap_or_default();
            match key.as_str() {
                "property" => property = value,
                "name" => name = value,
                "content" => content = value,
                _ => {}
            }
        }

        if property.eq_ignore_ascii_case(wanted) || name.eq_ignore_ascii_case(wanted) {
            if content.starts_with("http") || !content.is_empty() {
                return Some(content);
            }
        }
    }
    None
}

fn extract_stream_url(html: &str) -> Option<String> {
    for field in [
        "browser_native_hd_url",
        "playable_url_quality_hd",
        "hd_src",
        "browser_native_sd_url",
        "playable_url",
        "sd_src",
        "video_url",
    ] {
        if let Some(url) = json_string_field(html, field) {
            return Some(url);
        }
    }

    for property in ["og:video:url", "og:video:secure_url", "og:video"] {
        if let Some(url) = meta_content(html, property) {
            if url.starts_with("http") {
                return Some(url);
            }
        }
    }
    None
}

fn looks_like_login_wall(html: &str, final_url: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    let url = final_url.to_ascii_lowercase();
    url.contains("/login")
        || url.contains("/checkpoint")
        || lower.contains("login_form")
        || lower.contains("login_attempt")
        || lower.contains("log in to facebook")
        || lower.contains("inicia sesión en facebook")
        || lower.contains("inicia sesión para continuar")
}

fn safe_url_label(url: &Url) -> String {
    let mut safe = url.clone();
    safe.set_query(None);
    safe.set_fragment(None);
    let _ = safe.set_username("");
    let _ = safe.set_password(None);
    safe.to_string()
}

fn diagnostic_body_preview(raw: &str) -> String {
    let without_tags = Regex::new(r"(?is)<[^>]+>")
        .unwrap()
        .replace_all(raw, " ");
    let without_secrets = Regex::new(
        r#"(?i)(access_token|sessionid|fb_dtsg|lsd|cookie)\s*[:=]\s*[^&\s,;"']+"#,
    )
    .unwrap()
    .replace_all(&without_tags, "$1=[redactado]");
    let without_urls = Regex::new(r#"(?i)https?://[^\s"'<>]+"#)
        .unwrap()
        .replace_all(&without_secrets, "[URL omitida]");
    let printable: String = without_urls
        .chars()
        .filter(|c| !c.is_control() || *c == ' ' || *c == '\n' || *c == '\t')
        .collect();
    let compact = printable.split_whitespace().take(48).collect::<Vec<_>>().join(" ");
    let preview: String = compact.chars().take(240).collect();
    if preview.is_empty() {
        "cuerpo vacío o no legible".to_string()
    } else {
        preview
    }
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
    let initial_url = normalize_facebook_url(fb_url)?;

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let allowed_host = attempt.url().host_str().map(is_facebook_host).unwrap_or(false);
            if attempt.url().scheme() == "https"
                && attempt.previous().len() < 8
                && allowed_host
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("No se pudo iniciar el extractor: {e}"))?;

    let mut candidates = vec![initial_url.clone()];
    let alternate_host = match initial_url.host_str() {
        Some("facebook.com" | "www.facebook.com") => Some("m.facebook.com"),
        Some("m.facebook.com") => Some("www.facebook.com"),
        _ => None,
    };
    if let Some(host) = alternate_host {
        let mut alternate = initial_url.clone();
        if alternate.set_host(Some(host)).is_ok() {
            candidates.push(alternate);
        }
    }

    let user_agent = "Mozilla/5.0 (Linux; Android 13; Mobile) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Mobile Safari/537.36";
    let mut last_error = "Facebook no entregó un flujo de vídeo público reconocible.".to_string();
    let mut attempt_diagnostics: Vec<String> = Vec::new();

    for candidate in candidates {
        let response = client
            .get(candidate.clone())
            .header("User-Agent", user_agent)
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .header("Accept-Language", "es-CL,es;q=0.9,en;q=0.7")
            .header("Referer", "https://www.facebook.com/")
            .send()
            .await;

        let response = match response {
            Ok(r) => r,
            Err(e) => {
                let reason = if e.is_timeout() {
                    "tiempo de espera agotado"
                } else if e.is_connect() {
                    "no se pudo establecer conexión"
                } else {
                    "fallo en la solicitud HTTP"
                };
                last_error = format!("Error de red al consultar Facebook: {reason}.");
                attempt_diagnostics.push(format!("{}: {reason}", safe_url_label(&candidate)));
                continue;
            }
        };

        let mut response = response;
        let status = response.status();
        let final_url = response.url().clone();

        if !status.is_success() {
            let content_type = response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("no indicado")
                .to_string();
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .map(|value| {
                    Url::parse(value)
                        .map(|url| safe_url_label(&url))
                        .unwrap_or_else(|_| "[destino relativo omitido]".to_string())
                })
                .unwrap_or_else(|| "no indicada".to_string());
            let body_preview = match response.chunk().await {
                Ok(Some(bytes)) => diagnostic_body_preview(&String::from_utf8_lossy(&bytes[..bytes.len().min(4096)])),
                Ok(None) => "cuerpo vacío".to_string(),
                Err(_) => "no se pudo leer el cuerpo de error".to_string(),
            };
            let details = format!(
                "Solicitud GET de página; solicitada={}, final={}, Content-Type={}, Location={}, respuesta={}",
                safe_url_label(&candidate),
                safe_url_label(&final_url),
                content_type,
                location,
                body_preview
            );

            last_error = match status.as_u16() {
                400 => format!("Facebook rechazó la solicitud inicial (HTTP 400). {details}"),
                401 | 403 => format!("Facebook restringió el acceso; esto no demuestra por sí solo que el vídeo sea privado. {details}"),
                404 => format!("Facebook no encontró el contenido; comprueba que el enlace siga vigente. {details}"),
                429 => format!("Facebook limitó temporalmente las solicitudes. {details}"),
                _ => format!("Facebook respondió con HTTP {}. {details}", status.as_u16()),
            };
            attempt_diagnostics.push(last_error.clone());
            continue;
        }

        let final_url = final_url.to_string();
        let html = match response.text().await {
            Ok(body) => body,
            Err(e) => {
                last_error = format!("Error leyendo la página de Facebook: {e}");
                continue;
            }
        };

        if looks_like_login_wall(&html, &final_url) {
            last_error = "Este contenido requiere iniciar sesión en Facebook. SmartFB2TV solo procesa enlaces públicos sin autenticación.".into();
            attempt_diagnostics.push(format!("Página accesible con formulario o redirección de inicio de sesión: {}", safe_url_label(&Url::parse(&final_url).unwrap_or_else(|_| initial_url.clone()))));
            continue;
        }

        let Some(stream_url) = extract_stream_url(&html) else {
            last_error = "Facebook entregó la página, pero no expuso un flujo de vídeo público. Puede ser una publicación privada, una página de acceso restringido o un formato aún no compatible.".into();
            attempt_diagnostics.push(format!("HTTP 200 sin URL multimedia reconocida: {}", safe_url_label(&Url::parse(&final_url).unwrap_or_else(|_| initial_url.clone()))));
            continue;
        };

        let title = meta_content(&html, "og:title")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Vídeo de Facebook".to_string());

        let thumbnail = meta_content(&html, "og:image").unwrap_or_default();
        let captions_url = json_string_field(&html, "captions_url");
        let mut native_vtt = None;

        if let Some(cap_url) = captions_url {
            if let Ok(cap_resp) = client
                .get(&cap_url)
                .header("User-Agent", user_agent)
                .header("Referer", &final_url)
                .send()
                .await
            {
                if cap_resp.status().is_success() {
                    if let Ok(text) = cap_resp.text().await {
                        if text.trim_start().starts_with("WEBVTT") {
                            native_vtt = Some(text);
                        } else if text.contains("-->") {
                            native_vtt = Some(srt_to_vtt(&text));
                        }
                    }
                }
            }
        }

        return Ok(FbVideoInfo {
            id: simple_hash(&final_url),
            fb_url: final_url,
            title,
            uploader: "Facebook".to_string(),
            thumbnail,
            stream_url,
            native_vtt,
        });
    }

    if attempt_diagnostics.is_empty() {
        Err(last_error)
    } else {
        Err(format!(
            "{last_error} Diagnóstico de intentos: {}",
            attempt_diagnostics.join(" || ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_supported_facebook_hosts() {
        assert!(normalize_facebook_url("https://www.facebook.com/watch/?v=123").is_ok());
        assert!(normalize_facebook_url("https://m.facebook.com/reel/123").is_ok());
        assert!(normalize_facebook_url("https://fb.watch/abc123/").is_ok());
    }

    #[test]
    fn rejects_non_facebook_and_local_urls() {
        assert!(normalize_facebook_url("http://127.0.0.1:9876/").is_err());
        assert!(normalize_facebook_url("https://example.com/video").is_err());
        assert!(normalize_facebook_url("file:///etc/passwd").is_err());
        assert!(normalize_facebook_url("https://user:pass@facebook.com/watch/?v=123").is_err());
    }

    #[test]
    fn extracts_escaped_video_url() {
        let html = r#"<script>{"browser_native_hd_url":"https:\/\/video.xx.fbcdn.net\/v\/123.mp4?x=1\u0026y=2"}</script>"#;
        let url = extract_stream_url(html).unwrap();
        assert_eq!(url, "https://video.xx.fbcdn.net/v/123.mp4?x=1&y=2");
    }

    #[test]
    fn reads_meta_attributes_in_either_order() {
        let html = r#"<meta content="https://cdn.example/video.mp4" property="og:video">"#;
        assert_eq!(meta_content(html, "og:video").as_deref(), Some("https://cdn.example/video.mp4"));
    }

    #[test]
    fn diagnostics_redact_url_query_and_credentials() {
        let url = Url::parse("https://user:secret@www.facebook.com/watch/?v=123&token=private#part").unwrap();
        let label = safe_url_label(&url);
        assert_eq!(label, "https://www.facebook.com/watch/");
        assert!(!label.contains("secret"));
        assert!(!label.contains("token"));
    }

    #[test]
    fn diagnostics_redact_secrets_and_external_urls_from_error_body() {
        let preview = diagnostic_body_preview(
            r#"<html>access_token=topsecret Please retry https://example.com/path?token=secret</html>"#,
        );
        assert!(preview.contains("access_token=[redactado]"));
        assert!(!preview.contains("topsecret"));
        assert!(!preview.contains("secret"));
        assert!(preview.contains("[URL omitida]"));
    }
}
