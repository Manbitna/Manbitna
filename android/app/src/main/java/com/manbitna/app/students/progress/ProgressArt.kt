package com.manbitna.app.students.progress

import android.annotation.SuppressLint
import android.graphics.Color as AndroidColor
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.view.View
import android.view.ViewGroup
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import com.manbitna.app.api.ProgressMap
import com.manbitna.app.ui.theme.LocalMbReducedMotion
import com.manbitna.app.ui.theme.LocalMbSpacing
import org.json.JSONArray
import org.json.JSONObject
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import com.manbitna.app.BuildConfig
import com.manbitna.app.api.schoolApiRoot

/** The fixed palette of the progress artwork (static/css/progress-art.css), the same in both themes. */
internal object ProgressArt {
    val hero = Color(0xFF0D534A)
    val heroText = Color(0xFFFFFEFA)
    val heroSoft = Color(0xFFD2E7DB)
    val heroAccent = Color(0xFFFFDC95)
    val heroRule = Color(0x36FFFFFF)
    val avatar = Color(0xFFFFEDC5)
    val avatarText = Color(0xFF795622)
    val tip = Color(0xFFF9F2DE)
    val tipText = Color(0xFF684918)
    val medal = Color(0xFFFBEEC4)
    val medalText = Color(0xFF9A6B17)
    val folio = Color(0xFFC7A969)
    val folioFill = Color(0xFFFCF5E4)
    val ring = Color(0xFFEDCB83)

    /** The night behind the medallion. */
    fun deep(memorization: Boolean) = if (memorization) Color(0xFF052F2F) else Color(0xFF081D34)

    /** The selected hizb tab: deep green on the memorization map, navy on the repetition map. */
    fun accent(memorization: Boolean) = if (memorization) Color(0xFF0E584E) else Color(0xFF163F61)

    /** The footer and the strip's ground. */
    fun pale(memorization: Boolean) = if (memorization) Color(0xFFEBF4EC) else Color(0xFFEAF1F6)

    fun state(state: String): Color = when (state) {
        "learning" -> Color(0xFF91C7FA)
        "revision" -> Color(0xFFFFB365)
        "memorized" -> Color(0xFF5CDBC0)
        "mastered" -> Color(0xFFFFE395)
        "unassigned" -> Color(0xFF526C7C)
        "pending" -> Color(0xFFFFA58A)
        "partial" -> Color(0xFFF7BD63)
        "complete" -> Color(0xFF65E8C1)
        else -> Color(0xFF50726C)
    }
}

/** The half-juz a juz link of the artwork opens (its `hizb` query), or null for any other link. */
internal fun hizbOfLink(href: String?): Int? =
    href?.let { Regex("[?&]hizb=(\\d+)").find(it) }?.groupValues?.get(1)?.toIntOrNull()?.takeIf { it in 1..60 }

private const val MEASURE = "(function(){var e=document.querySelector('.progress-atlas')||document.body;return e.getBoundingClientRect().height})()"

/** The part of the map the artwork draws, for the art page's `mbArtUpdate` (art.html): no reload for a new hizb or period. */
internal fun artUpdateJson(map: ProgressMap): String = JSONObject()
    .put("juz", JSONArray(map.juz.map {
        JSONObject().put("number", it.number).put("label", it.label).put("name", it.name).put("selected", it.selected)
            .put("active", it.active).put("ticks", JSONArray(it.ticks))
    }))
    .put("ring", map.ring)
    .put("center", JSONObject().put("title", map.center.title).put("value", map.center.value).put("detail", map.center.detail))
    .put("legend", JSONArray(map.legend.map { JSONObject().put("state", it.state).put("glyph", it.glyph).put("label", it.label) }))
    .toString()

/**
 * One map's artwork page, kept for the screen's lifetime so a new hizb or period redraws in place instead of
 * loading the page again. [shown] is the html the page holds; [ready] turns true once it has drawn.
 */
internal class ArtPage {
    var web: WebView? = null
    var shown: String? = null
    var ready by mutableStateOf(false)
    var heightCss by mutableStateOf<Float?>(null)

    fun destroy() {
        web?.destroy()
        web = null
    }
}

/**
 * The map's night-sky medallion, drawn by the web's own markup and stylesheets (029 FR-031) on the school's address.
 * Until the page has drawn, a skeleton in the art's deep colour holds its place. The page never navigates: a tap is
 * looked up in the page and a juz link becomes [onSelect] of its hizb, and the touches stay with the screen's
 * scroll, so the page scrolls over the artwork.
 */
@SuppressLint("SetJavaScriptEnabled")
@Composable
internal fun ProgressArtView(page: ArtPage, map: ProgressMap, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    val density = LocalDensity.current
    val select by rememberUpdatedState(onSelect)
    var widthPx by remember { mutableStateOf(0) }
    val height = page.heightCss?.dp ?: with(density) { (widthPx * 1.12f).toDp() }
    val shown by animateFloatAsState(if (page.ready) 1f else 0f, tween(if (LocalMbReducedMotion.current) 0 else 250), label = "art")
    val html = map.artHtml
    val update = artUpdateJson(map)
    Box(modifier.fillMaxWidth().height(height).onSizeChanged { widthPx = it.width }) {
        AndroidView(
            factory = { context ->
                page.web?.also { (it.parent as? ViewGroup)?.removeView(it) } ?: WebView(context).apply {
                    setBackgroundColor(AndroidColor.TRANSPARENT)
                    // Drawn by the hardware path inside Compose, the page comes out wrong (the night narrower at the top,
                    // the sky's ridges past its corners below) though Chromium renders it right; drawn in software, the
                    // still artwork is exact.
                    setLayerType(View.LAYER_TYPE_SOFTWARE, null)
                    isVerticalScrollBarEnabled = false
                    isHorizontalScrollBarEnabled = false
                    overScrollMode = WebView.OVER_SCROLL_NEVER
                    // To measure the page, find the link under a tap and redraw in place (the page's mbArtUpdate).
                    settings.javaScriptEnabled = true
                    settings.setSupportZoom(false)
                    settings.builtInZoomControls = false
                    webViewClient = object : WebViewClient() {
                        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) = true

                        override fun onPageFinished(view: WebView, url: String?) {
                            view.evaluateJavascript(MEASURE) { h ->
                                h?.toFloatOrNull()?.takeIf { it > 0f }?.let { page.heightCss = it }
                                page.ready = true
                            }
                        }
                    }
                    page.web = this
                }
            },
            update = { view ->
                val load = {
                    page.shown = html
                    view.loadDataWithBaseURL(
                        schoolApiRoot(BuildConfig.API_BASE_URL) + "/", html, "text/html", "utf-8", null,
                    )
                }
                when {
                    page.shown == html -> Unit
                    page.shown == null || !page.ready -> load()
                    else -> {
                        page.shown = html
                        view.evaluateJavascript("window.mbArtUpdate&&mbArtUpdate($update)") { r -> if (r != "true") load() }
                    }
                }
            },
            modifier = Modifier.matchParentSize(),
        )
        if (shown < 1f) ArtSkeleton(map.memorization, Modifier.matchParentSize().graphicsLayer { alpha = 1f - shown })
        Box(
            Modifier.matchParentSize().pointerInput(Unit) {
                detectTapGestures { at ->
                    val x = at.x / density.density
                    val y = at.y / density.density
                    page.web?.evaluateJavascript(
                        "(function(){var e=document.elementFromPoint($x,$y);e=e&&e.closest('a');return e?e.getAttribute('href'):''})()",
                    ) { href -> hizbOfLink(href)?.let { select(it) } }
                }
            },
        )
    }
}

/** The artwork's place while it loads: its deep colour, a faint ring where the 30 juz go, a gentle pulse. */
@Composable
private fun ArtSkeleton(memorization: Boolean, modifier: Modifier) {
    val space = LocalMbSpacing.current
    val pulse = if (LocalMbReducedMotion.current) {
        0.5f
    } else {
        val a by rememberInfiniteTransition(label = "art-skeleton").animateFloat(
            0.3f, 0.7f, infiniteRepeatable(tween(1200, easing = LinearEasing), RepeatMode.Reverse), label = "art-pulse",
        )
        a
    }
    Canvas(modifier.clip(RoundedCornerShape(space.radiusPanel)).background(ProgressArt.deep(memorization))) {
        val r = size.width * 0.42f
        val c = Offset(size.width / 2, size.width * 0.5f)
        drawCircle(ProgressArt.ring.copy(alpha = 0.35f * pulse), r, c, style = Stroke(r * 0.2f))
        drawCircle(ProgressArt.ring.copy(alpha = 0.2f * pulse), r * 0.45f, c, style = Stroke(2.dp.toPx()))
    }
}
