# Manual de Usuario — SmartFB2TV

Bienvenido a **SmartFB2TV**. Esta guía te explica cómo usar todas sus funciones en **Ubuntu**, **Android TV** y tu **celular**, sin necesidad de saber programar ni crear cuentas.

---

## 1. Instalación

* **En Ubuntu:** Haz doble clic en el archivo `smartfb2tv-ubuntu.deb` (o ejecuta `sudo apt install ./smartfb2tv-ubuntu.deb`). Aparecerá en tu menú de aplicaciones como **SmartFB2TV**.
* **En Android TV:** Copia `smartfb2tv-android.apk` a un pendrive USB (o envíalo con la app *Send Files to TV*), ábrelo desde tu explorador de archivos en el televisor y acepta la instalación.
* **En tu Celular Android (opcional):** Instala el mismo `smartfb2tv-android.apk` en tu teléfono si quieres enviar videos directo desde el botón **Compartir** de Facebook.

---

## 2. Pantalla principal (Estilo SmartTube)

Al abrir la app no te pedirá usuario ni contraseña. Verás 4 secciones a la izquierda (navegables con las flechas del control remoto de la TV o con mouse/teclado en Ubuntu):

1. **Inicio:**
   * Barra superior para pegar cualquier enlace de video o Reel de Facebook.
   * Sección **Seguir viendo**, con los últimos videos que dejaste a medias (con barra de progreso para retomar en el segundo exacto).
2. **Cola de Reproducción:** Lista de videos en espera para reproducirse uno tras otro sin interrupciones.
3. **Historial y Favoritos:** Todo se guarda únicamente en tu dispositivo. Puedes marcar videos con ⭐ o vaciar el historial cuando quieras.
4. **Red / Control QR:** Muestra el código QR para emparejar tu celular como control remoto.

---

## 3. Cómo usar tu celular como Control Remoto (Emparejamiento QR)

No necesitas escribir enlaces largos con el control remoto del televisor:

1. En la pantalla de tu TV (o Ubuntu), entra a **Red / Control QR**.
2. Abre la cámara de tu celular (o un lector QR) y apunta al código en pantalla.
3. Se abrirá una página de control privada con un **PIN de seguridad de 4 dígitos** (ingrésalo si te lo pide la primera vez).
4. Desde ese panel en el celular podrás:
   * Pegar enlaces de Facebook y elegir **Reproducir ahora** o **Añadir a la cola**.
   * Pausar, adelantar/retroceder, pasar al siguiente video, activar subtítulos y girar la pantalla.
   * Reordenar o quitar videos de la cola de reproducción.

### Enviar con 1 toque desde la app de Facebook (si instalaste el APK en tu celular)
1. Empareja tu celular una sola vez escaneando el QR de la TV.
2. Mientras navegas en Facebook en tu teléfono, toca **Compartir → Más → SmartFB2TV**.
3. El video se agregará automáticamente a la cola de reproducción de tu televisor.

---

## 4. Modos de pantalla: Short / Reel, Rotar 90° y Espejo

Algunos videos están grabados en vertical para teléfonos o con cámara frontal invertida. Dentro del reproductor (o desde el Control QR del celular) tienes estos botones:

* **Modo Pantalla (`16:9` / `Reel 9:16`):** Centra videos verticales sin deformarlos ni cortarlos, o amplía películas para aprovechar toda la pantalla.
* **Rotar (`↻ 90°`):** Gira el video en pasos de `0° → 90° → 180° → 270°`.
* **Espejar (`⇄`):** Invierte la imagen horizontalmente (ideal para leer textos o ver tutoriales grabados al revés).

> La app recuerda automáticamente la rotación y el modo espejo que elegiste para cada video la próxima vez que lo abras desde tu historial.

---

## 5. Caché y espacio en el televisor (Buffer VLC y Pendrive USB)

* **Modo por defecto (Buffer temporal por trozos):** La app descarga únicamente los próximos ~30–50 MB del video para evitar cortes y los borra automáticamente al terminar. No llena el almacenamiento de tu televisor.
* **Pendrive USB (opcional para videos largos):** Si tienes Wi-Fi lento y quieres precargar un video o película larga sin usar la memoria interna de la TV, conecta un pendrive USB, entra a **Ajustes → Carpeta de caché temporal** y selecciónalo. Los archivos temporales se eliminan al vaciar caché o cerrar el video.

---

## 6. Subtítulos automáticos

* **En ambos dispositivos:** Si el video de Facebook trae subtítulos originales, aparecerán listos para activar o desactivar con el botón **Subtítulos (`💬`)**.
* **En Ubuntu (PC solo CPU):** Si el video no trae subtítulos, puedes activar **Subtítulos IA locales**. La primera vez descargará un modelo ligero (`~75 MB`) y transcribirá el audio localmente en tu procesador en segundo plano.

---

## 7. Compartir por Telegram, WhatsApp y Email

Toca el botón **Compartir (`🔗`)** en cualquier tarjeta del historial o dentro del reproductor:
* **En Ubuntu:** Abre directamente Telegram, WhatsApp o tu aplicación de correo con el título y enlace listos para enviar.
* **En Android TV:** Muestra en pantalla un **Código QR** para que lo escanees con la cámara de tu celular y lo reenvíes al instante por Telegram, WhatsApp o Email.

---

## 8. Proyectar entre tus pantallas (Opcional)

Aunque Ubuntu y Android TV funcionan por separado, si ambos están encendidos en el mismo Wi-Fi:
1. Anota la IP que aparece en la pestaña **Red / Control QR** de la pantalla destino (por ejemplo `192.168.1.45`).
2. Mientras ves un video en la otra pantalla, toca **Proyectar (`📡`)**, escribe esa IP y el video continuará en la otra pantalla en el minuto exacto donde ibas.
