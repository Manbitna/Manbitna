package com.manbitna.app.checkin

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.mlkit.vision.barcode.BarcodeScannerOptions
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.common.InputImage
import java.util.concurrent.Executors

/** Why the camera is not showing: the person said no, the phone has none, or it failed to start. */
enum class CameraProblem { Denied, Missing, Failed }

/**
 * A continuous QR scanner (028 FR-010): rear camera first, a switch to another camera when the phone has one,
 * permission asked on entry, nothing recorded. The camera is bound to the lifecycle, so it stops when the app
 * goes to the background; [active] false stops it too (a result is on screen or the grant was lost).
 * The same code is reported at most once every [REPEAT_MS] so a card held in the frame is one scan.
 */
@Composable
fun CameraPreview(
    active: Boolean,
    onCode: (String) -> Unit,
    onProblem: (CameraProblem?) -> Unit,
    modifier: Modifier = Modifier,
    useFront: Boolean = false,
    onCameras: (Boolean) -> Unit = {},
    retry: Int = 0,
) {
    val context = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current
    var granted by remember(retry) {
        mutableStateOf(ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED)
    }
    var asked by rememberSaveable(retry) { mutableStateOf(false) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        granted = it
        if (!it) onProblem(CameraProblem.Denied)
    }
    LaunchedEffect(retry, granted) {
        if (!granted && !asked) { asked = true; launcher.launch(Manifest.permission.CAMERA) }
        else if (!granted) onProblem(CameraProblem.Denied)
    }
    if (!granted) return
    val latest = rememberUpdatedState(onCode)
    val view = remember { PreviewView(context).apply { scaleType = PreviewView.ScaleType.FILL_CENTER } }
    val executor = remember { Executors.newSingleThreadExecutor() }
    val scanner = remember { BarcodeScanning.getClient(BarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).build()) }
    DisposableEffect(Unit) { onDispose { scanner.close(); executor.shutdown() } }
    DisposableEffect(active, useFront, lifecycle, granted) {
        val future = ProcessCameraProvider.getInstance(context)
        var provider: ProcessCameraProvider? = null
        future.addListener({
            val p = runCatching { future.get() }.getOrNull() ?: run { onProblem(CameraProblem.Failed); return@addListener }
            provider = p
            val rear = p.hasCamera(CameraSelector.DEFAULT_BACK_CAMERA)
            val front = p.hasCamera(CameraSelector.DEFAULT_FRONT_CAMERA)
            onCameras(rear && front)
            val selector = when {
                useFront && front -> CameraSelector.DEFAULT_FRONT_CAMERA
                rear -> CameraSelector.DEFAULT_BACK_CAMERA
                front -> CameraSelector.DEFAULT_FRONT_CAMERA
                else -> { onProblem(CameraProblem.Missing); return@addListener }
            }
            if (!active) { p.unbindAll(); return@addListener }
            var lastCode = ""
            var lastAt = 0L
            val analysis = ImageAnalysis.Builder().setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST).build().apply {
                setAnalyzer(executor) { proxy ->
                    val media = proxy.image
                    if (media == null) { proxy.close(); return@setAnalyzer }
                    scanner.process(InputImage.fromMediaImage(media, proxy.imageInfo.rotationDegrees))
                        .addOnSuccessListener { codes ->
                            val raw = codes.firstNotNullOfOrNull { it.rawValue }
                            val now = System.currentTimeMillis()
                            if (raw != null && (raw != lastCode || now - lastAt > REPEAT_MS)) {
                                lastCode = raw; lastAt = now
                                ContextCompat.getMainExecutor(context).execute { latest.value(raw) }
                            }
                        }
                        .addOnCompleteListener { proxy.close() }
                }
            }
            val preview = Preview.Builder().build().also { it.setSurfaceProvider(view.surfaceProvider) }
            runCatching {
                p.unbindAll()
                p.bindToLifecycle(lifecycle, selector, preview, analysis)
                onProblem(null)
            }.onFailure { onProblem(CameraProblem.Failed) }
        }, ContextCompat.getMainExecutor(context))
        onDispose { provider?.unbindAll() }
    }
    Box(modifier.fillMaxSize()) { AndroidView({ view }, Modifier.fillMaxSize()) }
}

internal const val REPEAT_MS = 3_000L
