# Arquitectura y evolución de SmartFB2TV

## Alcance de este documento

Describe el diseño observado en `main` (v1.2.1) y la primera implementación incremental de enlaces Facebook, Instagram y TikTok, sin reemplazar la arquitectura funcional de recepción y control.

Esta rama incorpora diagnóstico HTTP de Facebook, identificación común de plataformas y una primera integración de reproductores oficiales para Facebook/Instagram (Meta oEmbed) y TikTok (Embed Player). **La integración está cableada, pero la reproducción real sigue pendiente de validación en Linux/Android TV. No es todavía una versión candidata de Release.**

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
| `src-tauri/src/lib.rs` | Estado, comandos Tauri, servidor Axum, QR/PIN, WebSocket, proxy, subtítulos, descargas y casting | Concentra varias responsabilidades; ahora expone open_media como entrada común y conserva open_facebook_video |
| `src-tauri/src/extractor.rs` | Extracción directa Facebook y diagnóstico del GET inicial | Depende de nombres/campos internos del HTML de Facebook; la extracción no es contrato estable |
| `src-tauri/src/platform.rs` | Parseo seguro de URL e identificación de Facebook, Instagram y TikTok | No resuelve redirecciones por sí solo; la resolución corta pertenece a adaptadores |
| `src-tauri/src/adapters.rs` | Meta oEmbed para Facebook/Instagram y TikTok Embed Player; resolución limitada de URL cortas | No extrae URL CDN; oEmbed se conserva como HTML oficial de inserción |
| `ui/index.html`, `ui/app.js`, `ui/style.css` | Reproductor HTML5 + iframe, D-pad, cola, historial y controles | TikTok ofrece control por postMessage; Instagram conserva sus controles integrados |
| `patch_android.py` | Parches al Android generado: icono, banner, filtros de launcher y recepción de enlaces compartidos | El código Android se genera en el build y no se versiona en `src-tauri/gen` |
| `src-tauri/src/remote_ui.html` | Control móvil servido desde el equipo receptor; envía enlaces y controles por WebSocket | Mantiene los nombres de mensaje y el campo histórico `fb_url` por compatibilidad |
| `roku/` | Receptor de URL y reproducción SceneGraph | El nodo Video actual consume MP4; no dispone de WebView |
| `.github/workflows/release.yml` | Build y publicación de Linux, Android y Roku | Android sigue separado de la publicación base Linux/Roku |

## Flujo actual de recepción y reproducción

1. Android recibe ACTION_SEND en MainActivity.kt y transfiere el texto a window.onAndroidShared.
2. La interfaz llama a open_media sin cambiar el contrato histórico del receptor.
3. Rust identifica el host mediante platform.rs.
4. Facebook intenta primero extract_facebook_video; el extractor consulta la página y busca campos internos como browser_native_hd_url, playable_url, hd_src y og:video.
5. Si obtiene una URL directa, se mantiene el proxy /stream/:id y HTML5 video.
6. Si la extracción Facebook falla, adapters.rs consulta Meta oEmbed y entrega HTML oficial para un iframe.
7. Instagram utiliza Meta oEmbed como HTML de inserción; no se extrae ni conserva la metadata o URL multimedia de la respuesta.
8. TikTok obtiene el ID de vídeo y construye un iframe con el Embed Player oficial; los controles compatibles usan postMessage.
9. La reproducción directa y la integrada comparten overlay e historial, pero no todas las capacidades (subtítulos, descarga, cast) están disponibles para embeds.

La solicitud de la página y la solicitud al CDN son etapas independientes y deben reportar errores independientes.

### Solicitud HTTP que realiza el extractor Facebook

El extractor no llama a un endpoint Graph ni a una API de vídeo de Facebook. Envía un GET a la URL compartida normalizada; en determinados hosts prueba además la variante móvil o www. El cliente actual usa:

- User-Agent fijo: Chrome 124 sobre Android 13 Mobile, tanto en Linux como en Android.
- Accept: HTML/XHTML/XML y comodín.
- Accept-Language: es-CL, es y en.
- Referer: https://www.facebook.com/.
- Timeout de 20 segundos.
- Redirecciones HTTPS limitadas a hosts Facebook y máximo ocho saltos.
- No incorpora cookies, no comparte la sesión del navegador y no ejecuta JavaScript.

Al recibir HTML busca claves internas del documento como browser_native_hd_url, playable_url_quality_hd, hd_src, browser_native_sd_url, playable_url, sd_src y video_url, además de og:video. Es extracción por inspección del HTML, no un endpoint estable ni una API pública de reproducción.

### Solicitud del recurso multimedia

El proxy local /stream/:id hace un segundo GET a la URL CDN encontrada. Repite el User-Agent fijo, usa como Referer la URL de Facebook resuelta y reenvía Range cuando el reproductor lo solicita. Devuelve los encabezados de tipo, longitud y rango al navegador. Por ello:

- HTTP 400 del GET de página significa que Facebook rechazó la consulta de la publicación.
- Un fallo HTTP posterior del CDN significa que la URL multimedia no puede recuperarse con el contexto usado por el proxy.
- Un error HTMLMediaElement posterior puede ser carga, formato o decodificación; no demuestra cuál de los dos GET falló.

### Diferencias entre destinos

- Linux y Android ejecutan el mismo código Rust y Reqwest 0.12 con rustls-tls; el extractor usa el mismo User-Agent y los mismos encabezados en ambos destinos. Android no realiza esta solicitud desde el WebView.
- La reproducción Linux/Android usa WebView y HTML5 video/iframe.
- Roku no ejecuta este extractor como reproductor propio ni contiene WebView: recibe una URL MP4 preparada por la aplicación y la entrega al nodo Video de SceneGraph.
- El cliente HTTP nativo de Roku no debe confundirse con el cliente Reqwest que extrae el recurso en SmartFB2TV.

No hay todavía comparación binaria entre la DEB funcional del otro ordenador y el APK afectado. El HTTP 400 sólo podrá atribuirse a parámetros, cabeceras, respuesta de Facebook o diferencias del entorno tras reproducirlo con la misma URL en ambos clientes y capturar este diagnóstico.

## Contratos propuestos

### Plataforma

`MediaPlatform` identifica Facebook, Instagram o TikTok a partir de un host permitido. parse_share_url rechaza esquemas distintos de HTTP/HTTPS, credenciales en URL y puertos no estándar. La identificación no implica que un enlace sea público, válido, reproducible o compatible con un dispositivo.

### Adaptador

El módulo adapters.rs aplica estrategias separadas por variante de MediaPlatform; la siguiente refactorización puede extraer cada plataforma en un submódulo sin cambiar los contratos externos. Sus responsabilidades actuales son:

- Reconocer y normalizar enlaces de su plataforma.
- Resolver redirecciones únicamente dentro de dominios permitidos.
- Seleccionar una estrategia admitida.
- Devolver un resultado tipado y un diagnóstico de etapa.
- No intentar acceder a contenido privado, autenticación ajena, DRM ni mecanismos de evasión.

### Fuente de reproducción

El comando open_media ya devuelve resultados etiquetados (mode=direct o mode=embedded). El contrato de evolución contempla también Unsupported y errores tipados; actualmente los casos no disponibles se devuelven como errores de comando. Los resultados existentes son:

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
- Se conservan los campos serializados históricos fb_url y el nombre de evento/comando de recepción para no romper archivos JSON ni clientes remotos v1.2.1. La URL de cualquier plataforma viaja temporalmente por esos campos por compatibilidad.
- NowPlaying incorpora platform y playback_mode opcionales con serde(default). Los clientes antiguos pueden omitirlos; el control remoto nuevo deshabilita las acciones que el embed actual no puede exponer.
- Linux y Android pueden compartir la interfaz web y el reproductor HTML5.
- Roku conserva su ruta MP4 actual y valida que el origen sea Facebook antes de intentar extracción/cast. Instagram, TikTok y cualquier embed web se informan como no compatibles con el reproductor Roku actual.
- Media3/ExoPlayer es una posible mejora Android posterior, no un sustituto del embed oficial ni una corrección para HTTP 400.
- En tauri.conf.json Content Security Policy figura como null. La ampliación de iframes y scripts de terceros hace necesario definir una política CSP mínima y probarla en Linux/Android antes de endurecerla; no se ha modificado esta configuración en esta iteración.

## Referencias oficiales

- [Meta Graph API oEmbed Video](https://developers.facebook.com/docs/graph-api/reference/oembed-video/)
- [Meta Facebook Embedded Video Player](https://developers.facebook.com/docs/plugins/embedded-video-player/)
- [Meta Instagram oEmbed](https://developers.facebook.com/docs/instagram-platform/instagram-api-with-instagram-login/oembed/)
- [TikTok Embed Player](https://developers.tiktok.com/doc/embed-player/)
- [Android WebView media playback](https://developer.android.com/reference/android/webkit/WebSettings#setMediaPlaybackRequiresUserGesture(boolean))
- [Tauri 2 mobile plugins](https://v2.tauri.app/develop/plugins/)

