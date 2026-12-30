package com.manbitna.app.paper

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.PaperApi
import com.manbitna.app.api.PaperCheckedIn
import com.manbitna.app.api.PaperEntry
import com.manbitna.app.api.PaperList
import com.manbitna.app.api.PaperReview
import com.manbitna.app.api.ProblemException
import com.manbitna.app.checkin.CameraPreview
import com.manbitna.app.home.printPdf
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbSwitch
import com.manbitna.app.ui.components.MbTextField
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import java.util.UUID

/** A scanned sheet link, as printed on every page (059 FR-045). */
fun isSheetCode(code: String): Boolean = code.contains("/p/")

/**
 * Teachers on paper for the office (059): who works on paper, the week's sheets, checking the returned
 * pile in with the camera, and entering one day of a sheet. [scanned] is a sheet link already read by
 * the entrance scanner or opened from outside the app.
 */
@Composable
fun PaperScreen(api: PaperApi, today: String, modifier: Modifier = Modifier, scanned: String? = null) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val space = LocalMbSpacing.current
    var list by remember { mutableStateOf<PaperList?>(null) }
    var checked by remember { mutableStateOf<PaperCheckedIn?>(null) }
    var scanning by rememberSaveable { mutableStateOf(false) }
    var openId by rememberSaveable { mutableStateOf<String?>(null) }
    var number by rememberSaveable { mutableStateOf("") }
    var problem by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var reload by remember { mutableIntStateOf(0) }
    val failed = stringResource(R.string.paper_error_unknown)

    fun run(block: suspend () -> Unit) {
        if (busy) return
        busy = true
        scope.launch {
            try {
                problem = null
                block()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (e: ProblemException) {
                problem = e.problem.title.ifBlank { failed }
            } finally {
                busy = false
            }
        }
    }

    LaunchedEffect(api, reload) { run { list = api.list() } }
    LaunchedEffect(scanned) { if (scanned != null) run { checked = api.checkIn(code = scanned); reload++ } }

    openId?.let { id ->
        BackHandler { openId = null; reload++ }
        PaperEntryScreen(api, id, modifier)
        return
    }

    LazyColumn(modifier.fillMaxSize(), contentPadding = PaddingValues(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        problem?.let { item { MbBanner(MbBannerKind.Error, it) } }
        checked?.let { done ->
            item { MbBanner(MbBannerKind.Success, "${done.sheet.number} · ${done.sheet.teacher}. " + stringResource(R.string.paper_check_in_count, done.returned.toString(), done.expected.toString())) }
            items(done.warnings) { MbBanner(MbBannerKind.Warning, it) }
            item { MbButton(stringResource(R.string.paper_review), { openId = done.sheet.id }, Modifier.fillMaxWidth()) }
        }
        item {
            MbButton(stringResource(R.string.paper_check_in_scan), { scanning = !scanning }, Modifier.fillMaxWidth(), icon = R.drawable.ic_camera)
        }
        if (scanning) item {
            Column(Modifier.fillMaxWidth().height(280.dp)) {
                CameraPreview(active = true, onCode = { code -> if (isSheetCode(code)) run { checked = api.checkIn(code = code); reload++ } }, onProblem = {})
            }
        }
        item {
            MbTextField(number, { number = it }, label = stringResource(R.string.paper_number))
        }
        item {
            MbButton(
                stringResource(R.string.paper_check_in_add),
                { number.trim().toIntOrNull()?.let { n -> run { checked = api.checkIn(number = n); number = ""; reload++ } } },
                Modifier.fillMaxWidth(), MbButtonVariant.Secondary, loading = busy,
            )
        }
        val loaded = list ?: return@LazyColumn
        item { MbSectionHeader(stringResource(R.string.paper_sheets)) }
        items(loaded.sheets, key = { it.id }) { sheet ->
            Column {
                MbListRow(
                    "${sheet.number} · ${sheet.teacher}",
                    secondary = listOf(sheet.group, sheet.period, sheet.stateLabel).filter { it.isNotBlank() }.joinToString(" · "),
                    chevron = true,
                    onClick = { openId = sheet.id },
                )
                if (sheet.state == "returned") {
                    MbButton(stringResource(R.string.paper_check_in_undo), { run { api.undoReturn(sheet.id); checked = null; reload++ } }, variant = MbButtonVariant.Secondary)
                }
            }
        }
        item { MbSectionHeader(stringResource(R.string.paper_way_of_working)) }
        items(loaded.teachers, key = { it.staffId }) { t ->
            MbSwitch(t.onPaper, { on -> run { api.setWork(t.staffId, on); reload++ } }, "${t.name} · " + stringResource(R.string.paper_on_paper))
        }
        if (loaded.teachers.any { it.onPaper }) item {
            val job = stringResource(R.string.paper_sheets)
            MbButton(stringResource(R.string.paper_print_week), { run { printPdf(context, job, api.print(today)); reload++ } }, Modifier.fillMaxWidth(), loading = busy)
        }
    }
}

/** One day of a sheet: the exceptions as written, a review, then the send. */
@Composable
private fun PaperEntryScreen(api: PaperApi, sheetId: String, modifier: Modifier) {
    val scope = rememberCoroutineScope()
    val space = LocalMbSpacing.current
    var entry by remember { mutableStateOf<PaperEntry?>(null) }
    var picked by rememberSaveable { mutableStateOf<String?>(null) }
    var taken by rememberSaveable { mutableStateOf(false) }
    var review by remember { mutableStateOf<PaperReview?>(null) }
    var problem by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var reload by remember { mutableIntStateOf(0) }
    val marks = remember { mutableStateMapOf<String, String>() }
    // The same id on a second send, so a lost answer cannot record the day twice.
    var batch by rememberSaveable { mutableStateOf(UUID.randomUUID().toString()) }
    val failed = stringResource(R.string.paper_error_register)

    fun run(block: suspend () -> Unit) {
        if (busy) return
        busy = true
        scope.launch {
            try {
                problem = null
                block()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (e: ProblemException) {
                problem = e.problem.title.ifBlank { failed }
            } finally {
                busy = false
            }
        }
    }

    LaunchedEffect(api, sheetId, reload) {
        run {
            val loaded = api.entry(sheetId)
            entry = loaded
            if (picked == null) picked = (loaded.sessions.firstOrNull { it.landing } ?: loaded.sessions.firstOrNull { it.state == "open" })?.id
        }
    }

    val loaded = entry
    val session = loaded?.sessions?.firstOrNull { it.id == picked }
    val labels = listOf(
        MbOption("present", stringResource(R.string.paper_mark_present)),
        MbOption("absent", stringResource(R.string.paper_mark_absent)),
        MbOption("late", stringResource(R.string.paper_mark_late)),
        MbOption("excused", stringResource(R.string.paper_mark_excused)),
    )
    LazyColumn(modifier.fillMaxSize(), contentPadding = PaddingValues(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        problem?.let { item { MbBanner(MbBannerKind.Error, it) } }
        if (loaded == null) return@LazyColumn
        item { MbSectionHeader("${loaded.sheet.number} · ${loaded.sheet.teacher}") }
        items(loaded.sessions, key = { it.id }) { s ->
            MbListRow(
                s.label,
                selected = s.id == picked,
                secondary = when (s.state) {
                    "sent" -> stringResource(R.string.paper_day_sent)
                    "cancelled" -> stringResource(R.string.paper_error_cancelled)
                    "upcoming" -> stringResource(R.string.paper_error_upcoming)
                    else -> null
                },
                onClick = { picked = s.id; marks.clear(); taken = false; review = null; batch = UUID.randomUUID().toString() },
            )
        }
        if (session == null || session.state != "open") return@LazyColumn
        item { MbCheckbox(taken, { taken = it; review = null }, stringResource(R.string.paper_taken)) }
        items(loaded.students.filter { it.id in session.students }, key = { it.id }) { pupil ->
            Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
                MbListRow(pupil.name, showDivider = false)
                MbSegmented(labels, marks[pupil.id] ?: "present", { mark ->
                    if (mark == "present") marks.remove(pupil.id) else marks[pupil.id] = mark
                    review = null
                })
            }
        }
        review?.let { r ->
            item { MbBanner(MbBannerKind.Info, stringResource(R.string.paper_review_counts, r.present.toString(), r.exceptions.toString())) }
            item { MbBanner(MbBannerKind.Warning, stringResource(if (r.alerts) R.string.paper_review_alerts else R.string.paper_review_quiet)) }
        }
        item {
            val confirm = review != null
            MbButton(
                stringResource(if (confirm) R.string.paper_confirm else R.string.paper_review),
                {
                    run {
                        val done = api.attendance(sheetId, batch, session.id, taken, preview = !confirm, marks = marks.toMap())
                        if (done.sent) {
                            review = null; marks.clear(); taken = false; picked = null; batch = UUID.randomUUID().toString(); reload++
                        } else {
                            review = done
                        }
                    }
                },
                Modifier.fillMaxWidth(), loading = busy,
            )
        }
    }
}
