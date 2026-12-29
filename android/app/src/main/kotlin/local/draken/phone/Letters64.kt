package local.draken.phone

import java.util.Base64

/** Bytes as the letters of base64url without padding, as the Mac writes and reads them. */
object Letters64 {
    fun written(bytes: ByteArray): String = Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)

    /** The bytes of these letters; none when they are no such letters or another number of bytes. */
    fun read(letters: String, count: Int): ByteArray? =
        try {
            Base64.getUrlDecoder().decode(letters).takeIf { it.size == count }
        } catch (_: IllegalArgumentException) {
            null
        }
}
