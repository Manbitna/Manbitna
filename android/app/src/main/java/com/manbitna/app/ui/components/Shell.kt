package com.manbitna.app.ui.components

import com.manbitna.app.ui.LocalMbDigits
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.foundation.layout.offset
import androidx.compose.ui.res.stringResource
import android.app.Activity
import android.content.ContextWrapper
import android.view.Window
import androidx.annotation.DrawableRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.LocalOverscrollConfiguration
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.foundation.layout.windowInsetsTopHeight
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import java.util.WeakHashMap
import kotlin.math.ceil
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbStyle
import com.manbitna.app.ui.theme.LocalMbType

/** On-main text colour at reduced emphasis (header band overlines and meta). */
private const val BAND_MUTED_ALPHA = 0.84f

/** Translucent white fills on the main colour (band buttons, meta chips, switcher track). */
private const val BAND_FILL_ALPHA = 0.12f

/**
 * Header band · ترويسة (012 contracts/ui-screens.md): the school colour with the eight-point star
 * lattice tinted in the palette accent at the style's strength, faded toward the inline end (R3).
 * Draws behind the status bar; [content] sits below it.
 */
@Composable
fun MbHeaderBand(
    modifier: Modifier = Modifier,
    bottomPadding: Dp = LocalMbSpacing.current.s5,
    /** The hero card of a home (028): inset and rounded, below a page header. */
    card: Boolean = false,
    /** A bar with another band under it: its lattice rows end on its bottom edge, so the pattern runs on. */
    latticeFromBottom: Boolean = false,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(if (card) space.radiusCard else 0.dp)
    // A full-width band reaches under the status bar when nothing above has taken that inset: its icons turn light.
    var underStatusBar by remember { mutableStateOf(false) }
    LightStatusBarIcons(underStatusBar)
    Box(modifier = modifier.fillMaxWidth().clip(shape).background(colors.main)) {
        BandLattice(Modifier.matchParentSize(), fromBottom = latticeFromBottom)
        if (!card) Box(Modifier.windowInsetsTopHeight(WindowInsets.statusBars).onSizeChanged { underStatusBar = it.height > 0 })
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .then(if (card) Modifier else Modifier.windowInsetsPadding(WindowInsets.statusBars))
                .padding(start = space.s4, end = space.s4, top = if (card) space.s4 else space.s2, bottom = if (card) space.s4 else bottomPadding),
            content = content,
        )
    }
}

/** The band's lattice; with [fromBottom] its rows end on the bottom edge, so a strip above a band continues it. */
@Composable
private fun BandLattice(modifier: Modifier, fromBottom: Boolean = false) {
    val colors = LocalMbColors.current
    val alpha = LocalMbStyle.current.latticeAlpha(colors.isDark)
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val tile = rememberVectorPainter(ImageVector.vectorResource(R.drawable.lattice))
    val tint = ColorFilter.tint(colors.second)

    if (alpha > 0f) {
        Canvas(
            modifier
                .clipToBounds()
                .graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen),
        ) {
            val step = tile.intrinsicSize.width
            var y = if (fromBottom) size.height - ceil(size.height / step) * step else 0f
            while (y < size.height) {
                var x = 0f
                while (x < size.width) {
                    translate(x, y) { with(tile) { draw(tile.intrinsicSize, alpha = alpha, colorFilter = tint) } }
                    x += step
                }
                y += step
            }
            // Fade toward the inline end so text at the inline end stays on a calm ground.
            val fade = listOf(Color.Black, Color.Transparent)
            drawRect(
                brush = Brush.horizontalGradient(if (rtl) fade.reversed() else fade),
                blendMode = BlendMode.DstIn,
            )
        }
    }
}

/**
 * The header band's colour and lattice under the status bar, for a band at the top of a scrolling list: it stays
 * when the list scrolls, and its lattice continues the band's. It takes the status bar's height only where that
 * inset is not consumed above it (the demo bar's), and only then turns the status bar's icons light.
 */
@Composable
fun MbStatusBarBand(modifier: Modifier = Modifier) {
    var covers by remember { mutableStateOf(false) }
    LightStatusBarIcons(covers)
    Box(
        modifier
            .fillMaxWidth()
            .windowInsetsTopHeight(WindowInsets.statusBars)
            .onSizeChanged { covers = it.height > 0 }
            .background(LocalMbColors.current.main),
    ) {
        BandLattice(Modifier.matchParentSize(), fromBottom = true)
    }
}

/** 44 dp translucent icon button for the header band (back, account, alerts). */
@Composable
fun MbBandButton(
    @DrawableRes icon: Int,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    /** Unread items, shown on the button's corner when positive. */
    count: Int = 0,
) {
    val colors = LocalMbColors.current
    val digits = LocalMbDigits.current
    val label = if (count > 0) "$contentDescription · ${digits.format(count.toString())}" else contentDescription
    Box(modifier.size(48.dp)) {
        Box(
            Modifier
                .size(48.dp)
                .clip(RoundedCornerShape(14.dp))
                .background(colors.onMain.copy(alpha = BAND_FILL_ALPHA))
                .clickable(role = Role.Button, onClick = onClick)
                .semantics { this.contentDescription = label },
            contentAlignment = Alignment.Center,
        ) {
            Icon(painterResource(icon), contentDescription = null, tint = colors.onMain, modifier = Modifier.size(21.dp))
        }
        // Inverted: the usual `main` pill would disappear into the band.
        if (count > 0) {
            BasicText(
                digits.format(if (count > 99) "99+" else count.toString()),
                style = LocalMbType.current.caption.copy(color = colors.mainText, textAlign = TextAlign.Center),
                modifier = Modifier.align(Alignment.TopEnd).offset(x = 4.dp, y = (-4).dp)
                    .defaultMinSize(minWidth = 18.dp)
                    .clip(RoundedCornerShape(50))
                    .background(colors.raised)
                    .padding(horizontal = 5.dp),
            )
        }
    }
}

/**
 * The school row at the top of the office Home's app bar (028 M02, as the responsive web): logo, school name,
 * role and person, and a chevron. The whole row is one button that opens the account and school switch.
 */
@Composable
fun MbBandIdentity(
    schoolName: String,
    roleAndPerson: String,
    onClick: () -> Unit,
    logo: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    /** Spotlight, at the end of the row (044). */
    search: (() -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    // With the search button beside it, the name alone opens the switcher and there is no chevron (044).
    val switch = Modifier.clickable(role = Role.Button, onClick = onClick).semantics(mergeDescendants = true) {}
    Row(
        modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = space.touchTarget)
            .then(if (search == null) switch else Modifier),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        Box(
            Modifier.size(46.dp).clip(RoundedCornerShape(space.radiusControl)).background(colors.raised).padding(4.dp),
            contentAlignment = Alignment.Center,
        ) { logo() }
        Box(Modifier.weight(1f)) {
            Column(
                if (search == null) Modifier
                else Modifier.defaultMinSize(minHeight = space.touchTarget).then(switch),
                verticalArrangement = Arrangement.Center,
            ) {
                BasicText(schoolName, style = LocalMbType.current.bodyStrong.copy(color = colors.onMain))
                if (roleAndPerson.isNotEmpty()) MbBandMeta(roleAndPerson, maxLines = 1)
            }
        }
        if (search == null) {
            Icon(painterResource(R.drawable.ic_chevron_down), contentDescription = null, tint = colors.onMain, modifier = Modifier.size(18.dp))
        } else {
            val label = stringResource(R.string.spotlight_open)
            Box(
                Modifier.size(space.touchTarget).clickable(role = Role.Button, onClickLabel = label, onClick = search)
                    .semantics { contentDescription = label },
                contentAlignment = Alignment.Center,
            ) { Icon(painterResource(R.drawable.ic_search), contentDescription = null, tint = colors.onMain) }
        }
    }
}

/** Small translucent chip inside the band (room, time, pupil count). */
@Composable
fun MbBandChip(text: String, @DrawableRes icon: Int, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    Row(
        modifier = modifier
            .height(30.dp)
            .clip(RoundedCornerShape(LocalMbSpacing.current.radiusPill))
            .background(colors.onMain.copy(alpha = BAND_FILL_ALPHA))
            .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Icon(painterResource(icon), contentDescription = null, tint = colors.onMain, modifier = Modifier.size(15.dp))
        BasicText(text, style = type.small.copy(color = colors.onMain), maxLines = 1)
    }
}

/** Overline / meta text on the band. */
@Composable
fun MbBandMeta(text: String, modifier: Modifier = Modifier, maxLines: Int = 2) {
    val colors = LocalMbColors.current
    BasicText(
        text = text,
        modifier = modifier,
        style = LocalMbType.current.small.copy(color = colors.onMain.copy(alpha = BAND_MUTED_ALPHA)),
        maxLines = maxLines,
        overflow = TextOverflow.Ellipsis,
    )
}

/** Band title in the heading face. */
@Composable
fun MbBandTitle(text: String, modifier: Modifier = Modifier) {
    BasicText(
        text = text,
        modifier = modifier.semantics { heading() },
        style = LocalMbType.current.title.copy(color = LocalMbColors.current.onMain),
        maxLines = 2,
        overflow = TextOverflow.Ellipsis,
    )
}

/**
 * Focused task frame · مهمة مركّزة (FR-018): header band with back and title, no bottom bar, a
 * scrolling body and a sticky action bar kept in thumb reach.
 */
@Composable
fun MbTaskScaffold(
    title: String,
    onBack: () -> Unit,
    backLabel: String,
    actionBar: @Composable RowScope.() -> Unit,
    modifier: Modifier = Modifier,
    overline: String? = null,
    bandBottomPadding: Dp = LocalMbSpacing.current.s5,
    bandExtras: @Composable ColumnScope.() -> Unit = {},
    listState: LazyListState = rememberLazyListState(),
    /** Icon buttons at the end of the title's row. */
    bandActions: @Composable RowScope.() -> Unit = {},
    content: LazyListScope.() -> Unit,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        Box(Modifier.weight(1f).fillMaxWidth()) {
            MbNoStretch { LazyColumn(modifier = Modifier.fillMaxSize(), state = listState) {
                item(key = "band") {
                    MbHeaderBand(bottomPadding = bandBottomPadding) {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(top = space.s1),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(space.s3),
                        ) {
                            MbBandButton(icon = R.drawable.ic_arrow_left, contentDescription = backLabel, onClick = onBack)
                            Column(Modifier.weight(1f)) {
                                overline?.let { MbBandMeta(it) }
                                MbBandTitle(title)
                            }
                            bandActions()
                        }
                        bandExtras()
                    }
                }
                content()
            } }
            // Once the band has scrolled away, rows must not run under the status bar.
            MbStatusBarBand()
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .shadow(space.elevationRaised)
                .background(colors.surface)
                .navigationBarsPadding()
                .padding(horizontal = space.s4, vertical = space.s3),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s3),
            content = actionBar,
        )
    }
}

/**
 * A list that opens with a green band (028 FR-035): no stretch at its edges, so pulling or flinging past the top
 * never scales the band's text. The pull indicator is the only feedback, drawn on the green.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun MbNoStretch(content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalOverscrollConfiguration provides null, content = content)
}

/** Lets a card overlap the band above it by [overlap] (progress card, today card). */
fun Modifier.pullUp(overlap: Dp): Modifier = layout { measurable, constraints ->
    val placeable = measurable.measure(constraints)
    val shift = overlap.roundToPx()
    layout(placeable.width, (placeable.height - shift).coerceAtLeast(0)) { placeable.place(0, -shift) }
}

/** Waha card: raised surface, style card radius, soft shadow. */
@Composable
fun Modifier.mbCard(): Modifier {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(space.radiusCard)
    return this
        .shadow(space.elevationCard, shape, clip = false, ambientColor = colors.fg, spotColor = colors.fg)
        .clip(shape)
        .background(colors.raised)
}

/** The bands under the status bar now, per window: one page's band may leave after the next one's arrived. */
private val bandsUnderStatusBar = WeakHashMap<Window, Int>()

/** While [active], the status bar's icons are light, for green drawn under it; with no band left they follow the theme. */
@Composable
private fun LightStatusBarIcons(active: Boolean) {
    val view = LocalView.current
    val dark = LocalMbColors.current.isDark
    if (active && !view.isInEditMode) {
        DisposableEffect(view, dark) {
            val window = generateSequence(view.context) { (it as? ContextWrapper)?.baseContext }
                .filterIsInstance<Activity>().firstOrNull()?.window
            val bars = window?.let { WindowCompat.getInsetsController(it, view) }
            if (window != null) bandsUnderStatusBar.merge(window, 1, Int::plus)
            bars?.isAppearanceLightStatusBars = false
            onDispose {
                if (window != null && bandsUnderStatusBar.merge(window, -1, Int::plus) == 0) bars?.isAppearanceLightStatusBars = !dark
            }
        }
    }
}
