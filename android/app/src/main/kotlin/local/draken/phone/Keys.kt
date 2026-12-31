package local.draken.phone

import android.app.KeyguardManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.security.keystore.StrongBoxUnavailableException
import android.util.Log
import java.math.BigInteger
import java.security.GeneralSecurityException
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.ProviderException
import java.security.Signature
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec

/**
 * The key of this phone, and while it is paired a new one beside it. They are made in the secure hardware, never leave
 * it, and sign only while the phone is unlocked. The calls may take a while: they are not for the main thread.
 */
class Keys(private val context: Context) {
    private val store = KeyStore.getInstance(STORE).apply { load(null) }
    private val names = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    /** What came of it: the signature and the key it belongs to, both as letters, or why there is none. */
    sealed interface Signed {
        class By(val sign: String, val key: String) : Signed

        class Not(val why: Refused) : Signed
    }

    /** Signs, and makes the new key first when it is to pair. */
    fun sign(how: Proof, bytes: ByteArray): Signed {
        if (isLocked()) return Signed.Not(Refused.PHONE_IS_LOCKED)
        val name = if (how.isNewKey) other() else own()
        return try {
            if (how == Proof.PAIR) make(name)
            val key = store.getKey(name, null) as? PrivateKey ?: return Signed.Not(Refused.KEY_IS_GONE)
            val sign = Signature.getInstance("SHA256withECDSA").run {
                initSign(key)
                update(bytes)
                sign()
            }
            Signed.By(Letters64.written(sign), Letters64.written(publicKey(name)))
        } catch (fault: GeneralSecurityException) {
            not(fault)
        } catch (fault: ProviderException) {
            not(fault)
        }
    }

    private fun not(fault: Exception): Signed {
        Log.w(TAG, "no signature: ${fault.javaClass.simpleName}")
        return Signed.Not(if (isLocked()) Refused.PHONE_IS_LOCKED else Refused.KEY_IS_GONE)
    }

    private fun isLocked() = context.getSystemService(KeyguardManager::class.java).isDeviceLocked

    /** The Mac knows the new key: from now on it is the key, and the old one goes. */
    fun takeNew() {
        val old = own()
        names.edit().putString(OWN, other()).apply()
        delete(old)
    }

    /** The new key is of no use. The old one stays. */
    fun dropNew() = delete(other())

    private fun own() = names.getString(OWN, null) ?: NAMES[0]

    private fun other() = NAMES.first { it != own() }

    private fun delete(name: String) {
        try {
            store.deleteEntry(name)
        } catch (fault: GeneralSecurityException) {
            Log.w(TAG, "a key is left that is of no use: ${fault.javaClass.simpleName}")
        }
    }

    private fun make(name: String) {
        val hasBox = context.packageManager.hasSystemFeature(PackageManager.FEATURE_STRONGBOX_KEYSTORE)
        try {
            make(name, hasBox)
        } catch (_: StrongBoxUnavailableException) {
            make(name, false)
        }
    }

    private fun make(name: String, inBox: Boolean) {
        val about = KeyGenParameterSpec.Builder(name, KeyProperties.PURPOSE_SIGN)
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            .setDigests(KeyProperties.DIGEST_SHA256)
            .setIsStrongBoxBacked(inBox)
        // Before Android 15 this has faults, unlocking with the face among them: there `isLocked` stands alone.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM) about.setUnlockedDeviceRequired(true)
        KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, STORE).run {
            initialize(about.build())
            generateKeyPair()
        }
    }

    /** The point of the public key: a mark, and two numbers of 32 bytes. */
    private fun publicKey(name: String): ByteArray {
        val point = (store.getCertificate(name).publicKey as ECPublicKey).w
        return byteArrayOf(WHOLE) + number(point.affineX) + number(point.affineY)
    }

    private fun number(value: BigInteger): ByteArray {
        val bytes = value.toByteArray().takeLast(NUMBER)
        return ByteArray(NUMBER - bytes.size) + bytes
    }

    private companion object {
        const val TAG = "draken"
        const val STORE = "AndroidKeyStore"
        const val FILE = "keys"
        const val OWN = "own"
        val NAMES = listOf("draken", "draken_2")
        const val WHOLE: Byte = 4
        const val NUMBER = 32
    }
}
