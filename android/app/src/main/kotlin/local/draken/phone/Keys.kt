package local.draken.phone

import android.app.Activity
import android.content.pm.PackageManager
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.hardware.biometrics.BiometricPrompt
import android.os.CancellationSignal
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.security.keystore.StrongBoxUnavailableException
import android.util.Log
import java.math.BigInteger
import java.security.GeneralSecurityException
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.Signature
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec

/**
 * The key of this phone. It is made in the secure hardware and never leaves it, signs only after a finger for each
 * signature, and is lost when another finger is added to the phone.
 */
class Keys(private val activity: Activity) {
    private val store = KeyStore.getInstance(STORE).apply { load(null) }
    private var asked: CancellationSignal? = null

    fun hasFinger(): Boolean =
        activity.getSystemService(BiometricManager::class.java).canAuthenticate(BIOMETRIC_STRONG) ==
            BiometricManager.BIOMETRIC_SUCCESS

    /** Asks for the finger, and gives the signature and the key it belongs to, both as letters. */
    fun sign(what: Act.Sign, signed: (String, String) -> Unit, refused: (Refused) -> Unit) {
        cancel()
        val opened = try {
            if (what.purpose == Purpose.PAIR) make()
            open()
        } catch (_: KeyPermanentlyInvalidatedException) {
            null
        } catch (fault: GeneralSecurityException) {
            Log.w(TAG, "the key cannot be used: ${fault.javaClass.simpleName}")
            null
        }
        if (opened == null) return refused(Refused.KEY_IS_GONE)
        val cancel = CancellationSignal()
        asked = cancel
        val run = activity.mainExecutor
        val answer = object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                val key = result.cryptoObject?.signature ?: return refused(Refused.NOT_GIVEN)
                val sign = try {
                    key.update(what.bytes)
                    key.sign()
                } catch (fault: GeneralSecurityException) {
                    Log.w(TAG, "no signature: ${fault.javaClass.simpleName}")
                    return refused(Refused.NOT_GIVEN)
                }
                signed(Letters64.written(sign), Letters64.written(publicKey()))
            }

            override fun onAuthenticationError(code: Int, why: CharSequence?) {
                // One that was cancelled from here has been answered for already.
                if (!cancel.isCanceled) refused(Refused.NOT_GIVEN)
            }
        }
        BiometricPrompt.Builder(activity)
            .setTitle(activity.getString(R.string.finger))
            .setAllowedAuthenticators(BIOMETRIC_STRONG)
            .setConfirmationRequired(false)
            .setNegativeButton(activity.getString(R.string.cancel), run) { _, _ -> refused(Refused.NOT_GIVEN) }
            .build()
            .authenticate(BiometricPrompt.CryptoObject(opened), cancel, run, answer)
    }

    /** Takes the question for the finger away. */
    fun cancel() {
        asked?.cancel()
        asked = null
    }

    private fun open(): Signature {
        val key = store.getKey(NAME, null) as? PrivateKey ?: throw GeneralSecurityException("no key")
        return Signature.getInstance("SHA256withECDSA").apply { initSign(key) }
    }

    private fun make() {
        val hasBox = activity.packageManager.hasSystemFeature(PackageManager.FEATURE_STRONGBOX_KEYSTORE)
        try {
            make(hasBox)
        } catch (_: StrongBoxUnavailableException) {
            make(false)
        }
    }

    private fun make(inBox: Boolean) {
        val about = KeyGenParameterSpec.Builder(NAME, KeyProperties.PURPOSE_SIGN)
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            .setDigests(KeyProperties.DIGEST_SHA256)
            .setUserAuthenticationRequired(true)
            .setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG)
            .setInvalidatedByBiometricEnrollment(true)
            .setIsStrongBoxBacked(inBox)
            .build()
        KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, STORE).run {
            initialize(about)
            generateKeyPair()
        }
    }

    /** The point of the public key: a mark, and two numbers of 32 bytes. */
    private fun publicKey(): ByteArray {
        val point = (store.getCertificate(NAME).publicKey as ECPublicKey).w
        return byteArrayOf(WHOLE) + number(point.affineX) + number(point.affineY)
    }

    private fun number(value: BigInteger): ByteArray {
        val bytes = value.toByteArray().takeLast(NUMBER)
        return ByteArray(NUMBER - bytes.size) + bytes
    }

    private companion object {
        const val TAG = "draken"
        const val STORE = "AndroidKeyStore"
        const val NAME = "draken"
        const val WHOLE: Byte = 4
        const val NUMBER = 32
    }
}
