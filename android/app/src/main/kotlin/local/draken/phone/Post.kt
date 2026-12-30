package local.draken.phone

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import java.util.concurrent.ConcurrentLinkedQueue

/**
 * The messages of the page to the Mac, in the order in which they were said. The page calls from a thread of its own;
 * [sends] is called on the main one.
 */
class Post(private val sends: (String) -> Unit) {
    private val main = Handler(Looper.getMainLooper())
    private val undo = Undo()
    private val goes = ConcurrentLinkedQueue<String>()

    fun tell(message: String) {
        goes.add(message)
        main.post(::empty)
    }

    /** Goes when it was not taken back in time. */
    fun later(message: String) {
        undo.hold(message, SystemClock.uptimeMillis())?.let(::tell)
        main.postDelayed({ undo.due(SystemClock.uptimeMillis())?.let(::tell) }, Undo.MILLIS)
    }

    fun now() {
        undo.take()?.let(::tell)
    }

    fun back(): Boolean = undo.back(SystemClock.uptimeMillis())

    /** Before the connection ends: all that was said goes, on the main thread. */
    fun hurry() {
        undo.take()?.let(goes::add)
        empty()
    }

    private fun empty() {
        while (true) sends(goes.poll() ?: return)
    }
}
