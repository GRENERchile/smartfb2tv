import os

manifest = "src-tauri/gen/android/app/src/main/AndroidManifest.xml"
with open(manifest, "r") as f:
    m = f.read()

tv_perms = """    <uses-permission android:name="android.permission.INTERNET"/>
    <uses-feature android:name="android.software.leanback" android:required="false"/>
    <uses-feature android:name="android.hardware.touchscreen" android:required="false"/>
"""
if "android.software.leanback" not in m:
    m = m.replace("<application", tv_perms + "<application", 1)
if "usesCleartextTraffic" not in m:
    m = m.replace("<application", '<application android:usesCleartextTraffic="true"', 1)
if "LEANBACK_LAUNCHER" not in m:
    m = m.replace(
        '<category android:name="android.intent.category.LAUNCHER" />',
        '<category android:name="android.intent.category.LAUNCHER" />\n                <category android:name="android.intent.category.LEANBACK_LAUNCHER" />'
    )
    m = m.replace(
        '<category android:name="android.intent.category.LAUNCHER"/>',
        '<category android:name="android.intent.category.LAUNCHER"/>\n                <category android:name="android.intent.category.LEANBACK_LAUNCHER"/>'
    )
if "android.intent.action.SEND" not in m:
    send_filter = """            <intent-filter>
                <action android:name="android.intent.action.SEND" />
                <category android:name="android.intent.category.DEFAULT" />
                <data android:mimeType="text/plain" />
            </intent-filter>
        </activity>"""
    m = m.replace("</activity>", send_filter, 1)

with open(manifest, "w") as f:
    f.write(m)

main_kt = "src-tauri/gen/android/app/src/main/java/com/smartfb2tv/app/MainActivity.kt"
kt_code = '''package com.smartfb2tv.app

import android.content.Intent
import android.os.Bundle
import android.webkit.WebView
import org.json.JSONObject

class MainActivity : TauriActivity() {
    private var wv: WebView? = null
    private var pendingShare: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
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
        wv = webView
        webView.postDelayed({ dispatchPendingShare() }, 1500)
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        val web = wv
        if (web == null) {
            super.onBackPressed()
            return
        }
        web.evaluateJavascript(
            "try { window.onAndroidBackPressed ? String(window.onAndroidBackPressed()) : 'true'; } catch(e) { 'true'; }"
        ) { res ->
            if (res == "\\"true\\"" || res == "true") {
                runOnUiThread { super.onBackPressed() }
            }
        }
    }

    private fun captureShareIntent(intent: Intent?) {
        if (intent?.action == Intent.ACTION_SEND && intent.type == "text/plain") {
            val txt = intent.getStringExtra(Intent.EXTRA_TEXT)
            if (!txt.isNullOrBlank()) {
                pendingShare = txt
            }
        }
    }

    private fun dispatchPendingShare() {
        val txt = pendingShare ?: return
        val web = wv ?: return
        pendingShare = null
        val quoted = JSONObject.quote(txt)
        web.post {
            web.evaluateJavascript("window.onAndroidShared && window.onAndroidShared($quoted);", null)
        }
    }
}
'''
os.makedirs(os.path.dirname(main_kt), exist_ok=True)
with open(main_kt, "w") as f:
    f.write(kt_code)
print("AndroidManifest.xml y MainActivity.kt parcheados para Android TV y Móvil.")
