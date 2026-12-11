## Sin publicar — rama de diagnóstico y reproducción multiplataforma

### Añadido
- Identificador común de Facebook, Instagram y TikTok; parseo de URL limitado a HTTP/HTTPS.
- Diagnóstico del GET inicial de Facebook con URL saneada, URL final, Content-Type, Location y muestra limitada del cuerpo.
- Adaptador Meta oEmbed para Facebook como fallback, conservando prioridad de extracción MP4 directa.
- Adaptador Meta oEmbed para publicaciones/Reels públicos de Instagram, usando la respuesta HTML únicamente para inserción.
- Adaptador TikTok con resolución limitada de enlaces cortos y Embed Player oficial.
- Superficie iframe, gestión de resultados direct/embed y controles básicos TikTok mediante mensajes validados por origen.
- Validación de compatibilidad antes de cast a Roku: el canal Roku mantiene su reproductor MP4 actual.
- CI de pull request para tests Rust y sintaxis JavaScript; documentación de arquitectura/matriz de pruebas.
- Estado remoto ampliado con platform/playback_mode opcionales y pruebas de compatibilidad con mensajes anteriores; controles móviles adaptados a las capacidades reales del embed.
- Evento interno de diagnóstico stream-error para identificar HTTP del CDN por separado del GET inicial de Facebook.

### Corregido
- El mensaje de contacto del canal Roku utiliza contacto@grenerchile.com.
- Los controles locales y remotos de reproducción diferencian el vídeo HTML5 de un reproductor integrado.

### Alcance y validación
- La rama no está fusionada en main y no genera una Release.
- Los embeds están integrados en código, pero aún no se validan en hardware, Android 9/ARMv7 ni contra enlaces reales de las plataformas.
- El flujo QR, PIN, WebSocket y los campos históricos fb_url se conservan por compatibilidad.
- No se implementa inicio de sesión, lectura de cookies, extracción de URL privadas, DRM ni elusión de controles de acceso.
- El diagnóstico no incluye cookies, tokens ni parámetros de URLs firmadas.

# Registro de cambios

## v1.2.1

### Corregido
- Incorporación del icono institucional del televisor rojo con FB en recursos Android heredados y adaptativos.
- Banner específico para el launcher de Android TV.
- Correo oficial unificado en la interfaz principal y el control remoto móvil.
- PIN de emparejamiento QR de seis dígitos, generado aleatoriamente y persistido entre reinicios.
- Protección del endpoint de proyección entre instalaciones SFb2TV mediante el PIN del dispositivo destino.
- Reconexión automática del control QR cuando se interrumpe el WebSocket.
- Navegación D-pad ampliada a controles nativos y elementos dinámicos.
- Recepción de enlaces compartidos en Android con espera de disponibilidad del WebView.
- Construcción segura de la interfaz de enlaces compartidos, sin interpolar URL externas en controladores JavaScript inline.
- Registro de pantallas SFb2TV con PIN; los dispositivos antiguos guardados deben registrarse nuevamente con el PIN que muestra su Control QR.
- Proxy de vídeo con cabecera Referer del contenido original.

### Mejorado
- Normalización de enlaces Facebook y fb.watch.
- Resolución con fallback de página móvil para enlaces de Facebook.
- Extracción más tolerante de URL multimedia y metadatos, incluidos escapes JSON y atributos meta en distinto orden.
- Mensajes diferenciados para enlaces inválidos, contenido no encontrado, restricciones de Facebook y páginas que requieren autenticación.
- Validación de host y esquema para impedir que el extractor consulte direcciones ajenas a Facebook.
- Pruebas unitarias del normalizador y del extractor HTML.

### Limitaciones conocidas
- No se implementa inicio de sesión ni importación de cookies de Facebook. Las publicaciones privadas, restringidas o que requieren autenticación no son reproducibles desde el extractor.
- Facebook puede modificar sus respuestas HTML o exigir mecanismos que no están disponibles para clientes externos. La extracción de vídeos públicos no puede garantizarse para todos los enlaces.
- La compilación y la firma del APK se verifican en CI. La navegación con mandos físicos y la reproducción deben validarse también en hardware Android TV, especialmente Android 9.
