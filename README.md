# Guía de Arranque — SmartFB2TV (Edición "Cero Programación")

Bienvenido. No necesitas saber qué es Rust, ni compilar nada en tu cabeza, ni pelear con pantallas negras llenas de letras. Esta guía te lleva de la mano desde tener **cero** hasta tener la app funcionando en tu **Ubuntu**, tu **Android TV** y tu **celular**.

---

## Paso 0: Qué necesitas tener a mano (5 minutos)

1. Tu PC con **Ubuntu**.
2. Tu **Android TV** encendido y conectado al mismo Wi-Fi que tu PC y tu celular.
3. Una cuenta gratuita en **GitHub** (`https://github.com`).
4. Una IA con permiso para conectarse a tu GitHub (**ChatGPT** con conector de GitHub/Codex o **Claude** con conector de GitHub).

---

## Paso 1: Crear la "caja vacía" en GitHub

Aquí es donde la IA va a guardar los archivos y fabricar tus instaladores (`.deb` y `.apk`) en la nube gratis.

1. Entra a **[github.com](https://github.com)** e inicia sesión.
2. Arriba a la derecha, haz clic en el botón **`+`** y elige **`New repository`**.
3. Donde dice **Repository name**, escribe exactamente:
   `smartfb2tv`
4. Déjalo en **Public** (o **Private**, ambos funcionan, pero *Public* hace más fácil descargar tus archivos después).
5. **MUY IMPORTANTE:** Marca la casilla que dice **`Add a README file`** *(esto crea la caja con un archivo adentro para que las IAs no se confundan con un repositorio totalmente vacío)*.
6. Haz clic en el botón verde **`Create repository`**.
7. Mira arriba en la barra de tu navegador: verás algo como `https://github.com/tu-nombre/smartfb2tv`. **Anota `tu-nombre`**, lo vas a usar en el Paso 2.

---

## Paso 2: Darle permiso a la IA y darle la orden

### Conectar la IA a tu GitHub
* **Si usas ChatGPT:** Abre el menú de conectores / Codex / GitHub en ChatGPT, inicia sesión con tu cuenta de GitHub y dale permiso sobre el repositorio `smartfb2tv`.
* **Si usas Claude:** Abre la configuración de conectores / integraciones (GitHub) en Claude y dale permiso sobre el repositorio `smartfb2tv`.

### Qué decirle a la IA
1. Copia el texto completo de **`PROMPT_PARA_IA.md`** (el segundo bloque de esta guía).
2. Antes de enviarlo, cambia **`[TU_USUARIO_GITHUB]`** (está arriba del todo) por tu nombre de usuario real de GitHub.
3. Pégalo en el chat de ChatGPT o Claude y presiona **Enviar**.

> **Regla de oro anti-sermones:** No le agregues comentarios raros al prompt ni uses palabras como *"esclavo"* o *"piratear"*. Envíalo tal cual, frío y técnico, para que trabaje rápido sin ponerse a filosofar.

---

## Paso 3: Esperar a que la máquina fabrique los instaladores

1. La IA empezará a crear los archivos dentro de tu repositorio `smartfb2tv`.
2. Cuando termine de subir todo, entra en tu navegador a `https://github.com/tu-nombre/smartfb2tv` y haz clic arriba en la pestaña **Actions**.
3. Verás una bolita amarilla dando vueltas (eso significa que los servidores de GitHub están fabricando tus programas para Ubuntu y Android TV). Tarda entre **5 y 10 minutos** la primera vez.
4. **¿Qué hago si sale una cruz roja ❌?**
   No entres en pánico. Solo dile a la IA en el mismo chat:
   > *"El workflow en GitHub Actions falló con una cruz roja. Lee el log del error, corrige el código y vuelve a subirlo hasta que quede en verde."*
5. Cuando veas un **check verde ✅**, ¡ya están fabricados!

---

## Paso 4: Descargar tu `.deb` y tu `.apk`

1. Entra a tu repositorio en GitHub (`https://github.com/tu-nombre/smartfb2tv`).
2. En la columna de la derecha busca donde dice **Releases** y haz clic ahí (o entra directo a `https://github.com/tu-nombre/smartfb2tv/releases`).
3. Descarga los dos archivos que aparecerán abajo en *Assets*:
   * **`smartfb2tv-ubuntu.deb`** → Para tu PC Ubuntu.
   * **`smartfb2tv-android.apk`** → Para tu Android TV (y también sirve en tu celular Android).

---

## Paso 5: Instalarlos (paso a paso literal)

### A) En Ubuntu (PC)
1. Abre la carpeta **Descargas** (*Downloads*) y comprueba que está ahí `smartfb2tv-ubuntu.deb`.
2. Abre la **Terminal** (pulsa `Ctrl + Alt + T`).
3. Escribe exactamente esto y pulsa `Enter`:
   ```bash
   sudo apt update && sudo apt install -y ~/Descargas/smartfb2tv-ubuntu.deb
   ```
   *(Si tu Ubuntu está en inglés, cambia `Descargas` por `Downloads`).*
4. Te pedirá tu contraseña de Ubuntu. **Ojo:** cuando la escribas en la terminal **no aparece nada ni se ven asteriscos**, es normal; escríbela completa y pulsa `Enter`.
5. Listo. Búscalo en tus aplicaciones como **SmartFB2TV**.

### B) En Android TV (Televisor)
Tienes dos formas fáciles de pasar el archivo `smartfb2tv-android.apk` a la tele:

* **Forma 1 (Con Pendrive USB):**
  1. Copia `smartfb2tv-android.apk` a un pendrive desde tu Ubuntu.
  2. Conecta el pendrive al televisor.
  3. En la TV, abre la Play Store e instala gratis un explorador de archivos (por ejemplo **File Commander** o **X-plore File Manager**).
  4. Abre el explorador, entra al USB, toca el archivo `.apk` y dale a **Instalar**. *(Si la TV pregunta "Permitir instalar apps de orígenes desconocidos" para ese explorador, activa el permiso y vuelve atrás).*

* **Forma 2 (Sin cables, por Wi-Fi):**
  1. Instala la app gratuita **Send Files to TV** tanto en tu celular como en tu Android TV (desde Play Store).
  2. Descarga `smartfb2tv-android.apk` en tu celular.
  3. Abre *Send Files to TV* en la tele en modo **Receive** y en el celular en modo **Send**, y envía el `.apk`.
  4. Ábrelo en la tele desde *Send Files to TV* (o desde un explorador en la carpeta *Download*) y dale a **Instalar**.

### C) En tu Celular Android (Opcional, pero muy recomendado)
1. Abre el mismo `smartfb2tv-android.apk` en tu teléfono y dale a **Instalar**.
2. Ahora, cuando estés viendo un video en la app oficial de Facebook en tu celular, solo toca **Compartir → Más → SmartFB2TV** para mandarlo directo a la lista de tu tele.

---

## Paso 6: Primera prueba de fuego (1 minuto)

1. Abre **SmartFB2TV** en tu televisor.
2. Ve a la pestaña de la izquierda que dice **Red / Control QR**.
3. Abre la cámara de tu celular y apunta al código QR de la tele (te abrirá una página de control remoto en tu Wi-Fi; si pide PIN, escribe los 4 números que muestra la tele).
4. Copia el enlace de cualquier video público o Reel de Facebook, pégalo en el control remoto de tu celular y toca **Reproducir ahora**.
5. Prueba girar el video (`↻ 90°`), espejarlo (`⇄`), cambiar a **Modo Reel** y activar los subtítulos (`💬`).

*(Plan B: si en algún momento decides no usar ninguna IA con acceso a tu GitHub y quieres compilarlo todo localmente en tu Ubuntu con un script automático, solo pídemelo y te lo genero directo).*
