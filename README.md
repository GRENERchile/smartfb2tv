# SFb2TV (`smartfb2tv`) · versión 1.2.1

Reproductor y centro de proyección independiente para videos y Reels de Facebook en **Linux (Ubuntu/Debian/Fedora/Arch)**, **Android TV / Móvil** y **Roku TV**, escrito en **Rust (Tauri 2)** y **BrightScript**.

Diseñado y desarrollado por **Sebastian GRENER**, para **GRENER® Ingeniería y Agronomía** — *Gestión de Recursos Estratégicos para las Nuevas Economías Rurales* (`contacto@grenerchile.com`).

## Descargas (GitHub Releases)
Ve a la pestaña **[Releases](../../releases)** para descargar directamente:
* **`smartfb2tv-linux-amd64.deb`** — Ubuntu / Debian / Linux Mint.
* **`SmartFB2TV-x86_64.AppImage`** — Universal para cualquier distribución Linux.
* **`smartfb2tv-linux-x86_64.rpm`** — Fedora / openSUSE.
* **`smartfb2tv-android.apk`** — Android TV y Celular Android (aparece en el botón Compartir de Facebook y permite enviar directo a Roku sin PC).
* **`smartfb2tv-roku.zip`** — Canal para Roku TV / Stick (Modo Desarrollador).


## Alcance y compatibilidad

SmartFB2TV procesa enlaces de vídeo públicos de Facebook cuando la plataforma expone un flujo multimedia accesible. No incluye autenticación de Facebook: publicaciones privadas, restringidas o que exigen iniciar sesión no están soportadas.

La versión Android incluye recursos de launcher para Android móvil y Android TV, además de soporte de recepción de enlaces compartidos. La compilación incluye arquitecturas ARM de 64 y 32 bits. La compatibilidad efectiva con mandos y modelos antiguos debe confirmarse en el dispositivo de destino.

Consulta [CHANGELOG.md](CHANGELOG.md) para los cambios y limitaciones de la versión 1.2.1.


## Control local y emparejamiento

El PIN de Control QR tiene seis dígitos y se conserva entre reinicios de la aplicación. Para registrar otra instalación SFb2TV en Pantallas conocidas, introduce su IP y el PIN que aparece en su pantalla Control QR. Los dispositivos SFb2TV que se guardaron en versiones anteriores deben registrarse nuevamente con ese PIN. Roku no requiere PIN.
