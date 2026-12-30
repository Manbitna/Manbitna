package com.manbitna.app.behaviour

import android.content.Context
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.BehaviourFilter
import com.manbitna.app.api.BehaviourNote
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.ProblemException
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.followup.RowsScreen
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/**
 * The 040 pages behind [com.manbitna.app.home.SchoolPage.BehaviourNotes] (director feed «ملاحظات السلوك») and
 * `MyBehaviourNotes` (teacher «ملاحظاتي»): without [noteId] the list, with it the note's detail.
 */
@Composable
fun BehaviourNotesPage(
    api: BehaviourNotesApi,
    source: QueueSource,
    noteId: String?,
    director: Boolean,
    timezone: String?,
    onOpenNote: (String) -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    /** The pupil's guardians with their numbers, for the call (002); null without the contact permission. */
    callGuardians: CallGuardians? = null,
) {
    if (noteId != null) {
        NoteDetailScreen(api, noteId, director, timezone, onBack, modifier, callGuardians)
    } else {
        NoteList(api, source, director, onOpenNote, onBack, modifier)
    }
}

/** What the export takes from the list: its view and filters. */
private fun MbDataViewState.exported() = BehaviourFilter(
    unread = view == "unread",
    kind = filters["kind"],
    followUp = view == "follow_up",
    groupId = filters["group"],
    authorId = filters["author"],
)

/** The director's feed (FR-019), or the teacher's own notes (FR-024), as the one data view (046). */
@Composable
private fun NoteList(api: BehaviourNotesApi, source: QueueSource, director: Boolean, onOpenNote: (String) -> Unit, onBack: () -> Unit, modifier: Modifier) {
    var exporting by remember { mutableStateOf(false) }
    var state by remember { mutableStateOf(MbDataViewState()) }
    val title = stringResource(if (director) R.string.behaviour_feed_title else R.string.behaviour_mine_title)
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(
            title = title,
            onBack = onBack,
            actions = {
                if (director) {
                    MbIconButton(icon = R.drawable.ic_download, contentDescription = stringResource(R.string.behaviour_action_export), onClick = { exporting = true })
                }
            },
        )
        RowsScreen(
            source, "behaviour-notes", "/behaviour-notes/print", title, stringResource(R.string.behaviour_feed_empty), Modifier.weight(1f),
            onState = { state = it }, onOpen = onOpenNote,
        )
    }
    if (exporting) ExportSheet(api, state.exported(), onDismiss = { exporting = false })
}

/**
 * One uniform row (FR-019): the pupil, the kind with icon and word, at most two motives (+N), the author,
 * the date and the state; a new note says «جديدة» in words.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun NoteRow(note: BehaviourNote, timezone: String?, showAuthor: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    Column(
        modifier
            .fillMaxWidth()
            .mbCard()
            .clickable(role = Role.Button, onClick = onClick)
            .defaultMinSize(minHeight = space.touchTarget)
            .padding(space.s3),
        verticalArrangement = Arrangement.spacedBy(space.s1),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
            BasicText(note.studentName, Modifier.weight(1f), style = type.bodyStrong.copy(color = colors.fg), maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (note.unread) BasicText(stringResource(R.string.behaviour_unread), style = type.small.copy(color = colors.mainText))
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(space.s1), verticalArrangement = Arrangement.spacedBy(space.s1)) {
            KindChip(note.kind, stringResource(kindWord(note.kind)))
            note.motiveLabels.take(2).forEach { MotiveTag(it) }
            if (note.motiveLabels.size > 2) MotiveTag(digits.format(stringResource(R.string.behaviour_more_motives, note.motiveLabels.size - 2)))
        }
        BasicText(
            listOfNotNull(
                note.authorName?.takeIf { showAuthor },
                behaviourDate(note.sentAt, timezone),
                stringResource(statusWord(note.status)),
                note.followUpOn?.let { stringResource(R.string.behaviour_state_follow_up, schoolDates().day(it)) },
            ).joinToString(" · "),
            style = type.small.copy(color = colors.fg2),
        )
    }
}

/**
 * The director's export (FR-031a): a required purpose, the confidentiality line, then the CSV goes to the
 * system share sheet. The school audits it; refused to anyone else.
 */
@Composable
internal fun ExportSheet(api: BehaviourNotesApi, filter: BehaviourFilter, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var purpose by rememberSaveable { mutableStateOf("") }
    var problem by remember { mutableStateOf<ApiProblem?>(null) }
    var missing by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    val fileName = stringResource(R.string.behaviour_export_file)
    val space = LocalMbSpacing.current
    MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.behaviour_export_title)) {
        Column(Modifier.padding(horizontal = space.s4, vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            MbBanner(kind = MbBannerKind.Warning, text = stringResource(R.string.behaviour_export_confidential))
            MbTextField(
                value = purpose,
                onValueChange = { if (it.length <= BEHAVIOUR_TEXT_MAX) purpose = it },
                label = stringResource(R.string.behaviour_export_purpose),
                required = true,
                error = if (missing) stringResource(R.string.behaviour_error_purpose) else null,
            )
            problem?.let { MbBanner(kind = MbBannerKind.Error, text = behaviourProblemText(it)) }
            MbButton(
                text = stringResource(R.string.behaviour_action_export),
                icon = R.drawable.ic_download,
                size = MbButtonSize.Wide,
                loading = busy,
                onClick = {
                    missing = purpose.isBlank()
                    if (missing) return@MbButton
                    busy = true
                    problem = null
                    scope.launch {
                        try {
                            shareCsv(context, fileName, api.export(filter, purpose.trim()))
                            onDismiss()
                        } catch (e: CancellationException) {
                            throw e
                        } catch (e: ProblemException) {
                            problem = e.problem
                        } finally {
                            busy = false
                        }
                    }
                },
            )
        }
    }
}

// shortcut: the CSV travels as shared text (no FileProvider in the app yet); upgrade to a file Uri when one is added.
private fun shareCsv(context: Context, fileName: String, csv: String) {
    val send = Intent(Intent.ACTION_SEND).apply {
        type = "text/csv"
        putExtra(Intent.EXTRA_TEXT, csv)
        putExtra(Intent.EXTRA_SUBJECT, fileName)
        putExtra(Intent.EXTRA_TITLE, fileName)
    }
    context.startActivity(Intent.createChooser(send, fileName))
}
