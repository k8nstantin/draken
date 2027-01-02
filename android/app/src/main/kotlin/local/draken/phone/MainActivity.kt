package local.draken.phone

import android.Manifest.permission.CAMERA
import android.Manifest.permission.RECORD_AUDIO
import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.content.res.Configuration
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.TextureView
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
import android.webkit.WebView
import android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT
import android.widget.FrameLayout
import java.util.concurrent.Executors
import kotlin.random.Random

/** The app: its page, the camera behind it, and what the course wants done. Everything here is on the main thread. */
class MainActivity : Activity() {
    private lateinit var web: WebView
    private lateinit var picture: TextureView
    private lateinit var bridge: Bridge
    private lateinit var scan: Scan
    private lateinit var keys: Keys
    private lateinit var finger: Finger
    private lateinit var course: Course
    private lateinit var ear: Ear
    private val post = Post(::send)
    private val later = Handler(Looper.getMainLooper())

    /** Making a key and signing with it may take a while. */
    private val signs = Executors.newSingleThreadExecutor { Thread(it, "draken signs") }
    private var link: Link? = null
    private var isShown = false
    private var isReady = false

    private var hasKeyboard = false

    /** Whether the phone was held in landscape when the keyboard came. */
    private var wasWide = false

    /** In a terminal, and not on the drum. */
    private var isInside = false

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        web = WebView(this)
        picture = TextureView(this).apply { visibility = View.GONE }
        val room = FrameLayout(this)
        room.addView(picture)
        room.addView(web)
        room.setOnApplyWindowInsetsListener { view, insets ->
            val kinds = WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime()
            insets.getInsets(kinds).run { view.setPadding(left, top, right, bottom) }
            keyboard(insets.isVisible(WindowInsets.Type.ime()))
            WindowInsets.CONSUMED
        }
        setContentView(room)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            setRecentsScreenshotEnabled(false)
            onBackInvokedDispatcher.registerOnBackInvokedCallback(PRIORITY_DEFAULT, ::back)
        }
        keys = Keys(this)
        finger = Finger(this)
        // Android gives a state back when it has ended the app by itself, and none after the app was closed.
        val isOpen = state?.getBoolean(OPEN) == true
        course = Course(kept(), Build.MODEL.take(NAME), Waits(Random::nextDouble), isOpen)
        scan = Scan(this, picture) { letters -> Scanned.read(letters)?.let { carryOut(course.scanned(it)) } }
        ear = Ear(this) { bridge.hears(it) }
        bridge = Bridge(web, post, ::said, ::recreate)
        bridge.open()
        // One that was turned or made anew has had its link already.
        if (state == null) opened(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        opened(intent)
    }

    /**
     * Android leaves the line of the page chosen when its keyboard goes: the page is told, and leaves it. A phone that
     * is turned over has none for a moment, and that does not count.
     */
    private fun keyboard(isThere: Boolean) {
        if (hasKeyboard && !isThere) web.postDelayed(::keyboardWent, GONE_MILLIS)
        if (isThere && !hasKeyboard) wasWide = isWide()
        hasKeyboard = isThere
    }

    private fun keyboardWent() {
        if (wasWide == isWide()) noKeyboard() else web.postDelayed(::noKeyboard, TURNED_MILLIS)
    }

    private fun noKeyboard() {
        if (!hasKeyboard) bridge.noKeyboard()
    }

    private fun isWide() = resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE

    /** A page or another app opened this one, maybe with the letters of a code. */
    private fun opened(intent: Intent) {
        // Taken from the recent apps it has the link of the last time, and that code is used.
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        val letters = intent.takeIf { it.action == Intent.ACTION_VIEW }?.dataString ?: return
        // The scheme has the number of the app after the name, and Android has compared it.
        val acts = Scanned.read("draken:" + letters.substringAfter(':'))?.let(course::opened) ?: return
        if (isReady) carryOut(acts)
    }

    override fun onSaveInstanceState(state: Bundle) {
        super.onSaveInstanceState(state)
        state.putBoolean(OPEN, course.isOpen)
    }

    override fun onStart() {
        super.onStart()
        isShown = true
        begin()
    }

    override fun onStop() {
        isShown = false
        ear.forget()
        post.hurry()
        if (isReady) carryOut(course.hidden())
        scan.stop()
        super.onStop()
    }

    override fun onDestroy() {
        ear.forget()
        (web.parent as ViewGroup).removeView(web)
        web.destroy()
        signs.shutdown()
        super.onDestroy()
    }

    /** Both the page and the app are there. */
    private fun begin() {
        if (isShown && isReady) carryOut(course.shown(finger.isThere()))
    }

    private fun said(word: String) {
        when (word) {
            "ready" -> {
                isReady = true
                has()
                begin()
            }
            "listen" -> listen(false)
            "listen free" -> listen(true)
            "free" -> ear.free()
            "hush" -> ear.hush()
            "forget" -> ear.forget()
            "inside" -> isInside = true
            "outside" -> isInside = false
            "again" -> carryOut(course.again())
            "scan" -> carryOut(course.scanAgain())
            "connect" -> carryOut(course.connect())
            "leave" -> carryOut(course.leave())
            else -> word.removePrefix("letters ").toIntOrNull()?.let(::keepLetters)
        }
    }

    /** A message of the page to the Mac. One that cannot go is given back, so that no words are lost. */
    private fun send(message: String) {
        val to = link.takeIf { course.stage == Stage.IN }
        if (to != null) to.send(Says.page(message)) else bridge.unsent(message)
    }

    private fun has() {
        val from = getSharedPreferences(FILE, Context.MODE_PRIVATE)
        val mayHear = checkSelfPermission(RECORD_AUDIO) == PERMISSION_GRANTED || !from.getBoolean("deaf", false)
        bridge.has(ear.isThere() && mayHear, from.getInt("letters", LETTERS))
    }

    private fun listen(isFree: Boolean) {
        if (checkSelfPermission(RECORD_AUDIO) == PERMISSION_GRANTED) return ear.begin(isFree)
        bridge.asks()
        requestPermissions(arrayOf(RECORD_AUDIO), ASKS_MICROPHONE)
    }

    /** The gesture back: from a terminal to the drum, and from there the app goes behind. It is not closed by it. */
    private fun back() {
        if (isInside) bridge.back() else moveTaskToBack(true)
    }

    @SuppressLint("GestureBackNavigation") // From Android 13 on the callback of onCreate is called in its place.
    @Deprecated("Android 13 has another way, which is used there")
    override fun onBackPressed() = back()

    private fun carryOut(acts: List<Act>) {
        for (act in acts) carryOut(act)
    }

    private fun carryOut(act: Act) {
        when (act) {
            is Act.Show -> show(act.stage)
            is Act.Connect -> {
                later.postDelayed({ connect(act) }, act.afterMillis)
            }
            is Act.Hang -> hang()
            is Act.AskFinger -> finger.ask { isGiven -> carryOut(course.finger(isGiven)) }
            is Act.Sign -> sign(act)
            is Act.Send -> link?.send(act.bytes)
            is Act.SayAlive -> link?.sayAlive(act.everyMillis)
            is Act.Keep -> {
                keep(act.mac)
                if (act.isNewKey) signs.execute(keys::takeNew)
            }
            is Act.DropNewKey -> signs.execute(keys::dropNew)
        }
    }

    /** Signs for the connection that is there now. When that is gone meanwhile, so is the use of the signature. */
    private fun sign(act: Act.Sign) {
        val by = link
        signs.execute {
            val signed = keys.sign(act.how, act.bytes)
            runOnUiThread {
                if (by != null && link === by) {
                    carryOut(
                        when (signed) {
                            is Keys.Signed.By -> course.signed(signed.sign, signed.key)
                            is Keys.Signed.Not -> course.notSigned(signed.why)
                        },
                    )
                }
            }
        }
    }

    private fun hang() {
        later.removeCallbacksAndMessages(null)
        finger.cancel()
        link?.finish()
        link = null
    }

    private fun connect(to: Act.Connect) {
        lateinit var next: Link
        next = Link(
            to.mac,
            to.host,
            { heard -> runOnUiThread { if (link === next) heard(heard) } },
            { runOnUiThread { if (link === next) lost() } },
        )
        link?.close()
        link = next
        next.start()
    }

    private fun lost() {
        link = null
        carryOut(course.lost())
    }

    private fun heard(heard: Heard) {
        when (heard) {
            is Heard.Hello -> carryOut(course.greeted(heard))
            is Heard.In -> carryOut(course.isIn(heard))
            is Heard.No -> carryOut(course.refused())
            is Heard.News -> if (course.stage == Stage.IN) bridge.hear(heard.json)
            is Heard.Alive -> Unit
        }
    }

    private fun show(stage: Stage) {
        if (stage == Stage.SCAN && checkSelfPermission(CAMERA) != PERMISSION_GRANTED) {
            requestPermissions(arrayOf(CAMERA), ASKS_CAMERA)
        }
        val looks = stage == Stage.SCAN && checkSelfPermission(CAMERA) == PERMISSION_GRANTED
        picture.visibility = if (looks) View.VISIBLE else View.GONE
        if (looks) scan.start() else scan.stop()
        // With the drum or a terminal in sight the phone does not go dark by itself.
        if (stage == Stage.IN || stage == Stage.AWAY) {
            window.addFlags(FLAG_KEEP_SCREEN_ON)
        } else {
            window.clearFlags(FLAG_KEEP_SCREEN_ON)
        }
        bridge.show(stage, course.asked, course.replaces)
    }

    override fun onRequestPermissionsResult(asked: Int, rights: Array<out String>, given: IntArray) {
        super.onRequestPermissionsResult(asked, rights, given)
        // Without an answer the question was taken away, and is asked again at the next touch.
        val isGiven = given.firstOrNull()?.let { it == PERMISSION_GRANTED }
        if (asked == ASKS_CAMERA && course.stage == Stage.SCAN) {
            if (isGiven == true) show(Stage.SCAN) else carryOut(course.mayNotLook())
        }
        if (asked == ASKS_MICROPHONE && isGiven != null) {
            getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putBoolean("deaf", !isGiven).apply()
            has()
        }
    }

    private fun keepLetters(size: Int) {
        getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putInt("letters", size).apply()
    }

    /** Where the Mac is, from the last pairing. Nothing of it is secret. */
    private fun kept(): Mac? {
        val from = getSharedPreferences(FILE, Context.MODE_PRIVATE)
        val seal = Letters64.read(from.getString("seal", null).orEmpty(), SEAL) ?: return null
        val address = from.getString("address", null) ?: return null
        val name = from.getString("name", null) ?: return null
        return Mac(address, from.getInt("port", 0), name, seal)
    }

    private fun keep(mac: Mac) {
        getSharedPreferences(FILE, Context.MODE_PRIVATE).edit()
            .putString("address", mac.address)
            .putInt("port", mac.port)
            .putString("name", mac.name)
            .putString("seal", Letters64.written(mac.seal))
            .apply()
    }

    private companion object {
        const val FILE = "mac"
        const val OPEN = "open"
        const val SEAL = 32
        const val NAME = 40
        const val ASKS_CAMERA = 1
        const val ASKS_MICROPHONE = 2

        /** After this it is seen whether the keyboard went because the phone is turned over. */
        const val GONE_MILLIS = 400L

        /** By then it is there again on a phone that was turned over. */
        const val TURNED_MILLIS = 1_500L

        /** The size of the letters in a terminal, until the operator has chosen another. */
        const val LETTERS = 14
    }
}
