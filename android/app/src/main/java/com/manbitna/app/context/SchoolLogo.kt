package com.manbitna.app.context

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import android.graphics.BitmapFactory
import android.util.Base64
import android.webkit.WebView
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.SchoolIdentity
import com.manbitna.app.ui.components.MbMark
import com.manbitna.app.ui.components.MbMarkKind
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@Composable
internal fun SchoolLogo(api: KtorManbitnaApi, school: SchoolIdentity) {
    // No logo (or not loaded yet): the school mark, as the iPhone app and the school header fall back to.
    val path = school.logoUrl?.takeIf { it.startsWith("/logos/${school.schoolId}-") } ?: return MbMark(kind = MbMarkKind.School, size = 36.dp)
    // Kept with the page (028 FR-036): the band does not fall back to the mark each time the home shows again.
    var bytes by rememberKept("logo", path) { mutableStateOf<Pair<String, ByteArray>?>(null) }
    LoadEffect("logo", path) {
        try {
            bytes = api.schoolLogo(path)?.takeIf { it.size <= 512 * 1024 }?.let { path to it }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            markFailed()
        }
    }
    val content = bytes?.takeIf { it.first == path }?.second ?: return MbMark(kind = MbMarkKind.School, size = 36.dp)
    if (path.endsWith(".svg")) {
        // School SVGs are validated by the server. Render as an isolated image with external
        // loads, JavaScript and file access disabled.
        val encoded = Base64.encodeToString(content, Base64.NO_WRAP)
        AndroidView(
            modifier = Modifier.size(36.dp),
            factory = { context ->
                WebView(context).apply {
                    settings.blockNetworkLoads = true
                    settings.allowFileAccess = false
                    settings.allowContentAccess = false
                    settings.javaScriptEnabled = false
                    isFocusable = false
                    importantForAccessibility = WebView.IMPORTANT_FOR_ACCESSIBILITY_NO
                    setBackgroundColor(android.graphics.Color.TRANSPARENT)
                }
            },
            update = { view ->
                if (view.tag != path) {
                    view.tag = path
                    val html = """<meta name="viewport" content="width=device-width, initial-scale=1"><img src="data:image/svg+xml;base64,$encoded" style="position:fixed;inset:0;width:100%;height:100%;object-fit:contain">"""
                    view.loadData(Base64.encodeToString(html.encodeToByteArray(), Base64.NO_WRAP), "text/html", "base64")
                }
            },
            onRelease = WebView::destroy,
        )
    } else {
        var bitmap by rememberKept("logo-bitmap", content) { mutableStateOf<android.graphics.Bitmap?>(null) }
        if (bitmap == null) LaunchedEffect(content) {
            bitmap = withContext(Dispatchers.Default) {
                val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeByteArray(content, 0, content.size, options)
                val size = maxOf(options.outWidth, options.outHeight)
                options.inSampleSize = (size / 144).coerceAtLeast(1)
                options.inJustDecodeBounds = false
                BitmapFactory.decodeByteArray(content, 0, content.size, options)
            }
        }
        bitmap?.let { Image(it.asImageBitmap(), contentDescription = null, modifier = Modifier.size(36.dp)) }
    }
}
