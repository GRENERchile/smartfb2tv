use crate::platform::{parse_share_url, MediaPlatform};
use reqwest::{redirect, Client};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use url::Url;

const META_GRAPH_VERSION: &str = "v27.0";
const REDIRECT_TIMEOUT_SECS: u64 = 12;

#[derive(Debug, Clone, Serialize)]
pub struct EmbeddedPlayback {
    pub platform: String,
    pub id: String,
    pub source_url: String,
    pub title: String,
    pub embed_html: Option<String>,
    pub embed_url: Option<String>,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OembedResponse {
    html: String,
}

fn matches_domain(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn restricted_redirect_client(allowed_domains: &[&str]) -> Result<Client, String> {
    let allowed: Vec<String> = allowed_domains.iter().map(|s| s.to_ascii_lowercase()).collect();
    Client::builder()
        .timeout(Duration::from_secs(REDIRECT_TIMEOUT_SECS))
        .redirect(redirect::Policy::custom(move |attempt| {
            let host = attempt.url().host_str().unwrap_or_default().to_ascii_lowercase();
            let allowed_host = allowed.iter().any(|domain| {
                host == domain.as_str() || host.ends_with(&format!(".{domain}"))
            });
            if attempt.url().scheme() == "https"
                && attempt.previous().len() < 8
                && allowed_host
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .user_agent("Mozilla/5.0 (compatible; SmartFB2TV/1.0)")
        .build()
        .map_err(|e| format!("No se pudo preparar la resolución segura del enlace: {e}"))
}

async fn follow_allowed_redirects(
    mut url: Url,
    allowed_domains: &[&str],
) -> Result<Url, String> {
    url.set_scheme("https")
        .map_err(|_| "No se pudo normalizar el enlace a HTTPS.".to_string())?;
    let client = restricted_redirect_client(allowed_domains)?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("No se pudo resolver el enlace corto: {e}"))?;

    if response.status().is_redirection() {
        return Err("La redirección apunta fuera de los dominios permitidos o no pudo completarse.".to_string());
    }

    let final_url = response.url().clone();
    let host = final_url.host_str().unwrap_or_default().to_ascii_lowercase();
    let allowed = allowed_domains.iter().any(|domain| matches_domain(&host, domain));
    if !allowed {
        return Err("La URL final no pertenece a la plataforma esperada.".to_string());
    }
    Ok(final_url)
}

fn normalized_instagram_url(url: &Url) -> Result<Url, String> {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if !matches_domain(&host, "instagram.com") {
        return Err("El enlace no terminó en un dominio de Instagram permitido.".to_string());
    }

    let segments: Vec<&str> = url.path_segments()
        .map(|parts| parts.filter(|part| !part.is_empty()).collect())
        .unwrap_or_default();

    if segments.len() < 2 || !matches!(segments[0], "p" | "reel") {
        return Err("Instagram: solo se admiten publicaciones y Reels públicos. Stories y otros tipos no están soportados.".to_string());
    }

    let mut canonical = url.clone();
    canonical.set_scheme("https").map_err(|_| "No se pudo normalizar el enlace de Instagram.".to_string())?;
    canonical.set_host(Some("www.instagram.com"))
        .map_err(|_| "No se pudo normalizar el host de Instagram.".to_string())?;
    canonical.set_query(None);
    canonical.set_fragment(None);
    Ok(canonical)
}

fn tiktok_video_id(url: &Url) -> Option<String> {
    let segments: Vec<&str> = url.path_segments()?.filter(|part| !part.is_empty()).collect();
    let index = segments.iter().position(|part| *part == "video")?;
    let id = *segments.get(index + 1)?;
    if id.len() >= 8 && id.chars().all(|c| c.is_ascii_digit()) {
        Some(id.to_string())
    } else {
        None
    }
}

fn tiktok_player_url(id: &str) -> String {
    format!(
        "https://www.tiktok.com/player/v1/{id}?controls=1&play_button=1&progress_bar=1&fullscreen_button=1&autoplay=1"
    )
}

fn meta_oembed_url(platform: MediaPlatform, source_url: &Url) -> Result<Url, String> {
    let endpoint = match platform {
        MediaPlatform::Facebook => "oembed_video",
        MediaPlatform::Instagram => "instagram_oembed",
        MediaPlatform::TikTok => {
            return Err("TikTok no utiliza el endpoint oEmbed de Meta.".to_string());
        }
    };

    let mut api_url = Url::parse(&format!(
        "https://graph.facebook.com/{META_GRAPH_VERSION}/{endpoint}"
    ))
    .map_err(|e| format!("Endpoint oEmbed inválido: {e}"))?;

    {
        let mut query = api_url.query_pairs_mut();
        query.append_pair("url", source_url.as_str());
        query.append_pair("maxwidth", "960");
        query.append_pair("omitscript", "true");
        if platform == MediaPlatform::Facebook {
            query.append_pair("useiframe", "true");
        }
    }
    Ok(api_url)
}

async fn fetch_meta_oembed(
    platform: MediaPlatform,
    source_url: &Url,
) -> Result<String, String> {
    let api_url = meta_oembed_url(platform, source_url)?;
    let api_client = restricted_redirect_client(&["graph.facebook.com"])?;
    let response = api_client
        .get(api_url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("No se pudo consultar el servicio oficial oEmbed de Meta: {e}"))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| format!("No se pudo leer la respuesta oEmbed de Meta: {e}"))?;

    if !status.is_success() {
        return Err(format!(
            "Meta oEmbed respondió HTTP {}. El contenido puede no ser público, no permitir inserciones o no estar disponible.",
            status.as_u16()
        ));
    }

    let response: OembedResponse = serde_json::from_str(&body)
        .map_err(|_| "Meta oEmbed no devolvió un fragmento HTML reconocible.".to_string())?;

    if response.html.trim().is_empty() {
        return Err("Meta oEmbed devolvió un fragmento HTML vacío.".to_string());
    }

    Ok(response.html)
}

/// Creates an official embedded-player descriptor. Instagram oEmbed HTML is returned
/// only for rendering; its metadata and media URLs are deliberately not extracted.
pub async fn resolve_embedded(
    platform: MediaPlatform,
    raw_url: &str,
) -> Result<EmbeddedPlayback, String> {
    match platform {
        MediaPlatform::Facebook => {
            let mut source = parse_share_url(raw_url)?;
            source.set_scheme("https")
                .map_err(|_| "No se pudo normalizar el enlace de Facebook a HTTPS.".to_string())?;
            let host = source.host_str().unwrap_or_default().to_ascii_lowercase();
            if matches_domain(&host, "fb.watch") || matches_domain(&host, "fb.com") {
                source = follow_allowed_redirects(
                    source,
                    &["facebook.com", "fb.watch", "fb.com"],
                ).await?;
            }
            let html = fetch_meta_oembed(platform, &source).await?;
            let id = format!("fb_{}", stable_hash(source.as_str()));
            Ok(EmbeddedPlayback {
                platform: platform.as_str().to_string(),
                id,
                source_url: source.to_string(),
                title: "Vídeo de Facebook".to_string(),
                embed_html: Some(html),
                embed_url: None,
                diagnostic: None,
            })
        }
        MediaPlatform::Instagram => {
            let mut source = parse_share_url(raw_url)?;
            let host = source.host_str().unwrap_or_default().to_ascii_lowercase();
            if matches_domain(&host, "instagr.am") {
                source = follow_allowed_redirects(source, &["instagr.am", "instagram.com"]).await?;
            }
            let source = normalized_instagram_url(&source)?;
            let html = fetch_meta_oembed(platform, &source).await?;
            let id = format!("ig_{}", stable_hash(source.as_str()));
            Ok(EmbeddedPlayback {
                platform: platform.as_str().to_string(),
                id,
                source_url: source.to_string(),
                title: "Contenido de Instagram".to_string(),
                embed_html: Some(html),
                embed_url: None,
                diagnostic: None,
            })
        }
        MediaPlatform::TikTok => {
            let mut source = parse_share_url(raw_url)?;
            source.set_scheme("https")
                .map_err(|_| "No se pudo normalizar el enlace de TikTok a HTTPS.".to_string())?;
            let host = source.host_str().unwrap_or_default().to_ascii_lowercase();
            if !matches_domain(&host, "tiktok.com") {
                return Err("El enlace no pertenece a TikTok.".to_string());
            }

            let mut id = tiktok_video_id(&source);
            if id.is_none() {
                source = follow_allowed_redirects(
                    source,
                    &["tiktok.com"],
                ).await?;
                id = tiktok_video_id(&source);
            }
            let id = id.ok_or_else(|| {
                "TikTok: no se encontró un identificador de vídeo en la URL final.".to_string()
            })?;

            Ok(EmbeddedPlayback {
                platform: platform.as_str().to_string(),
                id: id.clone(),
                source_url: source.to_string(),
                title: format!("Vídeo de TikTok · {id}"),
                embed_html: None,
                embed_url: Some(tiktok_player_url(&id)),
                diagnostic: None,
            })
        }
    }
}

fn stable_hash(value: &str) -> String {
    let mut hash: u64 = 14695981039346656037;
    for byte in value.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    format!("{hash:012x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instagram_allows_only_public_post_and_reel_routes() {
        let reel = Url::parse("https://www.instagram.com/reel/ABC123/?igsh=tracking").unwrap();
        let normalized = normalized_instagram_url(&reel).unwrap();
        assert_eq!(normalized.as_str(), "https://www.instagram.com/reel/ABC123/");

        let post = Url::parse("https://instagram.com/p/XYZ987/").unwrap();
        assert!(normalized_instagram_url(&post).is_ok());

        let story = Url::parse("https://www.instagram.com/stories/user/123/").unwrap();
        assert!(normalized_instagram_url(&story).is_err());
    }

    #[test]
    fn extracts_tiktok_video_id_from_canonical_url() {
        let url = Url::parse("https://www.tiktok.com/@creator/video/1234567890123456789").unwrap();
        assert_eq!(tiktok_video_id(&url).as_deref(), Some("1234567890123456789"));
    }

    #[test]
    fn share_url_parser_rejects_credentials_and_nonstandard_ports() {
        assert!(parse_share_url("https://user:pass@www.tiktok.com/@x/video/123456789").is_err());
        assert!(parse_share_url("https://www.tiktok.com:9443/@x/video/123456789").is_err());
        assert!(parse_share_url("file:///tmp/video.mp4").is_err());
    }

    #[test]
    fn rejects_invalid_tiktok_video_ids() {
        let url = Url::parse("https://www.tiktok.com/@creator/video/not-a-number").unwrap();
        assert!(tiktok_video_id(&url).is_none());
    }

    #[test]
    fn builds_official_tiktok_embed_player_url() {
        assert_eq!(
            tiktok_player_url("123456789"),
            "https://www.tiktok.com/player/v1/123456789?controls=1&play_button=1&progress_bar=1&fullscreen_button=1&autoplay=1"
        );
    }

    #[test]
    fn meta_oembed_url_uses_official_endpoint_and_encodes_share_url() {
        let source = Url::parse("https://www.instagram.com/reel/ABC123/").unwrap();
        let api = meta_oembed_url(MediaPlatform::Instagram, &source).unwrap();
        assert_eq!(api.host_str(), Some("graph.facebook.com"));
        assert!(api.path().ends_with("/instagram_oembed"));
        let pairs: Vec<(String, String)> = api.query_pairs().map(|(a, b)| (a.into(), b.into())).collect();
        assert!(pairs.iter().any(|(k, v)| k == "url" && v == source.as_str()));
    }
}
