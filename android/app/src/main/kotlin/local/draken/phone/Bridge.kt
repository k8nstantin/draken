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
 * The one door between the app and its page. The page says single words to the app and messages to the Mac, and hears
 * plain values as JSON. It is served from the assets, and whatever else it asks for does not exist: it reaches no
 * address.
 */
class Bridge(
    private val web: WebView,
    private val post: Post,
    private val said: (String) -> Unit,
    private val gone: () -> Unit,
) {
    private inner class Phone {
        @JavascriptInterface
        fun say(word: String) {
            web.post { said(word) }
        }

        @JavascriptInterface
        fun tell(message: String) = post.tell(message)

        @JavascriptInterface
        fun later(message: String) = post.later(message)

        @JavascriptInterface
        fun now() = post.now()

        @JavascriptInterface
        fun back(): Boolean = post.back()
    }

    private inner class Served(private val context: Context) : WebViewClient() {
        override fun shouldInterceptRequest(view: WebView, asked: WebResourceRequest): WebResourceResponse {
            val file = asked.url.path.orEmpty().removePrefix("/")
            val kind = KINDS[file.substringAfterLast('.')].takeIf { asked.url.host == HOST } ?: return nothing()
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

    /** What the phone has: whether it can hear, and the size of the letters that the operator has chosen. */
    fun has(canHear: Boolean, letters: Int) =
        hear(JSONObject().put("hears", canHear).put("letters", letters).toString())

    fun hears(what: Hears) {
        val says = when (what) {
            is Hears.SoFar -> JSONObject().put("heard", heard(what.text, false))
            is Hears.Done -> JSONObject().put("heard", heard(what.text, true))
            is Hears.Not -> JSONObject().put("deaf", "broken")
            is Hears.More, is Hears.Nothing -> return
        }
        hear(says.toString())
    }

    private fun heard(text: String, isDone: Boolean) = JSONObject().put("text", text).put("done", isDone)

    /** The question for the right to the microphone came in between: it hears at the next touch. */
    fun asks() = hear("""{"deaf":"asks"}""")

    /** The gesture back, inside a terminal. */
    fun back() = hear("""{"back":true}""")

    /** The keyboard was put away. */
    fun noKeyboard() = hear("""{"keyboard":false}""")

    /** This did not go to the Mac, since it is away. */
    fun unsent(message: String) = hear("""{"unsent":$message}""")

    /** What the Mac said, as it came. */
    fun hear(json: String) = web.evaluateJavascript("hear(${JSONObject.quote(json)})", null)

    private companion object {
        const val TAG = "draken"
        const val HOST = "draken.invalid"
        const val WHOLE = 100
        val KINDS = mapOf("html" to "text/html", "css" to "text/css", "js" to "text/javascript", "ttf" to "font/ttf")
    }
}
