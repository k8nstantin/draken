package local.draken.phone

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CourseTest {
    private val hello = Heard.Hello(1, ByteArray(32) { 7 })
    private val home = Mac("10.0.0.7", 47_365, "home.local", ByteArray(32) { 3 })
    private val scan = Scanned.read("draken:1:10.0.0.9:47365:mac.local:${"A".repeat(43)}:${"A".repeat(22)}")!!

    /** A code of the Mac it is paired with, at another address. */
    private val again =
        Scanned.read("draken:1:10.0.0.8:47365:home.local:${Letters64.written(home.seal)}:${"B".repeat(21)}A")!!

    private fun course(mac: Mac? = home, isOpen: Boolean = false) = Course(mac, "My phone", Waits { 0.0 }, isOpen)

    private val into = Heard.In(15_000)

    private fun said(acts: List<Act>) = acts.map {
        when (it) {
            is Act.Show -> it.stage.name
            is Act.Connect -> "${it.host} after ${it.afterMillis}"
            is Act.Hang -> "hang"
            is Act.AskFinger -> "ask"
            is Act.Sign -> "sign to ${it.how}"
            is Act.Send -> it.bytes.drop(4).toByteArray().toString(Charsets.UTF_8)
            is Act.SayAlive -> "alive every ${it.everyMillis}"
            is Act.Keep -> "keep ${it.mac.address}${if (it.isNewKey) " and the new key" else ""}"
            is Act.DropNewKey -> "drop the new key"
        }
    }

    /** A phone that is in. */
    private fun isIn() = course().apply {
        shown(true)
        finger(true)
        greeted(hello)
        signed("s", "k")
        isIn(into)
    }

    /** It scans this with the camera, and has signed. */
    private fun Course.scans(code: Scanned) {
        scanAgain()
        scanned(code)
        greeted(hello)
        signed("s", "k")
    }

    @Test
    fun `the first time it scans, asks for the finger once and pairs`() {
        val course = course(null)
        assertEquals(listOf("SCAN"), said(course.shown(true)))
        assertEquals(listOf("FINGER", "ask"), said(course.scanned(scan)))
        assertEquals(emptyList<String>(), said(course.scanned(scan)))
        assertEquals(listOf("SEEK", "10.0.0.9 after 0"), said(course.finger(true)))
        assertEquals(listOf("sign to PAIR"), said(course.greeted(hello)))
        val says = said(course.signed("s", "k")).single()
        assertTrue(says, says.startsWith("{\"pair\":{") && says.contains("\"name\":\"My phone\""))
        val done = listOf("keep 10.0.0.9 and the new key", "alive every 15000", "IN")
        assertEquals(done, said(course.isIn(into)))
    }

    @Test
    fun `opened after it was closed it asks for the finger before it looks for the Mac`() {
        val course = course()
        assertEquals(listOf("FINGER", "ask"), said(course.shown(true)))
        assertEquals(listOf("SEEK", "10.0.0.7 after 0"), said(course.finger(true)))
        assertEquals(listOf("sign to LOGIN"), said(course.greeted(hello)))
        assertEquals(listOf("""{"login":{"sign":"s"}}"""), said(course.signed("s", "k")))
        assertEquals(listOf("alive every 15000", "IN"), said(course.isIn(into)))
        assertTrue(course.isOpen)
    }

    @Test
    fun `from then on it comes back without a word, as often as it likes`() {
        val course = isIn()
        repeat(3) {
            assertEquals(listOf("hang"), said(course.hidden()))
            assertEquals(listOf("AWAY", "10.0.0.7 after 0"), said(course.shown(true)))
            assertEquals(listOf("sign to LOGIN"), said(course.greeted(hello)))
            course.signed("s", "k")
            assertEquals(listOf("alive every 15000", "IN"), said(course.isIn(into)))
        }
        // Android has ended the app by itself: the finger was given, and there is no drum to show yet.
        assertEquals(listOf("SEEK", "10.0.0.7 after 0"), said(course(isOpen = true).shown(true)))
    }

    @Test
    fun `a finger that is not given is asked for by a tap, and nothing is looked for`() {
        val course = course()
        course.shown(true)
        assertEquals(listOf("LOCKED"), said(course.finger(false)))
        assertEquals("a late one", emptyList<String>(), said(course.finger(true)))
        assertEquals(listOf("hang", "FINGER", "ask"), said(course.again()))
        course.hidden()
        assertEquals("out of sight it was taken away", listOf("FINGER", "ask"), said(course.shown(true)))
    }

    @Test
    fun `a new code of the same Mac is a login`() {
        val course = isIn()
        course.scanAgain()
        assertEquals(listOf("SEEK", "10.0.0.8 after 0"), said(course.scanned(again)))
        assertEquals(listOf("sign to LOGIN"), said(course.greeted(hello)))
        val says = said(course.signed("s", "k")).single()
        assertTrue(says, says.startsWith("{\"login\":{") && says.contains(again.code))
        assertEquals(listOf("keep 10.0.0.8", "alive every 15000", "IN"), said(course.isIn(into)))
    }

    @Test
    fun `and pairs when that login is refused or its key is gone`() {
        val refused = isIn()
        refused.scans(again)
        assertEquals(listOf("hang", "SEEK", "10.0.0.8 after 1500"), said(refused.refused()))
        assertEquals(listOf("sign to PAIR"), said(refused.greeted(hello)))
        refused.signed("s", "k")
        assertEquals("keep 10.0.0.8 and the new key", said(refused.isIn(into)).first())
        val gone = isIn()
        gone.scanAgain()
        gone.scanned(again)
        gone.greeted(hello)
        assertEquals(listOf("hang", "SEEK", "10.0.0.8 after 0"), said(gone.notSigned(Refused.KEY_IS_GONE)))
        assertEquals(listOf("sign to PAIR"), said(gone.greeted(hello)))
    }

    @Test
    fun `a code that is refused leaves the phone as connected as it was`() {
        val course = isIn()
        course.scans(scan)
        assertEquals(listOf("hang", "drop the new key", "USED"), said(course.refused()))
        assertEquals("10.0.0.7 after 0", said(course.again()).last())
        assertEquals(listOf("sign to LOGIN"), said(course.greeted(hello)))
    }

    @Test
    fun `a pairing that was sent and not answered is a login with the new key next`() {
        for (ends in listOf<(Course) -> Unit>({ it.lost() }, { it.hidden(); it.shown(true) })) {
            val course = isIn()
            course.scans(scan)
            ends(course)
            assertEquals(listOf("sign to LOGIN_NEW"), said(course.greeted(hello)))
            course.signed("s", "k")
            assertEquals("keep 10.0.0.9 and the new key", said(course.isIn(into)).first())
        }
    }

    @Test
    fun `when the Mac has not heard of that pairing the code is still good`() {
        val course = isIn()
        course.scans(scan)
        course.lost()
        course.greeted(hello)
        course.signed("s", "k")
        assertEquals("10.0.0.9 after 1500", said(course.refused()).last())
        assertEquals(listOf("sign to PAIR"), said(course.greeted(hello)))
        course.lost()
        assertEquals("nothing was sent", listOf("sign to PAIR"), said(course.greeted(hello)))
    }

    @Test
    fun `a login that is refused, or has no key, leads to the camera`() {
        val course = isIn()
        course.lost()
        course.greeted(hello)
        course.signed("s", "k")
        assertEquals(listOf("hang", "STRANGE"), said(course.refused()))
        assertEquals(listOf("hang", "SCAN"), said(course.scanAgain()))
        val other = course(isOpen = true)
        other.shown(true)
        other.greeted(hello)
        assertEquals(listOf("hang", "STRANGE"), said(other.notSigned(Refused.KEY_IS_GONE)))
    }

    @Test
    fun `with a locked phone it is tried again, as with a Mac that is not there`() {
        val course = isIn()
        course.lost()
        course.greeted(hello)
        val tries = listOf("hang", "AWAY", "10.0.0.7 after 2000")
        assertEquals(tries, said(course.notSigned(Refused.PHONE_IS_LOCKED)))
    }

    @Test
    fun `a Mac that is not there is looked for by its name, and then again and again`() {
        val course = course(isOpen = true)
        course.shown(true)
        assertEquals(listOf("SEEK", "home.local after 0"), said(course.lost()))
        assertEquals(listOf("LOST", "10.0.0.7 after 1000"), said(course.lost()))
        assertEquals(listOf("LOST", "home.local after 0"), said(course.lost()))
        assertEquals(listOf("LOST", "10.0.0.7 after 2000"), said(course.lost()))
        assertEquals(listOf("hang", "SEEK", "10.0.0.7 after 0"), said(course.again()))
    }

    @Test
    fun `a connection that is lost leaves the drum as it was and comes back by itself`() {
        val course = isIn()
        assertEquals(listOf("AWAY", "home.local after 1000"), said(course.lost()))
        assertEquals(listOf("AWAY", "10.0.0.7 after 2000"), said(course.lost()))
        assertEquals(listOf("sign to LOGIN"), said(course.greeted(hello)))
        course.signed("s", "k")
        assertEquals(listOf("alive every 15000", "IN"), said(course.isIn(into)))
    }

    @Test
    fun `without a finger, with other words and without a camera it says so`() {
        assertEquals(listOf("NO_FINGER"), said(course().shown(false)))
        val course = course(isOpen = true)
        course.shown(true)
        assertEquals(listOf("hang", "OLD"), said(course.greeted(Heard.Hello(2, ByteArray(32)))))
        assertEquals(listOf("NO_CAMERA"), said(course.mayNotLook()))
    }

    private fun link(address: String) =
        Scanned.read("draken:1:$address:47365:mac.local:${"A".repeat(43)}:${"A".repeat(22)}")!!

    @Test
    fun `a link asks first, and connects only after the tap`() {
        val course = course(null)
        course.shown(true)
        assertEquals(listOf("hang", "ASK"), said(course.opened(link("192.168.1.20"))))
        assertEquals("mac.local" to false, course.asked?.name to course.replaces)
        course.hidden()
        assertEquals("it still asks after it was out of sight", listOf("ASK"), said(course.shown(true)))
        assertEquals(listOf("FINGER", "ask"), said(course.connect()))
        assertEquals(listOf("SEEK", "192.168.1.20 after 0"), said(course.finger(true)))
        assertEquals(listOf("sign to PAIR"), said(course.greeted(hello)))
        assertEquals("a second tap", emptyList<String>(), said(course.connect()))
    }

    @Test
    fun `a link that is not wanted leaves the Mac that was paired`() {
        val course = isIn()
        assertEquals(listOf("hang", "ASK"), said(course.opened(link("10.0.0.9"))))
        assertEquals(true, course.replaces)
        assertEquals(listOf("hang", "AWAY", "10.0.0.7 after 0"), said(course.leave()))
        course.opened(again)
        assertEquals("it is the Mac it has", false, course.replaces)
    }

    @Test
    fun `a link to an address outside of a private network does nothing`() {
        val course = isIn()
        for (address in listOf("8.8.8.8", "172.15.0.1", "172.32.0.1", "192.169.0.1", "127.0.0.1", "169.254.1.1")) {
            assertEquals(address, emptyList<String>(), said(course.opened(link(address))))
        }
        for (address in listOf("172.16.0.1", "172.31.0.1", "10.1.2.3")) assertTrue(link(address).mac.isPrivate)
        assertEquals(Stage.IN, course.stage)
    }
}
