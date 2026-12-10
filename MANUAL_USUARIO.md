# Manual de Usuario — SmartFB2TV

Bienvenido a **SmartFB2TV**. Esta guía describe las funciones disponibles en la versión 1.2.0 para Ubuntu/Linux, Android TV, teléfonos Android y Roku.

## 1. Instalación

- **Ubuntu/Debian:** instala el paquete `smartfb2tv-linux-amd64.deb` desde GitHub Releases. Puedes abrirlo con el instalador gráfico o ejecutar `sudo apt install ./smartfb2tv-linux-amd64.deb`.
- **Otras distribuciones Linux:** utiliza `SmartFB2TV-x86_64.AppImage` o el paquete RPM correspondiente a tu distribución.
- **Android TV / teléfono Android:** instala `smartfb2tv-android.apk`. En Android TV puedes copiarlo por USB o transferirlo con una aplicación como Send Files to TV. En el teléfono, permite compartir enlaces desde Facebook hacia SmartFB2TV.
- **Roku:** descarga `smartfb2tv-roku.zip` y sigue el procedimiento de instalación de canales privados/desarrollo de Roku. El dispositivo Roku y el equipo que ejecuta SmartFB2TV deben poder comunicarse por la red local.

Las versiones y paquetes disponibles se publican en la sección **Releases** del repositorio.

## 2. Las siete pestañas principales

La navegación lateral de SmartFB2TV contiene siete pestañas:

1. **Inicio:** pega un enlace de video o Reel de Facebook para abrirlo. Incluye la sección **Seguir viendo**, que permite retomar contenidos recientes desde su posición guardada.
2. **Cola:** administra los videos pendientes de reproducción. Puedes agregar, quitar y reordenar elementos; al terminar un video, la reproducción puede continuar con el siguiente.
3. **Listas:** crea listas personalizadas para organizar videos y marcar elementos como vistos.
4. **Historial:** consulta los videos abiertos anteriormente y retoma su reproducción.
5. **Favoritos:** reúne los videos marcados con ⭐ desde sus tarjetas o el reproductor.
6. **Control QR:** muestra la dirección local, el PIN y el código QR para conectar el teléfono como control remoto.
7. **Ajustes:** configura subtítulos automáticos, idioma y modelo Whisper, tamaño de subtítulos, carpeta y formato de descarga al PC, pantallas conocidas y opciones de seguridad disponibles.

El historial, las listas, la cola y los ajustes se guardan localmente en el dispositivo.

## 3. Control remoto mediante Control QR

1. Abre **Control QR** en el equipo que reproducirá el video.
2. Escanea el código QR con la cámara del teléfono. También puedes abrir la dirección local mostrada en pantalla.
3. Utiliza el PIN de cuatro dígitos que aparece junto al QR cuando el panel lo solicite.
4. Desde el teléfono puedes enviar enlaces de Facebook para reproducirlos inmediatamente o agregarlos a la cola, además de controlar la reproducción y gestionar la cola.

Si el teléfono tiene instalada la aplicación Android, también puedes utilizar **Compartir → SmartFB2TV** desde Facebook. El enlace compartido se envía al receptor SmartFB2TV de la red local.

El PIN protege el emparejamiento del panel WebSocket. La opción de protección del endpoint de recepción `/cast`, cuando está activada en Ajustes, requiere además enviar el PIN de destino en la solicitud de recepción.

## 4. Reproducción y modos de pantalla

Desde el reproductor puedes controlar la reproducción, cambiar la velocidad, avanzar o retroceder, pasar al siguiente video, seleccionar subtítulos y ajustar la presentación:

- **Normal / Reel 9:16 / Cine:** adapta la visualización al formato del contenido.
- **Rotar:** gira la imagen en pasos de 90 grados.
- **Espejo:** invierte horizontalmente la imagen.
- **Subtítulos:** activa o cambia la pista disponible.

La posición de reproducción y las preferencias visuales asociadas al video se conservan para facilitar la continuación posterior.

## 5. Descargar videos al PC

En el reproductor utiliza el botón **⬇ Guardar PC** para descargar el video al equipo.

En **Ajustes** puedes definir:
- **Carpeta de descargas en PC:** directorio donde se guardarán los archivos. Si se deja vacío, se utiliza la carpeta predeterminada de videos del usuario.
- **Formato al descargar al PC:**
  - **MP4 + subtítulos separados (.vtt/.srt):** descarga el video y mantiene los subtítulos como archivos independientes.
  - **MKV con subtítulos integrados:** genera un contenedor MKV con la pista de subtítulos incorporada cuando está disponible.

El estado de la descarga se muestra en la interfaz. La disponibilidad de subtítulos depende de que el video tenga una pista original o de que se haya generado una transcripción local.

## 6. Subtítulos automáticos con Whisper

Si el video incluye subtítulos originales, SmartFB2TV puede utilizarlos. En Ubuntu/Linux también puedes activar **Subtítulos IA locales** para transcribir audio en el procesador (CPU), sin depender de un servicio externo de transcripción.

En **Ajustes** puedes activar o desactivar la generación automática, seleccionar el idioma y elegir el modelo Whisper. La primera ejecución puede descargar el modelo seleccionado y tardar más mientras se procesa el audio.

## 7. Proyectar a otra pantalla: SmartFB2TV y Roku ECP

La función **📡 Proyectar** permite enviar el video que estás viendo a otra pantalla de la red local y continuar desde la posición actual.

- **A otro equipo SmartFB2TV:** introduce la IP del equipo receptor o selecciona una pantalla guardada. La recepción utiliza el endpoint local `/cast` del dispositivo destino.
- **A Roku:** selecciona un dispositivo Roku guardado o introduce su IP. SmartFB2TV utiliza **Roku External Control Protocol (ECP)** a través de la interfaz de red local del Roku (puerto TCP 8060) para consultar la aplicación activa y enviar el contenido.

Para Roku, ambos dispositivos deben estar en la misma red o tener conectividad IP entre sí. Si el televisor Roku no responde, comprueba su IP, conectividad y que el control por red esté disponible.

En **Ajustes → Pantallas conocidas** puedes guardar nombre, IP y tipo de dispositivo para facilitar futuros envíos.

## 8. Caché temporal y almacenamiento

La aplicación utiliza almacenamiento temporal para facilitar la reproducción y gestionar archivos auxiliares. Puedes limpiar la caché desde **Ajustes → Limpiar caché temporal**. Si utilizas un pendrive o una ubicación externa, comprueba que esté montada y tenga espacio disponible antes de seleccionarla como carpeta de caché.

## 9. Compartir y menú GRENER®

El botón **Compartir (🔗)** permite preparar un enlace para enviarlo mediante las aplicaciones disponibles en el sistema. En Android TV, cuando no existe una aplicación de mensajería disponible en el televisor, se puede presentar un código QR para continuar el envío desde el teléfono.

En la parte inferior izquierda de la navegación está el desplegable **GRENER®**. Al abrirlo se muestra el panel institucional con la identidad de GRENER® Ingeniería y Agronomía, su logotipo y los accesos de contacto e información del proyecto.

---

**Proyecto:** SmartFB2TV / SFb2TV  
**Desarrollo:** GRENER® Ingeniería y Agronomía  
**Repositorio:** https://github.com/GRENERchile/smartfb2tv
