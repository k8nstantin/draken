package local.draken.phone

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.DataInputStream
import java.io.IOException
import java.nio.ByteBuffer

class WordsTest {
    private val seal = "A".repeat(43)
    private val code = "B".repeat(21) + "A"
    private val good = "draken:1:192.168.1.20:47365:my-mac.local:$seal:$code"

    private fun not(letters: String): Scanned.Not? {
        var why: Scanned.Not? = null
        assertNull(letters, Scanned.read(letters) { why = it })
        return why
    }

    @Test
    fun `the letters of the code say where the Mac is and how it is known`() {
        val read = Scanned.read(good)!!
        assertEquals(listOf("192.168.1.20", "my-mac.local"), read.mac.hosts)
        assertEquals(47_365, read.mac.port)
        assertArrayEquals(ByteArray(32), read.mac.seal)
        assertEquals(code, read.code)
    }

    @Test
    fun `the QR code is a link, and its letters stand after the #`() {
        val link = "https://k8nstantin.github.io/draken/phone/#" + good.removePrefix("draken:")
        assertEquals("my-mac.local" to code, Scanned.read(link)?.let { it.mac.name to it.code })
        assertEquals(Scanned.Not.DRAKEN, not("https://example.com/#" + good.dropLast(1).removePrefix("draken:")))
        assertEquals(code, Scanned.read(link.replace("https", "http"))?.code)
        assertEquals(Scanned.Not.DRAKEN, not(link.replace("https", "ftp")))
    }

    @Test
    fun `letters that are none of Draken are refused`() {
        val others = listOf(
            "", "https://example.com", "draken", good.dropLast(1), "$good:more", good.replace("192", "392"),
            good.replace("47365", "0"), good.replace("47365", "65536"), good.replace("47365", "many"),
            good.replace("my-mac.local", "example.com"), good.replace("my-mac", "my mac"), good + "A".repeat(600),
        )
        for (letters in others) assertEquals(letters, Scanned.Not.DRAKEN, not(letters))
        assertEquals(Scanned.Not.THIS_NUMBER, not(good.replace("draken:1", "draken:2")))
    }

    @Test
    fun `what is signed is the purpose, the random bytes and the seal`() {
        val signed = Purpose.LOGIN.signed(ByteArray(32) { 1 }, ByteArray(32) { 2 })
        assertEquals("draken-1 login\n", signed.copyOf(15).toString(Charsets.UTF_8))
        assertArrayEquals(ByteArray(32) { 1 } + ByteArray(32) { 2 }, signed.copyOfRange(15, 79))
        assertTrue(Purpose.PAIR.signed(ByteArray(0), ByteArray(0)).contentEquals("draken-1 pair\n".toByteArray()))
    }

    private fun framed(json: String): DataInputStream {
        val bytes = json.toByteArray()
        val whole = ByteBuffer.allocate(4 + bytes.size).putInt(bytes.size).put(bytes).array()
        return DataInputStream(ByteArrayInputStream(whole))
    }

    @Test
    fun `the words of the Mac are read, and others end the connection`() {
        val hello = Heard.next(framed("""{"hello":{"version":1,"random":"$seal"}}""")) as Heard.Hello
        assertEquals(1 to 32, hello.version to hello.random.size)
        val into = Heard.next(framed("""{"in":{"alive_secs":15}}""")) as Heard.In
        assertEquals(15_000L, into.aliveMillis)
        assertEquals(Heard.No, Heard.next(framed("\"no\"")))
        assertEquals(Heard.Alive, Heard.next(framed("\"alive\"")))
        for (news in listOf("""{"drum":{"now_ms":5}}""", """{"screen":{"id":3}}""", """{"said":{"new":7}}""")) {
            assertEquals(news, (Heard.next(framed(news)) as Heard.News).json)
        }
        for (other in listOf("\"what\"", "{}", "[", """{"hello":{"version":1,"random":"AA"}}""", """{"in":{}}""", """{"drum":{},"stage":1}""")) {
            assertThrows(other, IOException::class.java) { Heard.next(framed(other)) }
        }
        val long = DataInputStream(ByteArrayInputStream(byteArrayOf(127, 0, 0, 0)))
        assertThrows(IOException::class.java) { Heard.next(long) }
    }

    @Test
    fun `a message has its length before it`() {
        val withCode = Says.login("abc", "xyz").drop(4).toByteArray().toString(Charsets.UTF_8)
        assertTrue(withCode, withCode.contains("\"code\":\"xyz\""))
        val bytes = Says.login("abc", null)
        val json = """{"login":{"sign":"abc"}}"""
        assertEquals(json.length, ByteBuffer.wrap(bytes).getInt())
        assertEquals(json, bytes.copyOfRange(4, bytes.size).toString(Charsets.UTF_8))
        assertEquals("\"alive\"", Says.ALIVE.copyOfRange(4, Says.ALIVE.size).toString(Charsets.UTF_8))
    }

    @Test
    fun `it waits 1, 2, 4 and so on to 30 seconds, and less by chance`() {
        val waits = Waits { 0.0 }
        assertEquals(listOf(1_000L, 2_000, 4_000, 8_000, 16_000, 30_000, 30_000), List(7) { waits.next() })
        waits.again()
        assertEquals(1_000L, waits.next())
        assertEquals(750L, Waits { 1.0 }.next())
    }
}
