package local.draken.phone

import android.app.Activity
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.util.Log

/**
 * The microphone, by the recognition on the phone itself and by no other, so that nothing that is said leaves the
 * phone. Everything here is on the main thread. No word of what was said is in the log.
 */
class Ear(private val activity: Activity, private val says: (Hears) -> Unit) : RecognitionListener {
    private val later = Handler(Looper.getMainLooper())
    private var with: SpeechRecognizer? = null
    private var hearing: Hearing? = null

    fun isThere(): Boolean =
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && SpeechRecognizer.isOnDeviceRecognitionAvailable(activity)

    fun begin(isFree: Boolean) {
        forget()
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return says(Hears.Not)
        hearing = Hearing(isFree)
        with = SpeechRecognizer.createOnDeviceSpeechRecognizer(activity).also { it.setRecognitionListener(this) }
        listen()
    }

    fun free() {
        hearing?.free()
    }

    /** No more is heard; the words come when they are worked out, and after a while in any case. */
    fun hush() {
        val now = hearing ?: return
        now.hush()
        with?.stopListening()
        later.postDelayed({ if (hearing === now) carryOut(now.ended(null)) }, WORKS_OUT_MILLIS)
    }

    /** Ends it without words. */
    fun forget() {
        later.removeCallbacksAndMessages(null)
        hearing = null
        with?.destroy()
        with = null
    }

    private fun listen() {
        val asks = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
        with?.startListening(asks)
    }

    private fun carryOut(what: Hears) {
        when (what) {
            is Hears.Nothing -> return
            is Hears.SoFar -> Unit
            is Hears.More -> return listen()
            is Hears.Done, is Hears.Not -> forget()
        }
        says(what)
    }

    private fun first(from: Bundle?) = from?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()

    override fun onPartialResults(results: Bundle?) {
        hearing?.let { carryOut(it.partly(first(results).orEmpty())) }
    }

    override fun onResults(results: Bundle?) {
        hearing?.let { carryOut(it.ended(first(results))) }
    }

    override fun onError(error: Int) {
        val now = hearing ?: return
        val isPause = error == SpeechRecognizer.ERROR_NO_MATCH || error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT
        if (!isPause) Log.w(TAG, "the recognition ended with $error")
        carryOut(if (isPause) now.ended(null) else now.broke())
    }

    override fun onReadyForSpeech(params: Bundle?) = Unit

    override fun onBeginningOfSpeech() = Unit

    override fun onRmsChanged(rmsdB: Float) = Unit

    override fun onBufferReceived(buffer: ByteArray?) = Unit

    override fun onEndOfSpeech() = Unit

    override fun onEvent(eventType: Int, params: Bundle?) = Unit

    private companion object {
        const val TAG = "draken"

        /** As long as the operator waits for words that do not come. */
        const val WORKS_OUT_MILLIS = 3_000L
    }
}
