package com.manbitna.app.behaviour

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.BehaviourFilter
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.BehaviourTimeline
import com.manbitna.app.api.ProblemException
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException

/** «ملاحظاتي» (FR-024): the teacher's own notes and what became of each; never other teachers' notes. */
@Composable
internal fun MyNotesScreen(api: BehaviourNotesApi, timezone: String?, onOpenNote: (String) -> Unit, onBack: () -> Unit, modifier: Modifier = Modifier) {
    val list = rememberKept("my-notes", api) { NoteListState { api.list(BehaviourFilter(), it) } }
    var attempt by rememberKept("my-notes-attempt") { mutableIntStateOf(0) }
    LoadEffect("my-notes", list, attempt, failed = { list.problem != null }) { list.first() }
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(title = stringResource(R.string.behaviour_mine_title), onBack = onBack)
        NoteListContent(list, timezone, onOpenNote, onRetry = { attempt++ }, showAuthor = false)
    }
}

/**
 * The student page's «السلوك» tab (FR-004, FR-025): «ملاحظة سلوك» for a teacher or director, the notes this
 * reader may see (every note for a director with the term's counts; her own for a teacher), and the
 * director's export.
 */
@Composable
fun StudentBehaviourTab(
    api: BehaviourNotesApi,
    studentId: String,
    studentName: String,
    director: Boolean,
    timezone: String?,
    onOpenNote: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    var timeline by rememberKept("behaviour-timeline", studentId) { mutableStateOf<BehaviourTimeline?>(null) }
    var problem by rememberKept("behaviour-problem", studentId) { mutableStateOf<ApiProblem?>(null) }
    var version by rememberKept("behaviour-version", studentId) { mutableIntStateOf(0) }
    var composing by remember { mutableStateOf(false) }
    var exporting by remember { mutableStateOf(false) }
    LoadEffect("behaviour-timeline", studentId, version, failed = { problem != null }) {
        problem = null
        try {
            timeline = api.studentNotes(studentId)
        } catch (e: CancellationException) {
            throw e
        } catch (e: ProblemException) {
            problem = e.problem
            timeline = null
        }
    }
    StudentBehaviourContent(
        timeline, problem, director, timezone, onOpenNote, modifier,
        onWrite = { composing = true },
        onExport = if (director) ({ exporting = true }) else null,
    )
    if (composing) {
        BehaviourComposeSheet(
            api = api,
            pupils = listOf(ComposePupil(studentId, studentName)),
            onDismiss = { composing = false },
            send = { onlineSend(api, it) },
            onDone = {
                composing = false
                version++
            },
            timezone = timezone,
        )
    }
    if (exporting) ExportSheet(api, BehaviourFilter(studentId = studentId), onDismiss = { exporting = false })
}

/** A note sent at once, away from a register (student page, group page): no outbox, a refusal stays in the sheet. */
internal suspend fun onlineSend(api: BehaviourNotesApi, notes: com.manbitna.app.api.BehaviourNewNotes): NoteDelivery = try {
    api.send(notes)
    NoteDelivery.Sent
} catch (e: CancellationException) {
    throw e
} catch (e: ProblemException) {
    NoteDelivery.Refused(e.problem)
}

@Composable
internal fun StudentBehaviourContent(
    timeline: BehaviourTimeline?,
    problem: ApiProblem?,
    director: Boolean,
    timezone: String?,
    onOpenNote: (String) -> Unit,
    modifier: Modifier = Modifier,
    onWrite: () -> Unit = {},
    onExport: (() -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    Column(modifier.fillMaxWidth().padding(vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s2)) {
        Row(Modifier.padding(horizontal = space.s4), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
            MbButton(stringResource(R.string.behaviour_note_action), onWrite, Modifier.weight(1f), MbButtonVariant.Tinted, icon = R.drawable.ic_pencil)
            onExport?.let { MbButton(stringResource(R.string.behaviour_action_export), it, variant = MbButtonVariant.Secondary, icon = R.drawable.ic_download) }
        }
        when {
            problem != null -> MbEmptyState(text = behaviourProblemText(problem), modifier = Modifier.padding(space.s4))
            timeline == null -> MbSkeleton(rows = 3, modifier = Modifier.padding(space.s4))
            else -> {
                timeline.termCounts?.takeIf { director }?.let { c ->
                    MbSectionHeader(stringResource(R.string.behaviour_term_counts))
                    BasicText(
                        digits.format(
                            c.termLabel?.let { term ->
                                stringResource(R.string.behaviour_term_row, term, c.praise.toString(), c.concern.toString(), c.incident.toString())
                            } ?: listOf(
                                stringResource(R.string.behaviour_kind_praise) + " " + c.praise,
                                stringResource(R.string.behaviour_kind_concern) + " " + c.concern,
                                stringResource(R.string.behaviour_kind_incident) + " " + c.incident,
                            ).joinToString(" · "),
                        ),
                        Modifier.padding(horizontal = space.s4).mbCard().padding(space.s3).fillMaxWidth(),
                        style = type.body.copy(color = colors.fg),
                    )
                }
                if (timeline.notes.isEmpty()) {
                    MbEmptyState(text = stringResource(R.string.behaviour_feed_empty), modifier = Modifier.padding(space.s4))
                }
                timeline.notes.forEach { note ->
                    NoteRow(note, timezone, showAuthor = director, onClick = { onOpenNote(note.id) }, modifier = Modifier.padding(horizontal = space.s4))
                }
            }
        }
    }
}
