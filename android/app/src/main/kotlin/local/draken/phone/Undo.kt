package local.draken.phone

/**
 * What the operator said to the Mac last and can still take back. It is held here, on the phone, so that nothing has to
 * be made undone on the Mac. The times are given to it. The page and the app ask it from two threads.
 */
class Undo {
    private class Held(val message: String, val until: Long)

    private var held: Held? = null

    /** Holds this one. The one before it can be taken back no more: it is given back, and goes now. */
    @Synchronized
    fun hold(message: String, now: Long): String? {
        val before = take()
        held = Held(message, now + MILLIS)
        return before
    }

    /** What goes now, whether its time is over or not. */
    @Synchronized
    fun take(): String? {
        val message = held?.message
        held = null
        return message
    }

    /** What goes since its time is over. */
    @Synchronized
    fun due(now: Long): String? = held?.takeIf { now >= it.until }?.let { take() }

    /** Takes it back, and says whether there was still time. */
    @Synchronized
    fun back(now: Long): Boolean {
        val isTime = held?.let { now < it.until } == true
        if (isTime) held = null
        return isTime
    }

    companion object {
        /** As long as the page shows it. */
        const val MILLIS = 4_000L
    }
}
