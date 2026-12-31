package local.draken.phone

import android.annotation.SuppressLint
import android.util.Log
import java.io.DataInputStream
import java.io.IOException
import java.net.InetSocketAddress
import java.net.Socket
import java.security.GeneralSecurityException
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.X509TrustManager

/** Takes the one certificate with this SHA-256, that of the Mac whose code was scanned, and no other. */
@SuppressLint("CustomX509TrustManager") // It is stricter than the usual one: no authority can sign another certificate.
private class Sealed(private val seal: ByteArray) : X509TrustManager {
    override fun checkServerTrusted(chain: Array<out X509Certificate>?, kind: String?) {
        val first = chain?.firstOrNull() ?: throw CertificateException("no certificate")
        val found = MessageDigest.getInstance("SHA-256").digest(first.encoded)
        if (!MessageDigest.isEqual(found, seal)) throw CertificateException("the certificate of another one")
    }

    override fun checkClientTrusted(chain: Array<out X509Certificate>?, kind: String?) =
        throw CertificateException("there are no clients here")

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

/**
 * One connection to the Mac. A thread connects and reads until the end; another one writes. [heard] and [ended] are
 * called on the thread that reads, and [ended] once.
 */
class Link(
    private val mac: Mac,
    private val host: String,
    private val heard: (Heard) -> Unit,
    private val ended: () -> Unit,
) {
    private val plain = Socket()
    private val writer = Executors.newSingleThreadScheduledExecutor { Thread(it, "draken writes") }

    @Volatile
    private var tls: SSLSocket? = null

    fun start() {
        Thread(::run, "draken reads").start()
    }

    fun send(bytes: ByteArray) = later { writer.execute { write(bytes) } }

    /** Says so often that the phone is there. When the Mac is silent for three of these times it is gone. */
    fun sayAlive(everyMillis: Long) = later {
        tls?.soTimeout = (everyMillis * SILENCES).toInt()
        writer.scheduleWithFixedDelay({ write(Says.ALIVE) }, everyMillis, everyMillis, TimeUnit.MILLISECONDS)
    }

    /** The end from this side: what was sent before still goes, and nothing after it. */
    fun finish() = later {
        writer.execute { quietly { plain.shutdownOutput() } }
        writer.schedule(::close, FINISH_MILLIS, TimeUnit.MILLISECONDS)
    }

    fun close() {
        writer.shutdownNow()
        // Closing the plain one ends a read, a write and a handshake at once, and never waits.
        quietly { plain.close() }
    }

    private fun run() {
        try {
            plain.connect(InetSocketAddress(host, mac.port), CONNECT_MILLIS)
            plain.tcpNoDelay = true
            plain.soTimeout = CONNECT_MILLIS
            val from = DataInputStream(handshake().inputStream.buffered())
            while (true) heard(Heard.next(from))
        } catch (end: IOException) {
            // Which one it was, and nothing of what was said.
            Log.i(TAG, "the connection ended: ${end.javaClass.simpleName}")
        } catch (fault: GeneralSecurityException) {
            Log.w(TAG, "no encryption: ${fault.javaClass.simpleName}")
        } finally {
            close()
            ended()
        }
    }

    private fun handshake(): SSLSocket {
        val context = SSLContext.getInstance(TLS)
        context.init(null, arrayOf(Sealed(mac.seal)), SecureRandom())
        val socket = context.socketFactory.createSocket(plain, host, mac.port, true) as SSLSocket
        socket.enabledProtocols = arrayOf(TLS)
        socket.startHandshake()
        socket.soTimeout = PROOF_MILLIS
        tls = socket
        return socket
    }

    private fun write(bytes: ByteArray) {
        try {
            tls?.outputStream?.run {
                write(bytes)
                flush()
            }
        } catch (_: IOException) {
            close()
        }
    }

    /** What comes after the end is of no use to anybody. */
    private fun later(does: () -> Unit) {
        try {
            does()
        } catch (_: RejectedExecutionException) {
            Log.i(TAG, "it had ended")
        }
    }

    private fun quietly(does: () -> Unit) {
        try {
            does()
        } catch (end: IOException) {
            Log.i(TAG, "closing: ${end.javaClass.simpleName}")
        }
    }

    private companion object {
        const val TAG = "draken"
        const val TLS = "TLSv1.3"
        const val CONNECT_MILLIS = 5_000

        /** Longer than the making of a key takes, and the answer to it. */
        const val PROOF_MILLIS = 30_000
        const val SILENCES = 3

        /** The Mac ends the connection sooner. */
        const val FINISH_MILLIS = 1_000L
    }
}
