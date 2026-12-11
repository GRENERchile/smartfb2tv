## Sin publicar — rama de diagnóstico multiplataforma

### Añadido
- Detector común de dominios Facebook, Instagram y TikTok, con pruebas para URLs canónicas y enlaces cortos.
- Diagnóstico del GET inicial de Facebook con URL sin query/fragment, URL final, Content-Type, Location y vista previa saneada del cuerpo de error.
- CI separado para ejecutar pruebas Rust en pull requests.
- Documentación de arquitectura y matriz de validación.

### Corregido
- El mensaje de contacto del canal Roku utiliza contacto@grenerchile.com.

### Alcance de esta iteración
- No incorpora todavía reproducción Instagram/TikTok.
- No cambia el flujo QR, PIN, WebSocket ni el reproductor MP4 de Roku.
- No altera la versión publicada ni crea una Release.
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
