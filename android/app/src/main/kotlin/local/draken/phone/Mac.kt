package local.draken.phone

/** Where the Mac is, and how it is known: the SHA-256 of its certificate. */
class Mac(val address: String, val port: Int, val name: String, val seal: ByteArray) {
    /** Where it is looked for, one after the other: the router may have given it another address. */
    val hosts: List<String> get() = listOf(address, name)

    /** Whether both are one Mac, wherever it is: it is known by its certificate. */
    fun isSameAs(other: Mac) = seal.contentEquals(other.seal)

    /** Whether its address is one of a private network, as every home has it. */
    val isPrivate: Boolean
        get() {
            val (first, second) = address.split('.').map(String::toInt)
            return first == 10 || first == 192 && second == 168 || first == 172 && second in 16..31
        }
}

/** What the QR code says: the Mac, and the code that is good for one pairing. */
class Scanned private constructor(val mac: Mac, val code: String) {
    /** Why letters are no code of Draken. */
    enum class Not { DRAKEN, THIS_NUMBER }

    companion object {
        /** The number of the words that this app speaks. */
        const val VERSION = 1
        private const val PARTS = 7
        private const val MOST = 512
        private const val SEAL = 32
        private const val CODE = 16
        private val PORTS = 1..65_535
        private val ADDRESS = Regex("""\d{1,3}(\.\d{1,3}){3}""")
        private val NAME = Regex("""[A-Za-z0-9-]{1,63}\.local""")

        /**
         * Reads 1:ADDRESS:PORT:NAME.local:SHA256:CODE after draken: or after the # of a link. What is wrong goes to
         * [not].
         */
        fun read(text: String, not: (Not) -> Unit = {}): Scanned? {
            val isLink = text.startsWith("https://") || text.startsWith("http://")
            val letters = if (isLink) "draken:" + text.substringAfter('#', "") else text
            val parts = letters.take(MOST + 1).split(':')
            val number = parts.getOrNull(1)?.toIntOrNull()
            if (letters.length > MOST || parts[0] != "draken" || number == null) {
                not(Not.DRAKEN)
                return null
            }
            if (number != VERSION) {
                not(Not.THIS_NUMBER)
                return null
            }
            val read = if (parts.size == PARTS) whole(parts) else null
            if (read == null) not(Not.DRAKEN)
            return read
        }

        private fun whole(parts: List<String>): Scanned? {
            val (address, port, name, seal, code) = parts.drop(2)
            val isAddress = ADDRESS.matches(address) && address.split('.').all { it.toInt() < 256 }
            val number = port.toIntOrNull()?.takeIf { it in PORTS } ?: return null
            val bytes = Letters64.read(seal, SEAL) ?: return null
            if (!isAddress || !NAME.matches(name) || Letters64.read(code, CODE) == null) return null
            return Scanned(Mac(address, number, name, bytes), code)
        }
    }
}
