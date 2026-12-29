package local.draken.phone

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.util.Log
import android.webkit.JavascriptInterface
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.io.IOException

/**
 * The one door between the app and its page. The page says single words, and hears plain values as JSON. It is served
 * from the assets, and whatever else it asks for does not exist: it reaches no address.
 */
class Bridge(private val web: WebView, private val said: (String) -> Unit, private val gone: () -> Unit) {
    private inner class Phone {
        @JavascriptInterface
        fun say(word: String) {
            web.post { said(word) }
        }
    }

    private inner class Served(private val context: Context) : WebViewClient() {
        override fun shouldInterceptRequest(view: WebView, asked: WebResourceRequest): WebResourceResponse {
            val (kind, file) = FILES[asked.url.path].takeIf { asked.url.host == HOST } ?: return nothing()
            return try {
                WebResourceResponse(kind, "utf-8", context.assets.open(file))
            } catch (fault: IOException) {
                Log.w(TAG, "a file of the page is missing: ${fault.javaClass.simpleName}")
                nothing()
            }
        }

        override fun shouldOverrideUrlLoading(view: WebView, asked: WebResourceRequest) = true

        override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
            gone()
            return true
        }

        private fun nothing() =
            WebResourceResponse("text/plain", "utf-8", 404, "Not here", emptyMap(), ByteArrayInputStream(ByteArray(0)))
    }

    @SuppressLint("SetJavaScriptEnabled", "JavascriptInterface") // The page is that of the app itself, and no other.
    fun open() {
        web.setBackgroundColor(Color.TRANSPARENT)
        web.settings.run {
            javaScriptEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            textZoom = WHOLE
        }
        web.overScrollMode = WebView.OVER_SCROLL_NEVER
        web.webViewClient = Served(web.context)
        web.addJavascriptInterface(Phone(), "Phone")
        web.loadUrl("https://$HOST/page.html")
    }

    /** What the page shows; of a Mac that a link has named, its name and whether it takes the place of another. */
    fun show(stage: Stage, asked: Mac?, replaces: Boolean) {
        val says = JSONObject().put("stage", stage.name.lowercase())
        if (stage == Stage.ASK && asked != null) says.put("mac", asked.name).put("replaces", replaces)
        hear(says.toString())
    }

    /** What the Mac said is new on the drum. */
    fun drum(json: String) = hear("""{"drum":$json}""")

    private fun hear(json: String) = web.evaluateJavascript("hear(${JSONObject.quote(json)})", null)

    private companion object {
        const val TAG = "draken"
        const val HOST = "draken.invalid"
        const val WHOLE = 100
        val FILES = mapOf(
            "/page.html" to ("text/html" to "page.html"),
            "/page.css" to ("text/css" to "page.css"),
            "/page.js" to ("text/javascript" to "page.js"),
            "/fonts/Outfit.ttf" to ("font/ttf" to "fonts/Outfit.ttf"),
            "/fonts/JetBrainsMono.ttf" to ("font/ttf" to "fonts/JetBrainsMono.ttf"),
        )
    }
}
