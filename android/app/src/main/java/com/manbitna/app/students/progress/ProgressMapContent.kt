package com.manbitna.app.students.progress

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.ProgressMap
import com.manbitna.app.api.ProgressMark
import com.manbitna.app.api.ProgressPassage
import com.manbitna.app.api.ProgressUnit
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.LocalMbDateSettings
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.time.LocalDate
import kotlinx.coroutines.launch

private const val LOG_PREVIEW = 5

/** The half-juz that opens juz [number]: the first of its two. */
internal fun firstHizbOf(number: Int): Int = 2 * number - 1

/**
 * خريطة الحفظ and خريطة التكرار (029 FR-014 to FR-018) as the mobile web map: the web's own medallion, then one card
 * with the juz, its two hizb, their units and what to do next, then the plan, the revision and the log.
 */
@Composable
internal fun MapBody(vm: StudentProgressViewModel, map: ProgressMap, scroll: ScrollState) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    var sheet by remember(map) { mutableStateOf<ProgressUnit?>(null) }
    var picker by remember { mutableStateOf(false) }
    var allLog by remember(map) { mutableStateOf(false) }
    var sources by remember { mutableStateOf(false) }
    var planAt by remember { mutableIntStateOf(0) }
    val scope = rememberCoroutineScope()
    val juz = (map.hizb + 1) / 2
    val pale = if (colors.isDark) colors.neutrals.sunken else ProgressArt.pale(map.memorization)

    if (map.artHtml.isNotBlank()) ProgressArtView(vm.artPages.getValue(map.memorization), map, onSelect = { vm.hizb = it })

    val leaves = RoundedCornerShape(space.radiusPanel)
    Column(
        Modifier.fillMaxWidth()
            .shadow(space.elevationCard, leaves, ambientColor = colors.fg, spotColor = colors.fg)
            .clip(leaves).background(colors.surface).border(space.hair, colors.line, leaves),
    ) {
        Column(Modifier.padding(start = space.s3, end = space.s3, top = space.s4)) {
            // The step buttons and the picker reach every juz without the medallion.
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                RoundStep(R.drawable.ic_chevron_left, stringResource(R.string.progress_juz_previous), juz > 1) { vm.hizb = firstHizbOf(juz - 1) }
                Row(
                    Modifier.weight(1f).defaultMinSize(minHeight = space.control)
                        .clickable(role = Role.DropdownList, onClickLabel = stringResource(R.string.progress_juz_choose)) { picker = true },
                    horizontalArrangement = Arrangement.spacedBy(space.s2, Alignment.CenterHorizontally),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    BasicText(
                        stringResource(R.string.progress_title_juz, map.juz.firstOrNull { it.number == juz }?.label ?: juz.toString()),
                        Modifier.semantics { heading() },
                        style = type.title.copy(color = colors.fg, fontWeight = FontWeight(700)),
                    )
                    Column {
                        Icon(painterResource(R.drawable.ic_chevron_up), null, tint = colors.fg2, modifier = Modifier.size(12.dp))
                        Icon(painterResource(R.drawable.ic_chevron_down), null, tint = colors.fg2, modifier = Modifier.size(12.dp))
                    }
                }
                RoundStep(R.drawable.ic_chevron_right, stringResource(R.string.progress_juz_next), juz < 30) { vm.hizb = firstHizbOf(juz + 1) }
            }
            if (map.halves.size >= 2) {
                TrackTabs(
                    options = map.halves.map { MbOption(it.hizb.toString(), it.label) },
                    selectedId = (map.halves.firstOrNull { it.selected }?.hizb ?: map.hizb).toString(),
                    onSelect = { vm.hizb = it.toInt() },
                    modifier = Modifier.padding(top = space.s3, bottom = space.s2),
                    filled = ProgressArt.accent(map.memorization),
                )
            }
            BasicText(
                map.subtotal,
                Modifier.padding(top = space.s1, bottom = space.s3).semantics { heading() },
                style = type.small.copy(color = colors.fg, fontWeight = FontWeight(600)),
            )
            if (map.units.isNotEmpty()) {
                Rule()
                map.units.forEachIndexed { i, u ->
                    if (i > 0) Rule()
                    UnitRow(u) { sheet = u }
                }
                Rule()
            }
            if (map.strip.isNotEmpty()) {
                Column(Modifier.padding(vertical = space.s4), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s3)) {
                        BasicText(stringResource(R.string.progress_division), Modifier.weight(1f), style = type.bodyStrong.copy(color = colors.fg))
                        BasicText(map.hizbTitle, style = type.body.copy(color = colors.fg))
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s1)) {
                        map.strip.forEach {
                            Box(
                                Modifier.weight(1f).height(space.control).clip(RoundedCornerShape(space.radiusControl))
                                    .background(pale).padding(space.s1),
                            ) { Box(Modifier.fillMaxSize().clip(RoundedCornerShape(4.dp)).background(ProgressArt.state(it.state))) }
                        }
                    }
                    BasicText(stringResource(R.string.progress_division_help), style = type.small.copy(color = colors.fg2))
                }
            }
        }
        Row(
            Modifier.fillMaxWidth().padding(top = space.s4).background(pale).padding(horizontal = space.s3, vertical = space.s3),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            val footer = if (map.memorization) "${stringResource(R.string.progress_revise)} · ${map.due}" else map.total.orEmpty()
            BasicText(footer, Modifier.weight(1f), style = type.bodyStrong.copy(color = colors.fg))
            if (map.memorization) {
                if (map.plan.isNotEmpty()) {
                    MbButton(stringResource(R.string.progress_plan), onClick = { scope.launch { scroll.animateScrollTo(planAt) } })
                }
            } else {
                map.next?.let { MbButton(it.label, onClick = { vm.hizb = it.hizb }) }
            }
        }
    }

    if (map.plan.isNotEmpty()) {
        ProgressCard(
            stringResource(R.string.progress_plan),
            Modifier.onGloballyPositioned { planAt = it.positionInParent().y.toInt() },
        ) { PassageList(map.plan, titleFirst = false) { passage ->
            // A teacher recites the plan with the pupil; the others look the passage up on the map.
            if (map.canRecord && passage.passage != null) scope.launch { vm.record(passage.passage) } else vm.hizb = passage.hizb
        } }
    }
    if (map.revise.isNotEmpty()) {
        ProgressCard(stringResource(R.string.progress_revise)) { PassageList(map.revise, titleFirst = true) { vm.hizb = it.hizb } }
    }
    if (map.log.isNotEmpty()) {
        ProgressCard(stringResource(R.string.progress_log)) {
            Column {
                (if (allLog) map.log else map.log.take(LOG_PREVIEW)).forEach {
                    Rule()
                    Column(Modifier.fillMaxWidth().padding(space.s3), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                        Line(it.title, strong = true)
                        if (it.line.isNotBlank()) Line(it.line, secondary = true)
                        if (it.facts.isNotEmpty()) Line(it.facts.joinToString(" · "), secondary = true)
                    }
                }
            }
            if (!allLog && map.log.size > LOG_PREVIEW) {
                MbButton(
                    stringResource(R.string.progress_log_all, map.log.size), onClick = { allLog = true },
                    variant = MbButtonVariant.Quiet,
                )
            }
        }
    }

    // The division tables' licence stays one tap away (FR-019).
    Column(Modifier.fillMaxWidth()) {
        BasicText(
            stringResource(R.string.progress_sources),
            Modifier.defaultMinSize(minHeight = space.touchTarget).clickable(role = Role.Button) { sources = !sources }
                .padding(vertical = space.s3),
            style = type.body.copy(color = colors.mainText, textDecoration = androidx.compose.ui.text.style.TextDecoration.Underline),
        )
        if (sources) Line(map.licence, secondary = true)
    }

    if (picker) {
        MbBottomSheet(onDismiss = { picker = false }, title = stringResource(R.string.progress_juz_choose)) {
            Column(Modifier.fillMaxWidth().height(420.dp).verticalScroll(rememberScrollState()).padding(horizontal = space.s4)) {
                map.juz.forEach { j ->
                    Row(
                        Modifier.fillMaxWidth().defaultMinSize(minHeight = space.touchTarget)
                            .clip(RoundedCornerShape(space.radiusControl))
                            .background(if (j.number == juz) pale else colors.surface.copy(alpha = 0f))
                            .clickable(role = Role.Button) { picker = false; vm.hizb = firstHizbOf(j.number) }
                            .padding(horizontal = space.s3),
                        verticalAlignment = Alignment.CenterVertically,
                    ) { Line(j.name, Modifier.weight(1f), strong = j.number == juz) }
                }
            }
        }
    }

    sheet?.let { unit ->
        val record: (@Composable () -> Unit)? = unit.passage?.takeIf { map.canRecord }?.let { passage ->
            {
                MbButton(stringResource(R.string.progress_add), { sheet = null; scope.launch { vm.record(passage) } }, Modifier.fillMaxWidth())
            }
        }
        val today = LocalDate.now(LocalMbDateSettings.current.zoneId).toString()
        MbBottomSheet(onDismiss = { sheet = null }, title = unit.title.ifBlank { unit.range }, footer = record) {
            Column(Modifier.fillMaxWidth().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                if (unit.range.isNotBlank()) Line(unit.range, strong = true)
                MarkChip(unit.mark)
                if (unit.detail.isNotBlank()) Line(unit.detail)
                if (map.canRecord) unit.assignments.forEach { a ->
                    Rule()
                    Row(horizontalArrangement = Arrangement.spacedBy(space.s3), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                            Line(a.line, secondary = true)
                            Line(a.label, strong = true)
                            Meter(a.done, a.target, fill = if (a.done >= a.target) colors.present else colors.late)
                        }
                        if (a.done < a.target) {
                            MbButton(
                                stringResource(R.string.progress_add_practice),
                                { sheet = null; vm.practise(a.lessonId, "${a.line} · ${a.label}", today) },
                                variant = MbButtonVariant.Secondary,
                            )
                        }
                    }
                }
            }
        }
    }
}

/** A tinted pill of the state's glyph and word, so the state is never colour alone. */
@Composable
private fun MarkChip(mark: ProgressMark) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    BasicText(
        text = "${mark.glyph} ${mark.label}".trim(),
        modifier = Modifier.clip(RoundedCornerShape(space.radiusControl))
            .background(ProgressArt.state(mark.state).copy(alpha = 0.3f).compositeOver(colors.raised))
            .padding(horizontal = space.s2, vertical = space.s1),
        style = LocalMbType.current.small.copy(color = colors.fg, fontWeight = FontWeight(600)),
    )
}

/** The web's folio: a gold-outlined square and its turned twin, the number on top. */
@Composable
private fun Folio(badge: String) {
    val colors = LocalMbColors.current
    val fill = if (colors.isDark) androidx.compose.ui.graphics.Color(0xFF2A2A22) else ProgressArt.folioFill
    val shape = RoundedCornerShape(6.dp)
    Box(Modifier.size(34.dp), contentAlignment = Alignment.Center) {
        Box(Modifier.size(28.dp).border(1.dp, ProgressArt.folio, shape))
        Box(Modifier.size(28.dp).rotate(45f).clip(shape).background(fill).border(1.dp, ProgressArt.folio, shape))
        BasicText(badge, style = LocalMbType.current.caption.copy(color = colors.mainText, fontWeight = FontWeight(700)))
    }
}

/** One unit of the hizb (`.progress-rows`): folio, passage, the state's word, a chevron. */
@Composable
private fun UnitRow(unit: ProgressUnit, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val word = if (unit.mark.state == "revision") lerp(colors.late, colors.fg, 0.3f) else colors.fg2
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = space.control).clickable(role = Role.Button, onClick = onClick)
            .padding(space.s1),
        horizontalArrangement = Arrangement.spacedBy(space.s3),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Folio(unit.badge)
        val text = buildAnnotatedString {
            when {
                unit.range.isBlank() -> withStyle(SpanStyle(fontWeight = FontWeight(700))) { append(unit.title) }
                unit.division.isBlank() -> withStyle(SpanStyle(fontWeight = FontWeight(700))) { append(unit.range) }
                else -> {
                    withStyle(SpanStyle(fontWeight = FontWeight(700))) { append(unit.division) }
                    append("  ")
                    withStyle(SpanStyle(fontSize = type.small.fontSize, color = colors.fg2)) { append(unit.range) }
                }
            }
        }
        BasicText(text, Modifier.weight(1f), style = type.body.copy(color = colors.fg))
        val meter = unit.meter
        Column(Modifier.width(IntrinsicWord), horizontalAlignment = Alignment.CenterHorizontally) {
            if (meter != null) {
                BasicText(unit.detail, style = type.caption.copy(color = word, textAlign = TextAlign.Center))
                Meter(
                    meter.done, meter.target, Modifier.width(60.dp),
                    fill = if (unit.mark.state == "complete") colors.present else colors.late,
                )
            } else {
                BasicText(unit.mark.label, style = type.caption.copy(color = word, textAlign = TextAlign.Center))
            }
        }
        Icon(painterResource(R.drawable.ic_chevron_right), null, tint = colors.stone, modifier = Modifier.size(16.dp))
    }
}

private val IntrinsicWord = 76.dp

/** The plan or the revision list (`.progress-units` in a card): bold title, small line, chevron. */
@Composable
private fun PassageList(passages: List<ProgressPassage>, titleFirst: Boolean, onClick: (ProgressPassage) -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    Column {
        passages.forEach { passage ->
            Rule()
            Row(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = space.control).clickable(role = Role.Button) { onClick(passage) }
                    .padding(space.s3),
                horizontalArrangement = Arrangement.spacedBy(space.s3),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Line(if (titleFirst) passage.title else passage.label, strong = true)
                    Line(if (titleFirst) passage.label else passage.title, secondary = true)
                }
                Icon(painterResource(R.drawable.ic_chevron_right), null, tint = colors.stone, modifier = Modifier.size(16.dp))
            }
        }
    }
}
