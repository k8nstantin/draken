package local.draken.phone

/** What comes of something that the recognition said. */
sealed interface Hears {
    /** So much was understood up to now. */
    data class SoFar(val text: String) : Hears

    /** The recognition has ended by itself while the key is held: it begins again. */
    data object More : Hears

    data class Done(val text: String) : Hears

    /** It cannot hear. */
    data object Not : Hears

    /** It is over already. */
    data object Nothing : Hears
}

/**
 * One time of hearing, from the touch of the key to its words. While the key is held it goes on over the pauses of the
 * operator; with free hands the first end of the words is the end. Nothing that was understood is lost.
 */
class Hearing(private var isFree: Boolean) {
    private val ends = mutableListOf<String>()
    private var last = ""
    private var begins = 1
    private var isHushed = false
    private var isOver = false

    /** The key was let go before it counted as held: from here on with free hands. */
    fun free() {
        isFree = true
    }

    /** The operator ends it. What is still being worked out comes after this. */
    fun hush() {
        isHushed = true
    }

    fun partly(text: String): Hears {
        if (isOver) return Hears.Nothing
        // An empty one comes at the beginning and does not take back what was there.
        if (text.isNotBlank()) last = text.trim()
        return Hears.SoFar(all())
    }

    /** An end of words, as the recognition finds them; without a text it is what was understood last. */
    fun ended(text: String?): Hears {
        if (isOver) return Hears.Nothing
        if (!text.isNullOrBlank()) last = text.trim()
        if (last.isNotEmpty()) ends += last
        last = ""
        if (!isFree && !isHushed && begins < MOST_BEGINS) {
            begins += 1
            return Hears.More
        }
        isOver = true
        return Hears.Done(all())
    }

    /** The recognition is broken. What was understood before counts. */
    fun broke(): Hears {
        if (isOver) return Hears.Nothing
        isOver = true
        return all().let { if (it.isEmpty()) Hears.Not else Hears.Done(it) }
    }

    private fun all() = (ends + last).filter(String::isNotEmpty).joinToString(" ")

    private companion object {
        /** A recognition that ends at once does not begin without end. */
        const val MOST_BEGINS = 40
    }
}
