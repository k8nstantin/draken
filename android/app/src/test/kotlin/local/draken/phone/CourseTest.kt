package local.draken.phone

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CourseTest {
    private val hello = Heard.Hello(1, ByteArray(32) { 7 })
    private val home = Mac("10.0.0.7", 47_365, "home.local", ByteArray(32) { 3 })
    private val scan = Scanned.read("draken:1:10.0.0.9:47365:mac.local:${"A".repeat(43)}:${"A".repeat(22)}")!!

    private fun course(mac: Mac? = home) = Course(mac, "My phone", Waits { 0.0 })

    private fun into(ticket: String = "t") = Heard.In(ticket, 300_000, 15_000)

    private fun said(acts: List<Act>) = acts.map {
        when (it) {
            is Act.Show -> it.stage.name
            is Act.Connect -> "${it.host} after ${it.afterMillis}"
            is Act.Hang -> "hang"
            is Act.Sign -> "sign to ${it.purpose}"
            is Act.Send -> it.bytes.drop(4).toByteArray().toString(Charsets.UTF_8)
            is Act.SayAlive -> "alive every ${it.everyMillis}"
            is Act.Keep -> "keep ${it.mac.name}"
        }
    }

    /** A phone that is in. */
    private fun isIn() = course().apply {
        shown(0, true)
        greeted(hello)
        signed("s", "k")
        isIn(into())
    }

    @Test
    fun `the first time it scans, asks for the finger and pairs`() {
        val course = course(null)
        assertEquals(listOf("SCAN"), said(course.shown(0, true)))
        assertEquals(listOf("SEEK", "10.0.0.9 after 0"), said(course.scanned(scan)))
        assertEquals(emptyList<String>(), said(course.scanned(scan)))
        assertEquals(listOf("FINGER", "sign to PAIR"), said(course.greeted(hello)))
        val (shows, says) = said(course.signed("s", "k"))
        assertEquals("SEEK", shows)
        assertTrue(says, says.startsWith("{\"pair\":{") && says.contains("\"name\":\"My phone\""))
        assertEquals(listOf("keep mac.local", "alive every 15000", "IN"), said(course.isIn(into())))
    }

    @Test
    fun `a paired phone needs the finger alone`() {
        val course = course()
        assertEquals(listOf("SEEK", "10.0.0.7 after 0"), said(course.shown(0, true)))
        assertEquals(listOf("FINGER", "sign to LOGIN"), said(course.greeted(hello)))
        assertEquals(listOf("SEEK", """{"login":{"sign":"s"}}"""), said(course.signed("s", "k")))
        assertEquals(listOf("alive every 15000", "IN"), said(course.isIn(into())))
    }

    @Test
    fun `within five minutes it comes back without the finger, and once with each ticket`() {
        val course = isIn()
        assertEquals(listOf("hang"), said(course.hidden(1_000)))
        assertEquals(listOf("AWAY", "10.0.0.7 after 0"), said(course.shown(300_999, true)))
        assertEquals(listOf("""{"back":{"ticket":"t"}}"""), said(course.greeted(hello)))
        // The connection goes before the answer: the ticket may be used, and the finger is asked for.
        course.lost()
        assertEquals(listOf("FINGER", "sign to LOGIN"), said(course.greeted(hello)))
    }

    @Test
    fun `after five minutes nothing of the drum is seen before the finger`() {
        val course = isIn()
        course.hidden(1_000)
        assertEquals(listOf("SEEK", "10.0.0.7 after 0"), said(course.shown(301_000, true)))
        assertEquals(listOf("FINGER", "sign to LOGIN"), said(course.greeted(hello)))
    }

    @Test
    fun `a ticket that is refused leads to the finger, and a login that is refused to the camera`() {
        val course = isIn()
        course.hidden(0)
        course.shown(1, true)
        course.greeted(hello)
        assertEquals(listOf("hang", "SEEK", "10.0.0.7 after 1500"), said(course.refused()))
        course.greeted(hello)
        course.signed("s", "k")
        assertEquals(listOf("hang", "STRANGE"), said(course.refused()))
        assertEquals(listOf("hang", "SCAN"), said(course.scanAgain()))
    }

    @Test
    fun `a code that is refused is told, and the Mac that was paired stays`() {
        val course = course()
        course.shown(0, true)
        course.scanAgain()
        course.scanned(scan)
        course.greeted(hello)
        course.signed("s", "k")
        assertEquals(listOf("hang", "USED"), said(course.refused()))
        assertEquals(listOf("hang", "SEEK", "10.0.0.7 after 0"), said(course.again()))
    }

    @Test
    fun `a Mac that is not there is looked for by its name, and then again and again`() {
        val course = course()
        course.shown(0, true)
        assertEquals(listOf("SEEK", "home.local after 0"), said(course.lost()))
        assertEquals(listOf("LOST", "10.0.0.7 after 1000"), said(course.lost()))
        assertEquals(listOf("LOST", "home.local after 0"), said(course.lost()))
        assertEquals(listOf("LOST", "10.0.0.7 after 2000"), said(course.lost()))
        assertEquals(listOf("hang", "SEEK", "10.0.0.7 after 0"), said(course.again()))
        assertEquals(listOf("FINGER", "sign to LOGIN"), said(course.greeted(hello)))
    }

    @Test
    fun `a connection that is lost leaves the drum as it was and comes back by itself`() {
        val course = isIn()
        assertEquals(listOf("AWAY", "home.local after 1000"), said(course.lost()))
        assertEquals(listOf("AWAY", "10.0.0.7 after 2000"), said(course.lost()))
        assertEquals(listOf("""{"back":{"ticket":"t"}}"""), said(course.greeted(hello)))
        assertEquals(listOf("alive every 15000", "IN"), said(course.isIn(into("next"))))
    }

    @Test
    fun `a finger that is not given is asked for by a tap`() {
        val course = course()
        course.shown(0, true)
        course.greeted(hello)
        assertEquals(listOf("hang", "LOCKED"), said(course.notSigned(Refused.NOT_GIVEN)))
        assertEquals(emptyList<String>(), said(course.signed("s", "k")))
        assertEquals(listOf("hang", "SEEK", "10.0.0.7 after 0"), said(course.again()))
        course.greeted(hello)
        assertEquals("the Mac waited long enough", listOf("hang", "LOCKED"), said(course.lost()))
        course.again()
        course.greeted(hello)
        assertEquals(listOf("hang", "STRANGE"), said(course.notSigned(Refused.KEY_IS_GONE)))
    }

    @Test
    fun `without a finger, with other words and without a camera it says so`() {
        assertEquals(listOf("NO_FINGER"), said(course().shown(0, false)))
        val course = course()
        course.shown(0, true)
        assertEquals(listOf("hang", "OLD"), said(course.greeted(Heard.Hello(2, ByteArray(32)))))
        assertEquals(listOf("NO_CAMERA"), said(course.mayNotLook()))
    }

    private fun link(address: String) =
        Scanned.read("draken:1:$address:47365:mac.local:${"A".repeat(43)}:${"A".repeat(22)}")!!

    @Test
    fun `a link asks first, and connects only after the tap`() {
        val course = course(null)
        course.shown(0, true)
        assertEquals(listOf("hang", "ASK"), said(course.opened(link("192.168.1.20"))))
        assertEquals("mac.local" to false, course.asked?.name to course.replaces)
        course.hidden(1)
        assertEquals("it still asks after it was out of sight", listOf("ASK"), said(course.shown(2, true)))
        assertEquals(listOf("SEEK", "192.168.1.20 after 0"), said(course.connect()))
        assertEquals(listOf("FINGER", "sign to PAIR"), said(course.greeted(hello)))
        assertEquals("a second tap", emptyList<String>(), said(course.connect()))
    }

    @Test
    fun `a link that is not wanted leaves the Mac that was paired`() {
        val course = isIn()
        assertEquals(listOf("hang", "ASK"), said(course.opened(link("10.0.0.9"))))
        assertEquals(true, course.replaces)
        assertEquals(listOf("hang", "SEEK", "10.0.0.7 after 0"), said(course.leave()))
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
