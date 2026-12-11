# Arquitectura y evolución de SmartFB2TV

## Alcance de este documento

Describe el diseño observado en `main` (v1.2.1) y el plan incremental para admitir enlaces de Facebook, Instagram y TikTok sin reemplazar la arquitectura funcional de recepción y control.

Esta primera intervención incorpora diagnósticos HTTP más informativos para Facebook y un detector común de dominios/plataformas. **No declara todavía soporte de reproducción para Instagram o TikTok.**

## Arquitectura actual

```text
Teléfono
  └─ navegador / Compartir → SFb2TV
       └─ HTTP + WebSocket (PIN) ───────────────┐
                                               │
PC / Android TV                                ▼
  ├─ Tauri 2 + WebView                 Rust / Axum
  │   └─ ui/index.html + app.js        ├─ /, /ws, /cast
  │       └─ HTML5 <video>             ├─ /stream/:id (proxy)
  │                                    ├─ /subs/:file
  └─ Rust multimedia                   └─ comandos Tauri
      ├─ extractor.rs (Facebook)
      ├─ subtitles.rs
      └─ lib.rs (estado, cola, historial, proxy, Roku)

Roku
  └─ BrightScript + SceneGraph Video (streamFormat=mp4)
```

### Componentes

| Ruta | Función | Restricción observada |
|---|---|---|
| `src-tauri/src/lib.rs` | Estado, comandos Tauri, servidor Axum, QR/PIN, WebSocket, proxy, subtítulos, descargas y casting | Concentra varias responsabilidades; actualmente llama directamente al extractor Facebook |
| `src-tauri/src/extractor.rs` | Normalización Facebook, GET de página, lectura de HTML/metadata y búsqueda de URL de vídeo | Depende de nombres/campos internos presentes en el HTML |
| `src-tauri/src/platform.rs` | Detector de plataforma por host | Primera capa de reconocimiento; no resuelve redirecciones ni extrae contenido |
| `ui/index.html`, `ui/app.js`, `ui/style.css` | Reproductor HTML5, interfaz, D-pad, cola, historial y controles | El flujo de reproducción invoca actualmente `open_facebook_video` |
| `src-tauri/src/remote_ui.html` | Control remoto web servido al teléfono | Protocolo WebSocket existente debe mantenerse |
| `patch_android.py` | Parches al Android generado: icono, banner, filtros de launcher y recepción de enlaces compartidos | El código Android se genera en el build y no se versiona en `src-tauri/gen` |
| `roku/` | Receptor de URL y reproducción SceneGraph | El nodo Video actual consume MP4; no dispone de WebView |
| `.github/workflows/release.yml` | Build y publicación de Linux, Android y Roku | Android sigue separado de la publicación base Linux/Roku |

## Flujo actual de reproducción Facebook

1. Android recibe `ACTION_SEND` en `MainActivity.kt` y transfiere el texto a `window.onAndroidShared`.
2. La interfaz invoca `open_facebook_video`.
3. Rust llama a `extract_facebook_video`.
4. El extractor consulta la página compartida mediante Reqwest.
5. Busca campos como `browser_native_hd_url`, `playable_url`, `hd_src` y metadatos `og:video`.
6. Si encuentra una URL, `lib.rs` la almacena y entrega una URL local `/stream/:id`.
7. El proxy vuelve a solicitar el recurso al CDN; la interfaz lo reproduce mediante HTML5 `<video>`.

La solicitud de la página y la solicitud al CDN son etapas independientes y deben reportar errores independientes.

## Contratos propuestos

### Plataforma

`MediaPlatform` identifica Facebook, Instagram o TikTok a partir de un host permitido. La identificación no implica que un enlace sea público, válido, reproducible o compatible con un dispositivo.

### Adaptador

Cada adaptador tendrá responsabilidades explícitas:

- Reconocer y normalizar enlaces de su plataforma.
- Resolver redirecciones únicamente dentro de dominios permitidos.
- Seleccionar una estrategia admitida.
- Devolver un resultado tipado y un diagnóstico de etapa.
- No intentar acceder a contenido privado, autenticación ajena, DRM ni mecanismos de evasión.

### Fuente de reproducción

El gestor común deberá aceptar resultados equivalentes a:

- **Direct:** URL multimedia, MIME, referer y encabezados de reproducción permitidos.
- **Embedded:** reproductor oficial embebido y capacidades documentadas de control.
- **Unsupported:** plataforma/formato no disponible en el dispositivo.
- **Failed:** etapa, categoría, estado HTTP o código del proveedor y mensaje útil.

### Diagnóstico

El diagnóstico técnico mínimo registrará plataforma, etapa, URL solicitada y final sin query/fragment, estado HTTP, Content-Type, Location segura y una pequeña muestra saneada del cuerpo de error. Nunca debe registrar cookies, tokens ni URLs firmadas completas.

## Estrategia por plataforma

### Facebook

- Mantener el extractor directo actual como primera ruta para no romper la funcionalidad existente.
- Separar el GET de la página del GET del CDN.
- Añadir diagnóstico antes de cambiar User-Agent, encabezados o mecanismo de resolución.
- Evaluar el reproductor oficial de inserción como alternativa para contenido público que no expone una URL directa.
- No inferir privacidad a partir de HTTP 400.

### Instagram

- Utilizar el endpoint oficial oEmbed de Meta exclusivamente para insertar el HTML oficial devuelto.
- No extraer URLs CDN, no transformar la respuesta en una fuente directa y no persistir su metadata.
- Reels y publicaciones públicas pueden ser candidatos; Stories y cuentas privadas/restringidas quedan fuera del alcance documentado.

### TikTok

- Reconocer URL canónica y enlaces cortos.
- Resolver enlaces cortos con límites de redirección y allowlist de hosts TikTok.
- Utilizar el Embed Player oficial `/player/v1/{video_id}`, incluyendo validación de origen y emisor de mensajes `postMessage`.
- No extraer URL CDN por scraping.

## Compatibilidad y conservación

- Mantener sin cambios el PIN QR, `get_remote_pairing`, `/ws`, `/cast`, `window.onAndroidShared` y los mensajes de control actuales.
- Mantener inicialmente los campos serializados históricos `fb_url` para no romper archivos JSON ni clientes remotos v1.2.1. La migración a un nombre neutral se realizará con lectura compatible y pruebas de datos existentes.
- Linux y Android pueden compartir la interfaz web y el reproductor HTML5.
- Roku conserva su ruta MP4 actual. Los formatos que necesiten un reproductor embebido no deben anunciarse como compatibles con Roku hasta disponer de una solución específica.
- Media3/ExoPlayer es una posible mejora Android posterior, no un sustituto del embed oficial ni una corrección para HTTP 400.

## Referencias oficiales

- [Meta Graph API oEmbed Video](https://developers.facebook.com/docs/graph-api/reference/oembed-video/)
- [Meta Facebook Embedded Video Player](https://developers.facebook.com/docs/plugins/embedded-video-player/)
- [Meta Instagram oEmbed](https://developers.facebook.com/docs/instagram-platform/instagram-api-with-instagram-login/oembed/)
- [TikTok Embed Player](https://developers.tiktok.com/doc/embed-player/)
- [Android WebView media playback](https://developer.android.com/reference/android/webkit/WebSettings#setMediaPlaybackRequiresUserGesture(boolean))
- [Tauri 2 mobile plugins](https://v2.tauri.app/develop/plugins/)

