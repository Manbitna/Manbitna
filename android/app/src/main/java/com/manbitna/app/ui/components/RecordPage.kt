package com.manbitna.app.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

/**
 * A person's record (048 FR-001–FR-003): the green header band with the portrait between back and the
 * record's actions, then the tabs and the content, all one scroll. Once the band has gone, a green bar with
 * the name, back and the same actions (and the tabs) takes its place.
 */
@Composable
fun MbRecordPage(
    title: String,
    onBack: (() -> Unit)?,
    modifier: Modifier = Modifier,
    actions: @Composable RowScope.() -> Unit = {},
    portrait: (@Composable () -> Unit)? = null,
    /** Under the portrait row: name, status, facts and the main actions. */
    header: @Composable ColumnScope.() -> Unit = {},
    tabs: (@Composable () -> Unit)? = null,
    scroll: ScrollState = rememberScrollState(),
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    // A page reached from the bottom bar has no back (028 M01).
    val back = onBack?.takeIf { it !== LocalMbShell.current.rootBack }
    // The bar, with back, takes over as soon as back starts to leave: a short page cannot scroll much further.
    // Its title waits until the name in the page has slid under it.
    val takeover = with(LocalDensity.current) { 24.dp.roundToPx() }
    val nameGone = with(LocalDensity.current) { 64.dp.roundToPx() }
    val collapsed by remember(takeover) { derivedStateOf { scroll.value > takeover } }
    val named by remember(nameGone) { derivedStateOf { scroll.value > nameGone } }
    var bandHeight by remember { mutableIntStateOf(0) }
    var barHeight by remember { mutableIntStateOf(0) }
    // The tabs in the page have reached the bar, so the bar carries them: never both at once.
    val tabsPinned by remember { derivedStateOf { bandHeight > 0 && scroll.value >= bandHeight - (if (barHeight > 0) barHeight else takeover * 2) } }

    Box(modifier.fillMaxSize().background(colors.bg)) {
        MbNoStretch {
            Column(Modifier.fillMaxSize().verticalScroll(scroll)) {
                MbHeaderBand(Modifier.onSizeChanged { bandHeight = it.height }, bottomPadding = space.s4) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
                        Box(Modifier.defaultMinSize(minWidth = 104.dp)) { back?.let { MbBandButton(R.drawable.ic_arrow_left, androidx.compose.ui.res.stringResource(R.string.action_back), it) } }
                        Box(Modifier.weight(1f).padding(top = space.s3), contentAlignment = Alignment.TopCenter) { portrait?.invoke() }
                        Row(Modifier.defaultMinSize(minWidth = 104.dp), horizontalArrangement = Arrangement.spacedBy(space.s2, Alignment.End), content = actions)
                    }
                    header()
                }
                tabs?.invoke()
                content()
            }
        }
        if (collapsed) {
            Column(Modifier.fillMaxWidth()) {
                MbHeaderBand(Modifier.onSizeChanged { barHeight = it.height }, bottomPadding = space.s2) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        back?.let { MbBandButton(R.drawable.ic_arrow_left, androidx.compose.ui.res.stringResource(R.string.action_back), it) }
                        BasicText(
                            if (named) title else "",
                            Modifier.weight(1f),
                            style = LocalMbType.current.heading.copy(color = colors.onMain),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        actions()
                    }
                }
                if (tabsPinned) tabs?.invoke()
            }
        }
    }
}

/** The record's name, centred under the portrait. */
@Composable
fun MbRecordName(name: String, modifier: Modifier = Modifier) {
    BasicText(
        name,
        modifier.fillMaxWidth().semantics { heading() },
        style = LocalMbType.current.title.copy(color = LocalMbColors.current.onMain, textAlign = TextAlign.Center),
    )
}

/** A word on the band: a pupil's status, a teacher's type. */
@Composable
fun MbRecordPill(text: String, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    BasicText(
        text,
        modifier.clip(RoundedCornerShape(LocalMbSpacing.current.radiusPill)).background(colors.onMain.copy(alpha = 0.16f)).padding(horizontal = 12.dp, vertical = 3.dp),
        style = LocalMbType.current.small.copy(color = colors.onMain),
    )
}

/** One of the record's main actions: a square on the band with its word under the icon. */
@Composable
fun MbRecordAction(@DrawableRes icon: Int, label: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    Column(
        modifier
            .defaultMinSize(minHeight = 72.dp)
            .clip(RoundedCornerShape(space.radiusControl))
            .background(colors.onMain.copy(alpha = 0.12f))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = space.s1, vertical = space.s2),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Icon(painterResource(icon), contentDescription = null, tint = colors.onMain, modifier = Modifier.size(22.dp))
        Spacer(Modifier.height(space.s1))
        BasicText(label, style = LocalMbType.current.caption.copy(color = colors.onMain, textAlign = TextAlign.Center), maxLines = 2)
    }
}

/** The facts of a record in one card: the short ones two by two, a long one on its own line (DESIGN.md "Phone screens"). */
@Composable
fun MbFacts(facts: List<Pair<String, String>>, long: List<Pair<String, String>> = emptyList(), modifier: Modifier = Modifier) {
    if (facts.isEmpty() && long.isEmpty()) return
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxWidth().mbCard().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        facts.chunked(2).forEach { pair ->
            Row(horizontalArrangement = Arrangement.spacedBy(space.s3)) {
                pair.forEach { Fact(it, Modifier.weight(1f)) }
                if (pair.size == 1) Spacer(Modifier.weight(1f))
            }
        }
        long.forEach { Fact(it, Modifier.fillMaxWidth()) }
    }
}

@Composable
private fun Fact(fact: Pair<String, String>, modifier: Modifier) {
    val type = LocalMbType.current
    val colors = LocalMbColors.current
    Column(modifier) {
        BasicText(fact.first, style = type.small.copy(color = colors.fg2))
        BasicText(fact.second, style = type.bodyStrong.copy(color = colors.fg))
    }
}
