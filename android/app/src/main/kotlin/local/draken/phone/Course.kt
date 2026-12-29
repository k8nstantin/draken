package local.draken.phone

/** What the page shows. */
enum class Stage {
    /** The camera looks for the code on the Mac. */
    SCAN,

    /** A link has opened the app: is it this Mac? */
    ASK,

    /** It looks for the Mac. */
    SEEK,

    /** The phone asks for the finger. */
    FINGER,

    /** The finger was not given: a tap asks again. */
    LOCKED,

    /** The drum. */
    IN,

    /** The drum as it was last, while it looks for the Mac again. */
    AWAY,

    /** The Mac is not found. */
    LOST,

    /** The code was used, or its time is over. */
    USED,

    /** The Mac does not know this phone, or the fingers of the phone are others now. */
    STRANGE,

    /** The Mac speaks another number of these words. */
    OLD,

    /** The phone has no finger to ask for. */
    NO_FINGER,

    /** The camera may not be used. */
    NO_CAMERA,
}

/** Why there is no signature. */
enum class Refused { NOT_GIVEN, KEY_IS_GONE }

/** What is to be done, one after the other. */
sealed interface Act {
    data class Show(val stage: Stage) : Act

    /** Looks for the Mac at this host after so long; the connection before is gone. */
    class Connect(val mac: Mac, val host: String, val afterMillis: Long) : Act

    /** Ends the connection, the finger that is awaited and the look for the Mac that was to come. */
    data object Hang : Act

    /** Asks for the finger, and signs with it; to pair, with a new key. */
    class Sign(val purpose: Purpose, val bytes: ByteArray) : Act

    class Send(val bytes: ByteArray) : Act

    /** Says so often that the phone is there. */
    class SayAlive(val everyMillis: Long) : Act

    /** Keeps where the Mac is for the next start. */
    class Keep(val mac: Mac) : Act
}

/**
 * The way from the start to the drum and back to it: what happens leads to what is to be done. It knows no network, no
 * finger, no camera and no clock.
 */
class Course(private var mac: Mac?, private val name: String, private val waits: Waits) {
    private class Ticket(val letters: String, val lastsMillis: Long)

    var stage = Stage.SEEK
        private set

    /** What was scanned and is not paired yet. */
    private var scanned: Scanned? = null
    private var linked: Scanned? = null
    private var ticket: Ticket? = null
    private var hidAt: Long? = null
    private var usesTicket = false
    private var failed = 0

    /** The app comes in sight. */
    fun shown(now: Long, hasFinger: Boolean): List<Act> {
        val away = hidAt?.let { now - it } ?: 0
        hidAt = null
        if (ticket?.let { away >= it.lastsMillis } == true) ticket = null
        return when {
            !hasFinger -> listOf(show(Stage.NO_FINGER))
            linked != null -> listOf(show(Stage.ASK))
            scanned == null && mac == null -> listOf(show(Stage.SCAN))
            else -> seek()
        }
    }

    /** The app goes out of sight: nothing of it goes on. */
    fun hidden(now: Long): List<Act> {
        hidAt = now
        return listOf(Act.Hang)
    }

    fun scanned(code: Scanned): List<Act> {
        if (stage != Stage.SCAN) return emptyList()
        scanned = code
        ticket = null
        return seek()
    }

    /** A link has opened the app. Anybody can send one: it asks, and connects nothing by itself. */
    fun opened(code: Scanned): List<Act> {
        if (!code.mac.isPrivate) return emptyList()
        linked = code
        return listOf(Act.Hang, show(Stage.ASK))
    }

    /** The Mac that a link has named, while it is asked about. */
    val asked: Mac? get() = linked?.mac

    /** Whether there is a Mac that it would take the place of. */
    val replaces: Boolean get() = mac != null

    /** It is this Mac. */
    fun connect(): List<Act> {
        scanned = linked ?: return emptyList()
        linked = null
        ticket = null
        return seek()
    }

    /** It is not. */
    fun leave(): List<Act> {
        linked = null
        return again()
    }

    /** The operator wants the camera. */
    fun scanAgain(): List<Act> {
        scanned = null
        linked = null
        return listOf(Act.Hang, show(Stage.SCAN))
    }

    fun mayNotLook(): List<Act> = listOf(show(Stage.NO_CAMERA))

    /** The operator wants it to be tried again. */
    fun again(): List<Act> = if (scanned == null && mac == null) scanAgain() else listOf(Act.Hang) + seek()

    private fun seek(after: Long = 0): List<Act> {
        failed = 0
        waits.again()
        val target = scanned?.mac ?: mac ?: return listOf(show(Stage.SCAN))
        // What stood on the drum may be seen while the phone may come back without the finger, and no longer.
        val stays = ticket != null && (stage == Stage.IN || stage == Stage.AWAY)
        return listOf(show(if (stays) Stage.AWAY else Stage.SEEK), Act.Connect(target, target.hosts[0], after))
    }

    /** The first word of the Mac on a new connection. */
    fun greeted(hello: Heard.Hello): List<Act> {
        val target = scanned?.mac ?: mac ?: return emptyList()
        if (hello.version != Scanned.VERSION) return listOf(Act.Hang, show(Stage.OLD))
        failed = 0
        ticket?.let {
            ticket = null
            usesTicket = true
            return listOf(Act.Send(Says.back(it.letters)))
        }
        val purpose = if (scanned == null) Purpose.LOGIN else Purpose.PAIR
        return listOf(show(Stage.FINGER), Act.Sign(purpose, purpose.signed(hello.random, target.seal)))
    }

    /** The finger was given: the signature, and the key it belongs to. */
    fun signed(sign: String, key: String): List<Act> {
        if (stage != Stage.FINGER) return emptyList()
        val says = scanned?.let { Says.pair(it.code, key, name, sign) } ?: Says.login(sign)
        return listOf(show(Stage.SEEK), Act.Send(says))
    }

    fun notSigned(why: Refused): List<Act> {
        if (stage != Stage.FINGER) return emptyList()
        return listOf(Act.Hang, show(if (why == Refused.KEY_IS_GONE) Stage.STRANGE else Stage.LOCKED))
    }

    /** The phone is in. */
    fun isIn(heard: Heard.In): List<Act> {
        val keep = scanned?.let { Act.Keep(it.mac) }
        scanned?.let { mac = it.mac }
        scanned = null
        usesTicket = false
        ticket = Ticket(heard.ticket, heard.awayMillis)
        waits.again()
        return listOfNotNull(keep, Act.SayAlive(heard.aliveMillis), show(Stage.IN))
    }

    /** The Mac said no, and has ended the connection. */
    fun refused(): List<Act> {
        if (usesTicket) {
            usesTicket = false
            return listOf(Act.Hang) + seek(AFTER_NO_MILLIS)
        }
        val wasPairing = scanned != null
        scanned = null
        return listOf(Act.Hang, show(if (wasPairing) Stage.USED else Stage.STRANGE))
    }

    /** The connection ended, or none came about. */
    fun lost(): List<Act> {
        usesTicket = false
        val target = scanned?.mac ?: mac ?: return emptyList()
        if (stage == Stage.FINGER) return listOf(Act.Hang, show(Stage.LOCKED))
        failed++
        val next = when {
            stage == Stage.IN -> Stage.AWAY
            stage == Stage.SEEK && failed >= target.hosts.size -> Stage.LOST
            else -> stage
        }
        // The other host is tried at once, and then it waits.
        val after = if (failed % target.hosts.size == 0 || stage == Stage.IN) waits.next() else 0
        return listOf(show(next), Act.Connect(target, target.hosts[failed % target.hosts.size], after))
    }

    private fun show(next: Stage): Act {
        stage = next
        return Act.Show(next)
    }

    private companion object {
        /** The Mac hears nobody from an address for a second after it has said no to it. */
        const val AFTER_NO_MILLIS = 1_500L
    }
}
