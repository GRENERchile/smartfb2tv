# Matriz de validación SmartFB2TV

## Leyenda

- **Confirmado por usuario:** prueba comunicada por el usuario; no se repitió en este entorno.
- **CI:** prueba automatizada ejecutada en GitHub Actions.
- **Pendiente:** requiere ejecución o evidencia adicional.
- **No soportado por diseño actual:** la arquitectura actual no implementa esa capacidad.

## Estado de referencia

| Plataforma / flujo | Linux | Android 9 ARMv7 | Roku |
|---|---|---|---|
| Instalación / inicio | Confirmado por usuario para DEB | Confirmado por usuario para APK | Confirmado por usuario |
| Emparejamiento QR / recepción | Confirmado por usuario | Confirmado por usuario | Flujo de proyección previamente probado |
| Facebook URL → extracción directa | Confirmado por usuario en Linux (versión anterior) | Pendiente; se reportó HTTP 400 | Confirmado por usuario para su prueba previa |
| Facebook URL → reproducción real | Confirmado por usuario en Linux | Fallo reportado; etapa exacta debe instrumentarse | Confirmado por usuario para MP4 |
| Instagram embed oficial | Implementación de código; prueba real pendiente | Implementación de código; prueba real pendiente | No soportado por el player actual |
| TikTok Embed Player | Implementación de código; prueba real pendiente | Implementación de código; prueba real pendiente | No soportado por el player actual |
| Facebook embed como fallback | Implementación de código; prueba real pendiente | Implementación de código; prueba real pendiente | No soportado por el player actual |

## Estado de implementación vs. validación

- **Implementado en código:** comando unificado open_media; estrategia directa Facebook más fallback Meta oEmbed; Meta oEmbed para Instagram; TikTok Embed Player; iframe en UI; control básico TikTok mediante postMessage; protección explícita de cast Roku.
- **Validado automáticamente en la iteración inicial:** pruebas de detector de plataforma y redacción de datos sensibles.
- **Pendiente de nuevo CI:** compilar adaptadores y ejecutar pruebas después de conectar los embeds; verificar sintaxis JS con Node.
- **Pendiente en dispositivos reales:** autoplay/controles y render de embeds en WebView Linux y Android 9 ARMv7; recepción, cierre/reapertura, D-pad y estabilidad de sesión; reproducción de URL real por plataforma.

La presencia de código integrado no significa que Instagram o TikTok ya estén probados como funcionales.

## Pruebas automatizadas incorporadas en esta rama

| Área | Casos |
|---|---|
| Detector de plataformas | Facebook/www/m/fb.watch/fb.com; Instagram/reel/post/instagr.am; TikTok URL larga y dominios cortos |
| Seguridad de hosts | Dominios parecidos no permitidos; esquema file:// rechazado |
| Diagnóstico Facebook | Quitar query/fragment y credenciales de URL de los mensajes |
| Diagnóstico de cuerpo | Redactar tokens y ocultar URLs externas antes de mostrar el fragmento |
| Adaptadores | Canonicalización de Reels/posts públicos, rechazo de Stories, ID TikTok, URL del player y endpoint Meta |
| Estado remoto | Deserialización de payload antiguo sin platform/playback_mode y roundtrip con los campos nuevos |

Las pruebas unitarias no hacen llamadas a Facebook, Instagram ni TikTok y no demuestran disponibilidad real de los proveedores.

## Matriz de pruebas manuales / integración

| Caso | Qué registrar | Resultado esperado |
|---|---|---|
| Facebook watch URL pública | GET inicial: host/path, estado, Content-Type, Location, preview saneado | Extrae MP4 o explica qué etapa falló |
| Facebook reel | Igual que arriba | Reconocimiento y estrategia compatible |
| fb.watch | Cadena de redirección y destino final | Redirect limitado a hosts permitidos |
| m.facebook.com | URL inicial/final, estado y campos encontrados | Sin asumir equivalencia con www |
| Página pública visible en navegador, extracción no disponible | Respuesta de página y resultado oEmbed | Fallback embed oficial, sin extraer CDN desde el embed |
| Facebook requiere login / restringido | HTTP y señales de login, sin cookies | Mensaje de acceso restringido; sin bypass |
| Instagram Reel público | Estado oEmbed y render del embed | HTML oficial integrado; no extraer ni guardar metadata |
| Instagram post de vídeo público | Igual que arriba | Render del embed oficial |
| Instagram Story / privado / restringido | Tipo de URL y respuesta API | Mensaje de no soportado / acceso restringido |
| TikTok URL canónica | ID extraído, player ready/state/error | Embed Player oficial |
| TikTok vm/vt short URL | Cada redirect y host destino | Sólo redirects dentro de allowlist |
| Enlace eliminado/inválido | Código y respuesta de proveedor | Mensaje de contenido no disponible |
| Android WebView | logs, estado del player, error HTMLMediaElement | Distinguir extracción, carga y decodificación |
| Android D-pad / mando | foco, enter, back, play/pause | Controles navegables sin pantalla táctil |
| Linux regresión | build, tests, reproducción de fuente directa | No cambia el camino funcional actual |
| Roku regresión | envío de MP4, reproducción y error de Video node | Se mantiene la ruta actual |

## Resultados CI conocidos de la versión anterior

- Linux build y tests unitarios: éxito en la ejecución de referencia del workflow.
- Android build: fallo de red Maven Central HTTP 429 al descargar dependencias Kotlin/Gradle; no fue un error demostrado del código de extracción.
- Publicación Linux/Roku: se separó de Android y funciona independientemente.
- La ejecución Android no se considera validación de reproducción en una Xiaomi Mi Box 4.

## Criterios de aceptación antes de una nueva Release

1. `cargo test --lib` pasa en la rama candidata.
2. Tests de URL/diagnóstico pasan y no filtran tokens, query ni URLs firmadas.
3. El flujo QR y el esquema de mensajes v1.2.1 permanecen compatibles.
4. Facebook tiene registro inequívoco de etapa y una matriz de resultados para URLs públicas.
5. Instagram y TikTok sólo se declaran compatibles después de validar su reproductor oficial en Linux y Android TV; el CI de Rust no verifica render web ni disponibilidad del proveedor.
6. Los payloads antiguos de NowPlaying se deserializan sin los campos opcionales; el control remoto nuevo debe mostrar las capacidades correctas según la plataforma.
6. APK universal está firmado y contiene ARMv7 y ARM64.
7. Reproducción comprobada en Android 9/ARMv7 y regresión Linux/Roku documentadas.
8. Ninguna Release existente se sustituye por un build candidato inestable.
