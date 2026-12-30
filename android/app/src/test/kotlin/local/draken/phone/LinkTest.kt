package local.draken.phone

import org.junit.After
import org.junit.AfterClass
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.BeforeClass
import org.junit.Test
import java.io.DataInputStream
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.nio.ByteBuffer
import java.nio.file.Files
import java.security.KeyStore
import java.security.MessageDigest
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLServerSocket
import javax.net.ssl.SSLSocket

/** The connection to a Mac, tried against a real server of TLS on this computer with a certificate made for it. */
class LinkTest {
    private val heard = LinkedBlockingQueue<Any>()
    private val server = tls.serverSocketFactory.createServerSocket(0, 1, InetAddress.getLoopbackAddress()) as SSLServerSocket
    private var link: Link? = null

    @After
    fun close() {
        link?.close()
        server.close()
    }

    private fun starts(port: Int = server.localPort, seal: ByteArray = Companion.seal): Link {
        val mac = Mac("127.0.0.1", port, "localhost", seal)
        return Link(mac, mac.address, { heard.add(it) }, { heard.add(END) }).also {
            link = it
            it.start()
        }
    }

    private fun comes(): Any? = heard.poll(LONG, TimeUnit.SECONDS)

    private fun accepted() = (server.accept() as SSLSocket).apply { soTimeout = LONG.toInt() * 1_000 }

    private fun Socket.says(json: String) {
        val bytes = json.toByteArray()
        getOutputStream().write(ByteBuffer.allocate(Int.SIZE_BYTES + bytes.size).putInt(bytes.size).put(bytes).array())
    }

    private fun Socket.hears(): String {
        val from = DataInputStream(getInputStream())
        return String(ByteArray(from.readInt()).also(from::readFully))
    }

    @Test
    fun `what the Mac says is heard, and what is sent arrives in its order`() {
        val link = starts()
        val mac = accepted()
        mac.says("\"alive\"")
        assertEquals(Heard.Alive, comes())
        for (one in 1..3) link.send(Says.page("""{"n":$one}"""))
        assertEquals(listOf("""{"n":1}""", """{"n":2}""", """{"n":3}"""), List(3) { mac.hears() })
        assertEquals("TLSv1.3", mac.session.protocol)
    }

    @Test
    fun `another Mac at the same address hears nothing`() {
        val link = starts(seal = ByteArray(SEAL))
        val other = accepted()
        assertTrue(runCatching { other.startHandshake(); other.hears() }.isFailure)
        assertEquals(END, comes())
        link.send(Says.ALIVE)
        assertNull(heard.poll())
    }

    @Test
    fun `it says so often that it is there, and a Mac that is silent is gone`() {
        val link = starts()
        val mac = accepted()
        mac.says("\"alive\"")
        assertEquals(Heard.Alive, comes())
        link.sayAlive(OFTEN)
        assertEquals(listOf("\"alive\"", "\"alive\""), List(2) { mac.hears() })
        // The wait that is under way was begun before; what comes next begins the short one.
        mac.says("\"alive\"")
        assertEquals(Heard.Alive, comes())
        assertEquals(END, comes())
    }

    @Test
    fun `the end is told once, whoever ends it`() {
        val link = starts()
        val mac = accepted()
        mac.says("\"alive\"")
        assertEquals(Heard.Alive, comes())
        mac.close()
        assertEquals(END, comes())
        link.close()
        link.finish()
        link.send(Says.ALIVE)
        assertNull(heard.poll(OFTEN, TimeUnit.MILLISECONDS))
    }

    @Test
    fun `what was sent before the end still arrives`() {
        val link = starts()
        val mac = accepted()
        mac.says("\"alive\"")
        assertEquals(Heard.Alive, comes())
        link.send(Says.page("""{"last":1}"""))
        link.finish()
        assertEquals("""{"last":1}""", mac.hears())
        assertEquals(END, comes())
    }

    @Test
    fun `a Mac that is not there ends it`() {
        val nobody = ServerSocket(0).use { it.localPort }
        starts(port = nobody)
        assertEquals(END, comes())
    }

    @Test
    fun `a message over the limit ends it before it is there`() {
        starts()
        val mac = accepted()
        mac.startHandshake()
        mac.getOutputStream().write(byteArrayOf(0x7f, -1, -1, -1))
        assertEquals(END, comes())
    }

    private companion object {
        const val END = "the end"
        const val SEAL = 32

        /** Seconds after which a test gives up. */
        const val LONG = 10L

        /** Milliseconds between two words that it is there. */
        const val OFTEN = 100L

        private lateinit var folder: File
        lateinit var tls: SSLContext
        lateinit var seal: ByteArray

        /** Java has no words of its own for a certificate that signs itself: its own keytool makes one. */
        @JvmStatic
        @BeforeClass
        fun makeCertificate() {
            folder = Files.createTempDirectory("draken-link").toFile()
            val file = File(folder, "mac.p12")
            val word = "of the tests"
            val made = ProcessBuilder(
                File(System.getProperty("java.home"), "bin/keytool").path, "-genkeypair", "-alias", "mac", "-keyalg", "EC",
                "-groupname", "secp256r1", "-dname", "CN=mac.local", "-storetype", "PKCS12", "-storepass", word, "-keystore", file.path,
            ).redirectErrorStream(true).start()
            val told = made.inputStream.bufferedReader().readText()
            assertEquals(told, 0, made.waitFor())
            val keys = KeyStore.getInstance("PKCS12").apply { file.inputStream().use { load(it, word.toCharArray()) } }
            seal = MessageDigest.getInstance("SHA-256").digest(keys.getCertificate("mac").encoded)
            assertArrayEquals(ByteArray(0), seal.copyOfRange(SEAL, seal.size))
            val with = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(keys, word.toCharArray()) }
            tls = SSLContext.getInstance("TLSv1.3").apply { init(with.keyManagers, null, null) }
        }

        @JvmStatic
        @AfterClass
        fun leaveNothing() {
            folder.deleteRecursively()
        }
    }
}
