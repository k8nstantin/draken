package local.draken.phone

import android.Manifest.permission.CAMERA
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.TextureView
import android.view.View
import android.view.WindowInsets
import android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
import android.webkit.WebView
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
    private val later = Handler(Looper.getMainLooper())

    /** Making a key and signing with it may take a while. */
    private val signs = Executors.newSingleThreadExecutor { Thread(it, "draken signs") }
    private var link: Link? = null
    private var isShown = false
    private var isReady = false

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
            WindowInsets.CONSUMED
        }
        setContentView(room)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) setRecentsScreenshotEnabled(false)
        keys = Keys(this)
        finger = Finger(this)
        // Android gives a state back when it has ended the app by itself, and none after the app was closed.
        val isOpen = state?.getBoolean(OPEN) == true
        course = Course(kept(), Build.MODEL.take(NAME), Waits(Random::nextDouble), isOpen)
        scan = Scan(this, picture) { letters -> Scanned.read(letters)?.let { carryOut(course.scanned(it)) } }
        bridge = Bridge(web, ::said, ::recreate)
        bridge.open()
        // One that was turned or made anew has had its link already.
        if (state == null) opened(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        opened(intent)
    }

    /** A page or another app opened this one, maybe with the letters of a code. */
    private fun opened(intent: Intent) {
        // Taken from the recent apps it has the link of the last time, and that code is used.
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        val letters = intent.takeIf { it.action == Intent.ACTION_VIEW }?.dataString ?: return
        val acts = Scanned.read(letters)?.let(course::opened) ?: return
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
        if (isReady) carryOut(course.hidden())
        scan.stop()
        super.onStop()
    }

    override fun onDestroy() {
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
                begin()
            }
            "again" -> carryOut(course.again())
            "scan" -> carryOut(course.scanAgain())
            "connect" -> carryOut(course.connect())
            "leave" -> carryOut(course.leave())
        }
    }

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
        link?.close()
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
            is Heard.Drum -> if (course.stage == Stage.IN) bridge.drum(heard.json)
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
        if (asked != ASKS_CAMERA || course.stage != Stage.SCAN) return
        if (given.firstOrNull() == PERMISSION_GRANTED) show(Stage.SCAN) else carryOut(course.mayNotLook())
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
    }
}
