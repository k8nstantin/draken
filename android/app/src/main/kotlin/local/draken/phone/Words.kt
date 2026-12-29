package local.draken.phone

import org.json.JSONException
import org.json.JSONObject
import java.io.DataInputStream
import java.io.IOException
import java.nio.ByteBuffer

/** What a signature is for. The words are those of the Mac, in src/phone/proof.rs. */
enum class Purpose(private val begins: String) {
    PAIR("draken-1 pair\n"),
    LOGIN("draken-1 login\n");

    /** The bytes that are signed: good for one purpose, one connection and one Mac. */
    fun signed(random: ByteArray, seal: ByteArray): ByteArray = begins.toByteArray() + random + seal
}

/** What the Mac says. */
sealed interface Heard {
    class Hello(val version: Int, val random: ByteArray) : Heard

    /** The phone is in. The ticket lets it back in once, for so long. */
    class In(val ticket: String, val awayMillis: Long, val aliveMillis: Long) : Heard

    data object No : Heard

    /** What is new on the drum, as it came: the page reads it. */
    class Drum(val json: String) : Heard

    data object Alive : Heard

    companion object {
        /** The largest message of the Mac: 255 terminals at 3 KB, and as much again. */
        const val MOST_BYTES = 2_000_000
        private const val RANDOM = 32
        private const val SECOND = 1_000L

        /** Waits for one message and reads it. A message with other words ends the connection. */
        fun next(from: DataInputStream): Heard {
            val long = from.readInt()
            if (long !in 1..MOST_BYTES) throw IOException("a message of $long bytes")
            val bytes = ByteArray(long)
            from.readFully(bytes)
            return try {
                read(bytes.toString(Charsets.UTF_8))
            } catch (_: JSONException) {
                throw IOException("a message that is none")
            }
        }

        fun read(text: String): Heard {
            when (text) {
                "\"no\"" -> return No
                "\"alive\"" -> return Alive
            }
            val whole = JSONObject(text)
            whole.optJSONObject("hello")?.let {
                val random = Letters64.read(it.getString("random"), RANDOM) ?: throw JSONException("random")
                return Hello(it.getInt("version"), random)
            }
            whole.optJSONObject("in")?.let {
                return In(it.getString("ticket"), it.getLong("away_secs") * SECOND, it.getLong("alive_secs") * SECOND)
            }
            whole.optJSONObject("drum")?.let { return Drum(it.toString()) }
            throw JSONException("not known")
        }
    }
}

/** What the phone says, as the bytes that go out: the length in four bytes, the highest first, and the JSON. */
object Says {
    val ALIVE = framed("\"alive\"")

    fun pair(code: String, key: String, name: String, sign: String): ByteArray =
        about("pair", "code" to code, "key" to key, "name" to name, "sign" to sign)

    fun login(sign: String): ByteArray = about("login", "sign" to sign)

    fun back(ticket: String): ByteArray = about("back", "ticket" to ticket)

    private fun about(what: String, vararg with: Pair<String, String>): ByteArray {
        val inside = JSONObject()
        with.forEach { (name, value) -> inside.put(name, value) }
        return framed(JSONObject().put(what, inside).toString())
    }

    private fun framed(json: String): ByteArray {
        val bytes = json.toByteArray()
        return ByteBuffer.allocate(Int.SIZE_BYTES + bytes.size).putInt(bytes.size).put(bytes).array()
    }
}
