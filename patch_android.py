import os
import re
from PIL import Image

MANIFEST = "src-tauri/gen/android/app/src/main/AndroidManifest.xml"
SOURCE_ICON = "src-tauri/icons/icon.png"
RES = "src-tauri/gen/android/app/src/main/res"


def write_launcher_assets():
    os.makedirs(RES, exist_ok=True)
    source = Image.open(SOURCE_ICON).convert("RGBA")

    density_sizes = {
        "mdpi": 48,
        "hdpi": 72,
        "xhdpi": 96,
        "xxhdpi": 144,
        "xxxhdpi": 192,
    }

    for density, size in density_sizes.items():
        folder = os.path.join(RES, f"mipmap-{density}")
        os.makedirs(folder, exist_ok=True)
        icon = source.resize((size, size), Image.Resampling.LANCZOS)
        icon.save(os.path.join(folder, "ic_launcher.png"), optimize=True)
        icon.save(os.path.join(folder, "ic_launcher_round.png"), optimize=True)

    # Foreground adaptativo: el televisor queda dentro de la zona segura circular.
    adaptive_dir = os.path.join(RES, "drawable-xxxhdpi")
    os.makedirs(adaptive_dir, exist_ok=True)
    foreground = Image.new("RGBA", (432, 432), (0, 0, 0, 0))
    fg = source.copy()
    fg.thumbnail((264, 264), Image.Resampling.LANCZOS)
    foreground.alpha_composite(fg, ((432 - fg.width) // 2, (432 - fg.height) // 2))
    foreground.save(os.path.join(adaptive_dir, "ic_launcher_foreground.png"), optimize=True)

    drawable_dir = os.path.join(RES, "drawable")
    os.makedirs(drawable_dir, exist_ok=True)
    with open(os.path.join(drawable_dir, "ic_launcher_background.xml"), "w", encoding="utf-8") as f:
        f.write(
            '<shape xmlns:android="http://schemas.android.com/apk/res/android" android:shape="rectangle">'
            '<solid android:color="#FFFFFF"/>'
            '</shape>'
        )

    adaptive_dir = os.path.join(RES, "mipmap-anydpi-v26")
    os.makedirs(adaptive_dir, exist_ok=True)
    adaptive_xml = '''<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/ic_launcher_background"/>
    <foreground android:drawable="@drawable/ic_launcher_foreground"/>
</adaptive-icon>
'''
    for name in ("ic_launcher.xml", "ic_launcher_round.xml"):
        with open(os.path.join(adaptive_dir, name), "w", encoding="utf-8") as f:
            f.write(adaptive_xml)

    # Android TV puede usar banner en lugar del icono cuadrado.
    banner_dir = os.path.join(RES, "drawable-nodpi")
    os.makedirs(banner_dir, exist_ok=True)
    banner = Image.new("RGBA", (320, 180), (18, 18, 18, 255))
    logo = source.copy()
    logo.thumbnail((148, 148), Image.Resampling.LANCZOS)
    banner.alpha_composite(logo, ((320 - logo.width) // 2, (180 - logo.height) // 2))
    banner.convert("RGB").save(os.path.join(banner_dir, "tv_banner.png"), optimize=True)


def set_application_attribute(xml, name, value):
    attr = re.compile(r'(android:' + re.escape(name) + r'\s*=\s*")[^"]*(")')
    if attr.search(xml):
        return attr.sub(r'\g<1>' + value + r'\g<2>', xml, count=1)
    return re.sub(
        r'<application\b',
        '<application android:' + name + '="' + value + '"',
        xml,
        count=1,
    )


def patch_manifest():
    with open(MANIFEST, "r", encoding="utf-8") as f:
        manifest = f.read()

    tv_permissions = """    <uses-permission android:name="android.permission.INTERNET"/>
    <uses-feature android:name="android.software.leanback" android:required="false"/>
    <uses-feature android:name="android.hardware.touchscreen" android:required="false"/>
"""
    if "android.software.leanback" not in manifest:
        manifest = manifest.replace("<application", tv_permissions + "<application", 1)

    manifest = set_application_attribute(manifest, "usesCleartextTraffic", "true")
    manifest = set_application_attribute(manifest, "icon", "@mipmap/ic_launcher")
    manifest = set_application_attribute(manifest, "roundIcon", "@mipmap/ic_launcher_round")
    manifest = set_application_attribute(manifest, "banner", "@drawable/tv_banner")

    if "LEANBACK_LAUNCHER" not in manifest:
        manifest, count = re.subn(
            r'(<category\s+android:name="android\.intent\.category\.LAUNCHER"\s*/>)',
            r'\1\n                <category android:name="android.intent.category.LEANBACK_LAUNCHER" />',
            manifest,
            count=1,
        )
        if count == 0:
            leanback_filter = """            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LEANBACK_LAUNCHER" />
            </intent-filter>
"""
            manifest = manifest.replace("</activity>", leanback_filter + "        </activity>", 1)

    if "android.intent.action.SEND" not in manifest:
        send_filter = """            <intent-filter>
                <action android:name="android.intent.action.SEND" />
                <category android:name="android.intent.category.DEFAULT" />
                <data android:mimeType="text/plain" />
            </intent-filter>
"""
        manifest = manifest.replace("</activity>", send_filter + "        </activity>", 1)

    with open(MANIFEST, "w", encoding="utf-8") as f:
        f.write(manifest)


def patch_main_activity():
    main_kt = "src-tauri/gen/android/app/src/main/java/com/smartfb2tv/app/MainActivity.kt"
    os.makedirs(os.path.dirname(main_kt), exist_ok=True)

    kt_code = r'''package com.smartfb2tv.app

import android.content.Intent
import android.webkit.WebView
import org.json.JSONObject

class MainActivity : TauriActivity() {
    private var webView: WebView? = null
    private var pendingShare: String? = null
    private var shareAttempts = 0
    private var dispatchingShare = false

    override fun onCreate(savedInstanceState: android.os.Bundle?) {
        super.onCreate(savedInstanceState)
        captureShareIntent(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        captureShareIntent(intent)
        dispatchPendingShare()
    }

    override fun onWebViewCreate(webView: WebView) {
        super.onWebViewCreate(webView)
        this.webView = webView
        webView.postDelayed({ dispatchPendingShare() }, 500)
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        val web = webView
        if (web == null) {
            super.onBackPressed()
            return
        }
        web.evaluateJavascript(
            "try { window.onAndroidBackPressed ? String(window.onAndroidBackPressed()) : 'true'; } catch(e) { 'true'; }"
        ) { result ->
            if (result == "\\"true\\"" || result == "true") {
                runOnUiThread { super.onBackPressed() }
            }
        }
    }

    private fun captureShareIntent(intent: Intent?) {
        if (intent?.action == Intent.ACTION_SEND && intent.type == "text/plain") {
            val text = intent.getStringExtra(Intent.EXTRA_TEXT)
            if (!text.isNullOrBlank()) {
                pendingShare = text
                shareAttempts = 0
            }
        }
    }

    private fun dispatchPendingShare() {
        val text = pendingShare ?: return
        val web = webView ?: return
        if (dispatchingShare) return
        dispatchingShare = true

        web.evaluateJavascript("typeof window.onAndroidShared === 'function'") { ready ->
            dispatchingShare = false
            if (ready == "true") {
                pendingShare = null
                shareAttempts = 0
                val quoted = JSONObject.quote(text)
                web.post {
                    web.evaluateJavascript("window.onAndroidShared($quoted);", null)
                }
            } else if (shareAttempts < 20) {
                shareAttempts += 1
                web.postDelayed({ dispatchPendingShare() }, 500)
            }
        }
    }
}
'''
    with open(main_kt, "w", encoding="utf-8") as f:
        f.write(kt_code)


write_launcher_assets()
patch_manifest()
patch_main_activity()
print("Android TV: iconos adaptativos, banner, manifiesto y recepción de enlaces configurados.")
