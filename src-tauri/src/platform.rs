use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaPlatform {
    Facebook,
    Instagram,
    TikTok,
}

impl MediaPlatform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Facebook => "facebook",
            Self::Instagram => "instagram",
            Self::TikTok => "tiktok",
        }
    }
}

fn matches_domain(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// Parses a user-supplied share URL. Credentials and non-standard ports are rejected.
/// This does not make network requests or follow redirects.
pub fn parse_share_url(raw: &str) -> Result<Url, String> {
    let candidate = raw
        .split_whitespace()
        .find(|part| part.starts_with("http://") || part.starts_with("https://"))
        .unwrap_or(raw.trim())
        .trim_matches(|c: char| {
            matches!(c, '"' | '\'' | '<' | '>' | '(' | ')' | '[' | ']' | ',' | ';' | '.')
        });

    if candidate.is_empty() {
        return Err("No se recibió una URL.".to_string());
    }

    let with_scheme = if candidate.contains("://") {
        candidate.to_string()
    } else {
        format!("https://{candidate}")
    };

    let url = Url::parse(&with_scheme)
        .map_err(|_| "El enlace no tiene un formato URL válido.".to_string())?;

    if !matches!(url.scheme(), "http" | "https") {
        return Err("Solo se admiten enlaces HTTP o HTTPS.".to_string());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("El enlace contiene credenciales no permitidas.".to_string());
    }
    if let Some(port) = url.port() {
        if port != 80 && port != 443 {
            return Err("El enlace contiene un puerto no permitido.".to_string());
        }
    }
    Ok(url)
}

/// Identifies a supported platform from the URL host only.
/// Short-link destinations are resolved by the platform-specific adapter.
pub fn detect_media_platform(raw: &str) -> Result<MediaPlatform, String> {
    let url = parse_share_url(raw)?;
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();

    if matches_domain(&host, "facebook.com")
        || matches_domain(&host, "fb.com")
        || matches_domain(&host, "fb.watch")
    {
        return Ok(MediaPlatform::Facebook);
    }

    if matches_domain(&host, "instagram.com") || matches_domain(&host, "instagr.am") {
        return Ok(MediaPlatform::Instagram);
    }

    if matches_domain(&host, "tiktok.com") {
        return Ok(MediaPlatform::TikTok);
    }

    Err("El enlace no pertenece a Facebook, Instagram ni TikTok.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_facebook_host_variants() {
        for url in [
            "https://www.facebook.com/watch/?v=123",
            "https://m.facebook.com/reel/123",
            "https://fb.watch/abc123/",
            "https://www.fb.com/share/v/123",
        ] {
            assert_eq!(detect_media_platform(url).unwrap(), MediaPlatform::Facebook);
        }
    }

    #[test]
    fn detects_instagram_posts_and_reels() {
        for url in [
            "https://www.instagram.com/reel/ABC123/",
            "https://instagram.com/p/ABC123/",
            "https://instagr.am/p/ABC123/",
        ] {
            assert_eq!(detect_media_platform(url).unwrap(), MediaPlatform::Instagram);
        }
    }

    #[test]
    fn detects_tiktok_video_and_short_links() {
        for url in [
            "https://www.tiktok.com/@creator/video/123456789",
            "https://vm.tiktok.com/ZMabc123/",
            "https://vt.tiktok.com/ZMabc123/",
        ] {
            assert_eq!(detect_media_platform(url).unwrap(), MediaPlatform::TikTok);
        }
    }

    #[test]
    fn rejects_lookalike_domains_and_non_http_schemes() {
        assert!(detect_media_platform("https://facebook.com.example.org/video").is_err());
        assert!(detect_media_platform("https://notinstagram.com/reel/123").is_err());
        assert!(detect_media_platform("file:///etc/passwd").is_err());
        assert!(detect_media_platform("").is_err());
    }

    #[test]
    fn accepts_a_bare_share_url() {
        assert_eq!(
            detect_media_platform("www.tiktok.com/@creator/video/123"),
            Ok(MediaPlatform::TikTok)
        );
    }
}
