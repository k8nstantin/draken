package local.draken.phone

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.ImageFormat
import android.graphics.Matrix
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraAccessException
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.params.OutputConfiguration
import android.hardware.camera2.params.SessionConfiguration
import android.media.ImageReader
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.util.Size
import android.view.Surface
import android.view.TextureView
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.ReaderException
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import kotlin.math.abs
import kotlin.math.max

/** The camera on [view], and the letters of each QR code that it sees, on the main thread. */
class Scan(private val context: Context, private val view: TextureView, private val found: (String) -> Unit) {
    private var thread: HandlerThread? = null
    private var camera: CameraDevice? = null
    private var pictures: ImageReader? = null

    /** Which run this is: what comes from the one before is passed over. */
    private var run = 0

    fun start() {
        if (thread != null) return
        run++
        thread = HandlerThread("draken looks").apply { start() }
        if (view.isAvailable) open() else view.surfaceTextureListener = Waits()
    }

    fun stop() {
        run++
        view.surfaceTextureListener = null
        camera?.close()
        pictures?.close()
        thread?.quitSafely()
        camera = null
        pictures = null
        thread = null
    }

    private inner class Waits : TextureView.SurfaceTextureListener {
        override fun onSurfaceTextureAvailable(texture: SurfaceTexture, width: Int, height: Int) = open()
        override fun onSurfaceTextureSizeChanged(texture: SurfaceTexture, width: Int, height: Int) = Unit
        override fun onSurfaceTextureDestroyed(texture: SurfaceTexture) = true
        override fun onSurfaceTextureUpdated(texture: SurfaceTexture) = Unit
    }

    @SuppressLint("MissingPermission") // MainActivity asks for it, and starts this only with it.
    private fun open() {
        val manager = context.getSystemService(CameraManager::class.java)
        val mine = run
        try {
            val id = manager.cameraIdList.firstOrNull { facesBack(manager, it) } ?: manager.cameraIdList.first()
            val size = sizeOf(manager, id)
            val opened = object : CameraDevice.StateCallback() {
                override fun onOpened(device: CameraDevice) {
                    if (mine == run) look(device, size) else device.close()
                }

                override fun onDisconnected(device: CameraDevice) = device.close()

                override fun onError(device: CameraDevice, code: Int) {
                    Log.w(TAG, "the camera ended: $code")
                    device.close()
                }
            }
            manager.openCamera(id, context.mainExecutor, opened)
        } catch (fault: CameraAccessException) {
            Log.w(TAG, "no camera: ${fault.reason}")
        }
    }

    private fun facesBack(manager: CameraManager, id: String) =
        manager.getCameraCharacteristics(id)[CameraCharacteristics.LENS_FACING] == CameraCharacteristics.LENS_FACING_BACK

    /** The size nearest to 1280 by 720: a code on a screen is read well, and quickly. */
    private fun sizeOf(manager: CameraManager, id: String): Size {
        val sizes = manager.getCameraCharacteristics(id)[CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP]
            ?.getOutputSizes(ImageFormat.YUV_420_888).orEmpty()
        return sizes.minByOrNull { abs(it.width - WANTED.width) + abs(it.height - WANTED.height) } ?: WANTED
    }

    private fun look(device: CameraDevice, size: Size) {
        val texture = view.surfaceTexture ?: return device.close()
        camera = device
        texture.setDefaultBufferSize(size.width, size.height)
        fill(size)
        val shown = Surface(texture)
        val read = ImageReader.newInstance(size.width, size.height, ImageFormat.YUV_420_888, 2)
        pictures = read
        val mine = run
        read.setOnImageAvailableListener({ read(it, mine) }, Handler(thread?.looper ?: return))
        val configured = object : CameraCaptureSession.StateCallback() {
            override fun onConfigured(session: CameraCaptureSession) {
                if (mine != run) return
                val request = device.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW).apply {
                    addTarget(shown)
                    addTarget(read.surface)
                    set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE)
                }
                session.setRepeatingRequest(request.build(), null, null)
            }

            override fun onConfigureFailed(session: CameraCaptureSession) {
                Log.w(TAG, "the camera cannot show this size")
            }
        }
        val outputs = listOf(OutputConfiguration(shown), OutputConfiguration(read.surface))
        val about = SessionConfiguration(SessionConfiguration.SESSION_REGULAR, outputs, context.mainExecutor, configured)
        try {
            device.createCaptureSession(about)
        } catch (fault: CameraAccessException) {
            Log.w(TAG, "no camera: ${fault.reason}")
        }
    }

    /** The picture fills the view without being stretched: its long side is that of the sensor, which lies across. */
    private fun fill(size: Size) {
        val (wide, high) = view.width.toFloat() to view.height.toFloat()
        val turned = view.display?.rotation ?: Surface.ROTATION_0
        val (across, down) = size.height.toFloat() to size.width.toFloat()
        val by = max(wide / across, high / down)
        view.setTransform(Matrix().apply {
            setScale(across * by / wide, down * by / high, wide / 2, high / 2)
            if (turned != Surface.ROTATION_0) postRotate(-RIGHT_ANGLE * turned, wide / 2, high / 2)
        })
    }

    /** On the thread of the camera. */
    private fun read(from: ImageReader, mine: Int) {
        val letters = from.acquireLatestImage()?.use { picture ->
            val light = picture.planes[0]
            val bytes = ByteArray(light.buffer.remaining()).also { light.buffer.get(it) }
            val (wide, high) = picture.width to picture.height
            // The last row may be shorter than the others: it is left out then.
            val rows = minOf(high, bytes.size / light.rowStride)
            val source = PlanarYUVLuminanceSource(bytes, light.rowStride, rows, 0, 0, wide, rows, false)
            try {
                QRCodeReader().decode(BinaryBitmap(HybridBinarizer(source)), HINTS).text
            } catch (_: ReaderException) {
                null
            }
        } ?: return
        context.mainExecutor.execute { if (mine == run) found(letters) }
    }

    private companion object {
        const val TAG = "draken"
        const val RIGHT_ANGLE = 90f
        val WANTED = Size(1280, 720)
        val HINTS = mapOf(DecodeHintType.TRY_HARDER to true)
    }
}
