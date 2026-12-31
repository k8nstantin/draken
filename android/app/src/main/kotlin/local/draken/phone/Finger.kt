package local.draken.phone

import android.app.Activity
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.hardware.biometrics.BiometricPrompt
import android.os.CancellationSignal

/** The question for the finger, once after the app was closed. It is the app that asks, and not the key. */
class Finger(private val activity: Activity) {
    private var asked: CancellationSignal? = null

    /** Whether the phone has one to ask for. */
    fun isThere(): Boolean =
        activity.getSystemService(BiometricManager::class.java).canAuthenticate(BIOMETRIC_STRONG) ==
            BiometricManager.BIOMETRIC_SUCCESS

    /** Asks, and says whether it was given. */
    fun ask(given: (Boolean) -> Unit) {
        cancel()
        val cancel = CancellationSignal()
        asked = cancel
        val run = activity.mainExecutor
        val answer = object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) = given(true)

            override fun onAuthenticationError(code: Int, why: CharSequence?) {
                // One that was cancelled from here has been answered for already.
                if (!cancel.isCanceled) given(false)
            }
        }
        BiometricPrompt.Builder(activity)
            .setTitle(activity.getString(R.string.finger))
            .setAllowedAuthenticators(BIOMETRIC_STRONG)
            .setConfirmationRequired(false)
            .setNegativeButton(activity.getString(R.string.cancel), run) { _, _ -> given(false) }
            .build()
            .authenticate(cancel, run, answer)
    }

    /** Takes the question away. */
    fun cancel() {
        asked?.cancel()
        asked = null
    }
}
