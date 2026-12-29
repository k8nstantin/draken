package local.draken.phone

/** How long the app waits before it looks for the Mac again: 1, 2, 4 and so on to 30 seconds, spread by chance. */
class Waits(private val chance: () -> Double) {
    private var failed = 0

    fun next(): Long {
        val whole = (FIRST shl failed.coerceAtMost(DOUBLINGS)).coerceAtMost(MOST)
        failed++
        // From three quarters of it to the whole.
        return whole - (whole / SPREAD * chance()).toLong()
    }

    fun again() {
        failed = 0
    }

    private companion object {
        const val FIRST = 1_000L
        const val MOST = 30_000L
        const val DOUBLINGS = 5
        const val SPREAD = 4
    }
}
