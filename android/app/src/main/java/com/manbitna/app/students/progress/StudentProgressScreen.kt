package com.manbitna.app.students.progress

import com.manbitna.app.home.LoadEffect
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.followup.RowsScreen
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.api.ProgressAbsences
import com.manbitna.app.api.ProgressApi
import com.manbitna.app.api.ProgressPeriod
import com.manbitna.app.api.ProgressReport
import com.manbitna.app.home.printPdf
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/**
 * One pupil's progress, read only (029 FR-031): the results, the absences and the two maps of the whole Qur'an,
 * laid out as the mobile web pages (static/css/progress.css). The server words every value in the school's language
 * and digits; the screen shows each as sent.
 */
@Composable
internal fun StudentProgressScreen(
    api: ProgressApi,
    source: QueueSource,
    studentId: String,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val vm = remember(api, studentId) { StudentProgressViewModel(api, studentId) }
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var printFailure by remember { mutableStateOf<Throwable?>(null) }
    val printTitle = stringResource(R.string.progress_print)

    // The model holds the map artwork, which goes with the page; it is not kept, so it loads on each visit.
    LoadEffect("progress", vm, vm.tab, vm.kind, vm.on, vm.hizb, vm.retries) { vm.load() }
    DisposableEffect(vm) { onDispose { vm.close() } }

    val print: () -> Unit = {
        printFailure = null
        scope.launch {
            try {
                // The document links the school's stylesheets (print.css hides the menus): resolve them on its host.
                printPdf(context, listOfNotNull(printTitle, vm.studentName).joinToString(" · "), vm.printable())
            } catch (c: CancellationException) {
                throw c
            } catch (e: Exception) {
                printFailure = e
            }
        }
    }

    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = vm.studentName ?: stringResource(R.string.progress_destinations),
            subtitle = vm.studentName?.let { stringResource(R.string.progress_destinations) },
            onBack = onBack,
        )
        key(vm.tab) {
            val scroll = rememberScrollState()
            val page: @Composable ColumnScope.() -> Unit = {
                TrackTabs(
                    options = buildList {
                        add(MbOption(ProgressTab.Report.name, stringResource(R.string.progress_report)))
                        if (vm.attendance) add(MbOption(ProgressTab.Absences.name, stringResource(R.string.progress_absence)))
                        add(MbOption(ProgressTab.Memorization.name, stringResource(R.string.progress_map_memorization)))
                        add(MbOption(ProgressTab.Repetition.name, stringResource(R.string.progress_map_repetition)))
                    },
                    selectedId = vm.tab.name,
                    onSelect = { vm.select(ProgressTab.valueOf(it)) },
                )
                printFailure?.let { MbBanner(MbBannerKind.Error, failureText(it), onClose = { printFailure = null }) }
                when (val c = vm.content) {
                    ProgressLoad.Loading -> MbSkeleton()
                    is ProgressLoad.Failed -> MbBanner(
                        MbBannerKind.Error, failureText(c.error),
                        actionLabel = stringResource(R.string.sync_retry), onAction = { vm.retries++ },
                    )
                    is ProgressLoad.Report -> ReportBody(vm, c.value, print)
                    is ProgressLoad.Absences -> AbsencesBody(vm, c.value)
                    is ProgressLoad.Map -> MapBody(vm, c.value, scroll)
                }
            }
            // The recitations and the missed days are lists of their period: the page scrolls above them.
            val list = when (vm.content) {
                is ProgressLoad.Report -> Triple("lessons", R.string.progress_lessons, R.string.progress_empty)
                is ProgressLoad.Absences -> Triple("absences", R.string.progress_absent_days, R.string.progress_no_absence)
                else -> null
            }
            if (list != null) {
                val (name, title, empty) = list
                RowsScreen(
                    source, "students/$studentId/$name", "/students/$studentId/progress/$name/print", stringResource(title), stringResource(empty),
                    Modifier.weight(1f),
                    fixed = buildMap { put("period", vm.kind); vm.on?.let { put("on", it) } },
                    header = {
                        Column(Modifier.padding(vertical = space.s4), verticalArrangement = Arrangement.spacedBy(space.s4)) {
                            page()
                            MbSectionHeader(stringResource(title))
                        }
                    },
                )
            } else {
                Column(
                    Modifier.weight(1f).verticalScroll(scroll).padding(space.s4),
                    verticalArrangement = Arrangement.spacedBy(space.s4), content = page,
                )
            }
        }
    }
}

/**
 * The web's progress tabs: a sunken track, the current item a raised surface pill, or filled with [filled] (the
 * hizb tabs of the maps). A long label wraps inside its own segment.
 */
@Composable
internal fun TrackTabs(
    options: List<MbOption>,
    selectedId: String,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
    filled: Color? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val track = RoundedCornerShape(space.radiusCard)
    val pill = RoundedCornerShape(space.radiusControl)
    Row(
        modifier.fillMaxWidth().height(IntrinsicSize.Min).clip(track).background(colors.neutrals.sunken).padding(space.s1),
        horizontalArrangement = Arrangement.spacedBy(space.s1),
    ) {
        options.forEach { option ->
            val on = option.id == selectedId
            Box(
                Modifier.weight(1f).fillMaxHeight().defaultMinSize(minHeight = space.control)
                    .then(
                        if (!on) Modifier.clip(pill)
                        else if (filled != null) Modifier.clip(pill).background(filled)
                        else Modifier.shadow(2.dp, pill, ambientColor = colors.fg, spotColor = colors.fg).clip(pill).background(colors.surface),
                    )
                    .clickable(role = Role.Tab) { onSelect(option.id) }
                    .semantics { selected = on }
                    .padding(space.s1),
                contentAlignment = Alignment.Center,
            ) {
                BasicText(
                    option.label,
                    style = type.small.copy(
                        color = when {
                            on && filled != null -> Color.White
                            on -> colors.fg
                            else -> colors.fg2
                        },
                        fontWeight = FontWeight(600),
                        textAlign = TextAlign.Center,
                    ),
                )
            }
        }
    }
}

/** A round arrow of the web's steppers (`.progress-step`); faded and inert at the end of the range. */
@Composable
internal fun RoundStep(@DrawableRes icon: Int, label: String, enabled: Boolean, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    Box(
        Modifier.size(space.control).alpha(if (enabled) 1f else 0.35f).clip(CircleShape)
            .border(space.hair, colors.line, CircleShape)
            .clickable(enabled = enabled, role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) { Icon(painterResource(icon), null, tint = colors.mainText, modifier = Modifier.size(16.dp)) }
}

/** The web's `.progress-card`: the surface with a hairline, the panel radius, no shadow. */
@Composable
internal fun ProgressCard(title: String?, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(space.radiusPanel)
    Column(
        modifier.fillMaxWidth().clip(shape).background(colors.surface).border(space.hair, colors.line, shape).padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        if (title != null) {
            BasicText(title, style = LocalMbType.current.heading.copy(color = colors.fg), modifier = Modifier.semantics { heading() })
        }
        content()
    }
}

/** A collapsible card (`<details class="progress-card">`): the title row opens and closes it. */
@Composable
private fun DisclosureCard(title: String, content: @Composable ColumnScope.() -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(space.radiusPanel)
    var open by rememberSaveable(title) { mutableStateOf(false) }
    Column(
        Modifier.fillMaxWidth().clip(shape).background(colors.surface).border(space.hair, colors.line, shape)
            .padding(horizontal = space.s4),
    ) {
        Row(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = space.control)
                .clickable(role = Role.Button) { open = !open }
                .padding(vertical = space.s3),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            Icon(
                painterResource(if (open) R.drawable.ic_chevron_up else R.drawable.ic_chevron_down), null,
                tint = colors.fg2, modifier = Modifier.size(16.dp),
            )
            BasicText(title, Modifier.weight(1f), style = LocalMbType.current.bodyStrong.copy(color = colors.fg))
        }
        if (open) Column(Modifier.padding(bottom = space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) { content() }
    }
}

/** The web's empty state inside a card: the open book above the sentence. */
@Composable
private fun CardEmpty(text: String) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    Column(
        Modifier.fillMaxWidth().padding(vertical = space.s3),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        Icon(painterResource(R.drawable.ic_book_open), null, tint = colors.stone, modifier = Modifier.size(28.dp))
        BasicText(text, style = LocalMbType.current.body.copy(color = colors.fg2, textAlign = TextAlign.Center))
    }
}

/** A hairline across a card, between the rows of a list. */
@Composable
internal fun Rule() {
    Box(Modifier.fillMaxWidth().height(LocalMbSpacing.current.hair).background(LocalMbColors.current.line))
}

@Composable
internal fun Line(text: String, modifier: Modifier = Modifier, strong: Boolean = false, secondary: Boolean = false) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    BasicText(
        text,
        modifier = modifier,
        style = (if (strong) type.bodyStrong else if (secondary) type.small else type.body)
            .copy(color = if (secondary) colors.fg2 else colors.fg),
    )
}

/**
 * The earlier and later arrows around the school's label for the period, which opens the choice of month, term or
 * year (029 FR-001, FR-004); on the report, the print button under them.
 */
@Composable
internal fun PeriodControls(vm: StudentProgressViewModel, period: ProgressPeriod, print: (() -> Unit)? = null) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    var open by remember { mutableStateOf(false) }
    val kindLabel = stringResource(R.string.progress_period_label)
    Column(verticalArrangement = Arrangement.spacedBy(space.s3)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s4)) {
            RoundStep(R.drawable.ic_chevron_left, stringResource(R.string.progress_period_earlier), period.earlierOn != null) { vm.on = period.earlierOn }
            Box(Modifier.weight(1f), contentAlignment = Alignment.Center) {
                Row(
                    Modifier.defaultMinSize(minHeight = space.control).clip(RoundedCornerShape(space.radiusControl))
                        .clickable(role = Role.DropdownList, onClickLabel = kindLabel) { open = true }
                        .padding(horizontal = space.s2),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    BasicText(
                        text = period.label ?: stringResource(R.string.progress_no_period),
                        modifier = Modifier.weight(1f, fill = false).semantics { heading() },
                        style = type.heading.copy(color = colors.fg, textAlign = TextAlign.Center),
                    )
                    Icon(painterResource(R.drawable.ic_chevron_down), null, tint = colors.mainText, modifier = Modifier.size(16.dp))
                }
                DropdownMenu(expanded = open, onDismissRequest = { open = false }, containerColor = colors.raised) {
                    listOf("month" to R.string.progress_period_month, "term" to R.string.progress_period_term, "year" to R.string.progress_period_year)
                        .forEach { (kind, label) ->
                            DropdownMenuItem(
                                modifier = Modifier.semantics { selected = kind == vm.kind },
                                text = { BasicText(stringResource(label), style = type.body.copy(color = colors.fg)) },
                                trailingIcon = if (kind != vm.kind) null else {
                                    { Icon(painterResource(R.drawable.ic_check), null, tint = colors.mainText, modifier = Modifier.size(18.dp)) }
                                },
                                onClick = { open = false; vm.setPeriod(kind) },
                            )
                        }
                }
            }
            RoundStep(R.drawable.ic_chevron_right, stringResource(R.string.progress_period_later), period.laterOn != null) { vm.on = period.laterOn }
        }
        if (print != null && period.label != null) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                MbButton(
                    text = stringResource(R.string.progress_print), onClick = print, variant = MbButtonVariant.Secondary,
                    icon = R.drawable.ic_printer,
                )
            }
        }
    }
}

/** الحصيلة as the web's report page: the dark hero with the three results, then the cards in the web's order. */
@Composable
private fun ReportBody(vm: StudentProgressViewModel, report: ProgressReport, print: () -> Unit) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    PeriodControls(vm, report.period, print)

    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(space.radiusPanel)).background(ProgressArt.hero).padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s5),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s4)) {
            Box(Modifier.size(56.dp).clip(CircleShape).background(ProgressArt.avatar), contentAlignment = Alignment.Center) {
                BasicText(
                    report.studentName.trim().take(1),
                    style = type.title.copy(color = ProgressArt.avatarText, fontWeight = FontWeight(700)),
                )
            }
            Column(Modifier.weight(1f)) {
                BasicText(
                    report.studentName,
                    style = type.heading.copy(color = ProgressArt.heroText, fontWeight = FontWeight(700)),
                    modifier = Modifier.semantics { heading() },
                )
                BasicText(report.unit, style = type.small.copy(color = ProgressArt.heroSoft))
            }
        }
        if (report.period.label != null && report.results.isNotEmpty()) {
            Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
                report.results.forEachIndexed { i, r ->
                    if (i > 0) Box(Modifier.width(1.dp).fillMaxHeight().background(ProgressArt.heroRule))
                    // As progress.css: of three results, the first column takes twice the room.
                    Column(
                        Modifier.weight(if (i == 0 && report.results.size == 3) 2f else 1f)
                            .padding(start = if (i == 0) 0.dp else space.s2, end = space.s2),
                        verticalArrangement = Arrangement.spacedBy(space.s1),
                    ) {
                        BasicText(r.label, style = type.small.copy(color = ProgressArt.heroSoft))
                        BasicText(r.value, style = type.bodyStrong.copy(color = ProgressArt.heroAccent, fontWeight = FontWeight(700)))
                    }
                }
            }
        }
    }

    ProgressCard(stringResource(R.string.progress_goals)) {
        if (report.goals.isEmpty()) CardEmpty(stringResource(R.string.progress_goals_empty))
        report.goals.forEach {
            Rule()
            Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
                // The label already carries «2 من 3» in the school's digits.
                Line(it.label)
                Meter(it.done, it.target)
            }
        }
    }

    ProgressCard(stringResource(R.string.progress_note)) {
        val note = report.note?.takeIf { it.feedback.isNotBlank() || it.homeActivity.isNotBlank() }
        if (note == null) CardEmpty(stringResource(R.string.progress_note_empty))
        else {
            if (note.feedback.isNotBlank()) Line(note.feedback)
            if (note.homeActivity.isNotBlank()) {
                Column(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(space.radiusControl)).background(ProgressArt.tip).padding(space.s3),
                    verticalArrangement = Arrangement.spacedBy(space.s1),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        Icon(painterResource(R.drawable.ic_house), null, tint = ProgressArt.tipText, modifier = Modifier.size(16.dp))
                        BasicText(stringResource(R.string.progress_home_activity), style = type.bodyStrong.copy(color = ProgressArt.tipText, fontWeight = FontWeight(700)))
                    }
                    BasicText(note.homeActivity, style = type.body.copy(color = ProgressArt.tipText))
                }
            }
        }
    }

    val before = report.previousLabel
    if (before != null && report.results.any { it.previous != null }) {
        // The server already words the title («السابق: نوفمبر 2026»).
        ProgressCard(before) {
            Column {
                CompareRow(stringResource(R.string.progress_result), report.period.label.orEmpty(), before, header = true)
                report.results.forEach { CompareRow(it.label, it.value, it.previous.orEmpty()) }
            }
        }
    }

    DisclosureCard(stringResource(R.string.progress_awards)) {
        if (report.awards.isEmpty()) CardEmpty(stringResource(R.string.progress_awards_empty))
        report.awards.forEach {
            Rule()
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s3)) {
                Box(Modifier.size(40.dp).clip(CircleShape).background(ProgressArt.medal), contentAlignment = Alignment.Center) {
                    Icon(painterResource(R.drawable.ic_circle_check), null, tint = ProgressArt.medalText, modifier = Modifier.size(20.dp))
                }
                Line(it, Modifier.weight(1f), strong = true)
            }
        }
    }

    DisclosureCard(stringResource(R.string.progress_homework)) {
        if (report.subjects.isEmpty() && report.outstanding.isEmpty()) CardEmpty(stringResource(R.string.progress_homework_empty))
        report.subjects.forEach { Rule(); Line(it) }
        if (report.outstanding.isNotEmpty()) {
            BasicText(stringResource(R.string.progress_outstanding), style = type.heading.copy(color = colors.fg))
            report.outstanding.forEach { Rule(); Line(it) }
        }
    }
}

/** One row of the web's comparison table: the result, this period in bold green, the previous period. */
@Composable
private fun CompareRow(label: String, now: String, before: String, header: Boolean = false) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val head = type.small.copy(color = colors.fg2, fontWeight = FontWeight(600))
    Row(Modifier.fillMaxWidth().padding(vertical = space.s2), verticalAlignment = Alignment.CenterVertically) {
        BasicText(label, Modifier.weight(1f), style = if (header) head else type.bodyStrong.copy(color = colors.fg))
        BasicText(
            now, Modifier.weight(1f),
            style = (if (header) head else type.body.copy(color = colors.mainText, fontWeight = FontWeight(700))).copy(textAlign = TextAlign.Center),
        )
        BasicText(before, Modifier.weight(1f), style = (if (header) head else type.body.copy(color = colors.fg)).copy(textAlign = TextAlign.Center))
    }
    Rule()
}

/** A thin bar of [done] over [target], as the web's `<progress>`: a sunken track, the late colour filling it. */
@Composable
internal fun Meter(done: Int, target: Int, modifier: Modifier = Modifier, fill: Color = LocalMbColors.current.late) {
    val share = if (target <= 0) 0f else (done.toFloat() / target).coerceIn(0f, 1f)
    Box(modifier.fillMaxWidth().height(5.dp).clip(RoundedCornerShape(LocalMbSpacing.current.radiusPill)).background(LocalMbColors.current.neutrals.sunken)) {
        Box(Modifier.fillMaxWidth(share).fillMaxHeight().background(fill))
    }
}

@Composable
private fun AbsencesBody(vm: StudentProgressViewModel, absences: ProgressAbsences) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    PeriodControls(vm, absences.period)
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
        absences.counts.forEach {
            Column(
                Modifier.weight(1f).mbCard().padding(space.s3),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                BasicText(it.value, style = type.title.copy(color = colors.fg))
                BasicText(it.label, style = type.caption.copy(color = colors.fg2, textAlign = TextAlign.Center))
            }
        }
    }
    Line(stringResource(R.string.progress_deducted_help), secondary = true)
}
