package local.draken.phone

/** What the page shows. */
enum class Stage {
    /** The camera looks for the code on the Mac. */
    SCAN,

    /** A link has opened the app: is it this Mac? */
    ASK,

    /** The phone asks for the finger, once after it was closed. */
    FINGER,

    /** The finger was not given: a tap asks again. */
    LOCKED,

    /** It looks for the Mac. */
    SEEK,

    /** The drum. */
    IN,

    /** The drum as it was last, while it looks for the Mac again. */
    AWAY,

    /** The Mac is not found. */
    LOST,

    /** The code was used, or its time is over. */
    USED,

    /** The Mac does not know this phone, or its key is gone. */
    STRANGE,

    /** The Mac speaks another number of these words. */
    OLD,

    /** The phone has no finger to ask for. */
    NO_FINGER,

    /** The camera may not be used. */
    NO_CAMERA,
}

/** Why there is no signature. */
enum class Refused { PHONE_IS_LOCKED, KEY_IS_GONE }

/** What is to be done, one after the other. */
sealed interface Act {
    data class Show(val stage: Stage) : Act

    /** Looks for the Mac at this host after so long; the connection before is gone. */
    class Connect(val mac: Mac, val host: String, val afterMillis: Long) : Act

    /** Ends the connection, the finger that is awaited and the look for the Mac that was to come. */
    data object Hang : Act

    /** Asks for the finger. */
    data object AskFinger : Act

    /** Signs with a key of the phone; to pair, with one that is made for it. */
    class Sign(val how: Proof, val bytes: ByteArray) : Act

    class Send(val bytes: ByteArray) : Act

    /** Says so often that the phone is there. */
    class SayAlive(val everyMillis: Long) : Act

    /** Keeps where the Mac is for the next start, and the new key in the place of the old one when it is that. */
    class Keep(val mac: Mac, val isNewKey: Boolean) : Act

    /** The new key is of no use. */
    data object DropNewKey : Act
}

/** How the phone proves that it is the one: what is signed for, and with which of its two keys. */
enum class Proof(val purpose: Purpose, val isNewKey: Boolean) {
    /** It is paired. */
    LOGIN(Purpose.LOGIN, false),

    /** It has a code, and makes a key. */
    PAIR(Purpose.PAIR, true),

    /** It has sent that and heard nothing: the Mac may have taken the new key. */
    LOGIN_NEW(Purpose.LOGIN, true),
}

/**
 * The way from the start to the drum and back to it: what happens leads to what is to be done. It knows no network, no
 * finger, no camera and no clock. [isOpen] is whether the finger was given since the app was closed.
 */
class Course(private var mac: Mac?, private val name: String, private val waits: Waits, isOpen: Boolean = false) {
    var stage = Stage.SEEK
        private set

    var isOpen = isOpen
        private set

    /** What was scanned and is not paired yet. */
    private var scanned: Scanned? = null
    private var linked: Scanned? = null
    private var proof = Proof.LOGIN

    /** Whether the proof was sent on this connection, and no answer has come. */
    private var isSent = false

    /** Whether the drum was there and may be seen until the Mac is back. */
    private var hasDrum = false
    private var failed = 0

    /** The app comes in sight. */
    fun shown(hasFinger: Boolean): List<Act> = when {
        !hasFinger -> listOf(show(Stage.NO_FINGER))
        linked != null -> listOf(show(Stage.ASK))
        scanned == null && mac == null -> listOf(show(Stage.SCAN))
        else -> seek()
    }

    /** The app goes out of sight: nothing of it goes on. */
    fun hidden(): List<Act> {
        isOver()
        return listOf(Act.Hang)
    }

    fun scanned(code: Scanned): List<Act> {
        if (stage != Stage.SCAN) return emptyList()
        take(code)
        return seek()
    }

    /** With the Mac it is paired with it logs in as ever, and only when that is refused it pairs. */
    private fun take(code: Scanned) {
        scanned = code
        hasDrum = false
        proof = if (mac?.isSameAs(code.mac) == true) Proof.LOGIN else Proof.PAIR
    }

    /** A link has opened the app. Anybody can send one: it asks, and connects nothing by itself. */
    fun opened(code: Scanned): List<Act> {
        if (!code.mac.isPrivate) return emptyList()
        linked = code
        return listOf(Act.Hang, show(Stage.ASK))
    }

    /** The Mac that a link has named, while it is asked about. */
    val asked: Mac? get() = linked?.mac

    /** Whether there is another Mac that it would take the place of. */
    val replaces: Boolean get() = linked?.let { mac?.isSameAs(it.mac) } == false

    /** It is this Mac. */
    fun connect(): List<Act> {
        take(linked ?: return emptyList())
        linked = null
        return seek()
    }

    /** It is not. */
    fun leave(): List<Act> {
        linked = null
        return again()
    }

    /** The operator wants the camera. */
    fun scanAgain(): List<Act> {
        forget()
        linked = null
        return listOf(Act.Hang, show(Stage.SCAN))
    }

    private fun forget() {
        scanned = null
        proof = Proof.LOGIN
    }

    fun mayNotLook(): List<Act> = listOf(show(Stage.NO_CAMERA))

    /** The operator wants it to be tried again. */
    fun again(): List<Act> = if (scanned == null && mac == null) scanAgain() else listOf(Act.Hang) + seek()

    private fun seek(after: Long = 0): List<Act> {
        val target = scanned?.mac ?: mac ?: return listOf(show(Stage.SCAN))
        if (!isOpen) return listOf(show(Stage.FINGER), Act.AskFinger)
        failed = 0
        waits.again()
        return listOf(show(if (hasDrum) Stage.AWAY else Stage.SEEK), Act.Connect(target, target.hosts[0], after))
    }

    /** The finger was given, or not. */
    fun finger(isGiven: Boolean): List<Act> {
        if (stage != Stage.FINGER) return emptyList()
        isOpen = isGiven
        return if (isGiven) seek() else listOf(show(Stage.LOCKED))
    }

    /** The first word of the Mac on a new connection. */
    fun greeted(hello: Heard.Hello): List<Act> {
        val target = scanned?.mac ?: mac ?: return emptyList()
        if (hello.version != Scanned.VERSION) return listOf(Act.Hang, show(Stage.OLD))
        return listOf(Act.Sign(proof, proof.purpose.signed(hello.random, target.seal)))
    }

    /** The signature, and the key it belongs to. */
    fun signed(sign: String, key: String): List<Act> {
        isSent = true
        val code = scanned?.code
        val says = if (proof == Proof.PAIR && code != null) Says.pair(code, key, name, sign) else Says.login(sign, code)
        return listOf(Act.Send(says))
    }

    /** With a locked phone it is tried again, as with a Mac that is not there. */
    fun notSigned(why: Refused): List<Act> = when (why) {
        Refused.PHONE_IS_LOCKED -> listOf(Act.Hang) + lost()
        Refused.KEY_IS_GONE -> listOf(Act.Hang) + if (pairsNext()) seek() else listOf(strange())
    }

    /** After a login that cannot be: with a code there is still a way in. */
    private fun pairsNext(): Boolean {
        if (scanned == null || proof == Proof.PAIR) return false
        proof = Proof.PAIR
        return true
    }

    private fun strange(): Act {
        hasDrum = false
        return show(Stage.STRANGE)
    }

    /** The phone is in. */
    fun isIn(heard: Heard.In): List<Act> {
        val keep = scanned?.let { Act.Keep(it.mac, proof.isNewKey) }
        scanned?.let { mac = it.mac }
        forget()
        isSent = false
        hasDrum = true
        failed = 0
        waits.again()
        return listOfNotNull(keep, Act.SayAlive(heard.aliveMillis), show(Stage.IN))
    }

    /** The Mac said no, and has ended the connection. */
    fun refused(): List<Act> {
        isSent = false
        if (scanned == null) return listOf(Act.Hang, strange())
        if (pairsNext()) return listOf(Act.Hang) + seek(AFTER_NO_MILLIS)
        forget()
        return listOf(Act.Hang, Act.DropNewKey, show(Stage.USED))
    }

    /** A pairing that was sent and not answered: the Mac may have taken it. */
    private fun isOver() {
        if (isSent && proof == Proof.PAIR) proof = Proof.LOGIN_NEW
        isSent = false
    }

    /** The connection ended, or none came about. */
    fun lost(): List<Act> {
        isOver()
        val target = scanned?.mac ?: mac ?: return emptyList()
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
