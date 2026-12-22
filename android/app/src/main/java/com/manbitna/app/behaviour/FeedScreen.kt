package com.manbitna.app.behaviour

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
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
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.BehaviourFilter
import com.manbitna.app.api.BehaviourNote
import com.manbitna.app.api.BehaviourNotePage
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.BehaviourSummary
import com.manbitna.app.api.ProblemException
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.mbCard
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
    } else if (director) {
        FeedScreen(api, timezone, onOpenNote, onBack, modifier)
    } else {
        MyNotesScreen(api, timezone, onOpenNote, onBack, modifier)
    }
}

/** A filter chip of the feed (FR-019). */
internal enum class FeedFilter { All, Unread, Praise, Concern, Incident, FollowUp }

private fun FeedFilter.filter() = when (this) {
    FeedFilter.All -> BehaviourFilter()
    FeedFilter.Unread -> BehaviourFilter(unread = true)
    FeedFilter.Praise -> BehaviourFilter(kind = "praise")
    FeedFilter.Concern -> BehaviourFilter(kind = "concern")
    FeedFilter.Incident -> BehaviourFilter(kind = "incident")
    FeedFilter.FollowUp -> BehaviourFilter(followUp = true)
}

/** Loads pages of notes for one filter; the next page comes when the last row shows. */
internal class NoteListState(private val load: suspend (String?) -> BehaviourNotePage) {
    var items by mutableStateOf<List<BehaviourNote>>(emptyList())
    var summary by mutableStateOf<BehaviourSummary?>(null)
    var next by mutableStateOf<String?>(null)
    var loaded by mutableStateOf(false)
    var problem by mutableStateOf<ApiProblem?>(null)
    private var busy = false

    /** Reads the first page again; what is on screen stays until it arrives (028 FR-036). */
    suspend fun first() {
        problem = null
        fetch(null, replace = true)
    }

    suspend fun more() {
        val cursor = next ?: return
        fetch(cursor, replace = false)
    }

    private suspend fun fetch(cursor: String?, replace: Boolean) {
        if (busy) return
        busy = true
        try {
            val page = load(cursor)
            items = if (replace) page.items else items + page.items
            if (replace) summary = page.summary
            next = page.next
        } catch (e: CancellationException) {
            throw e
        } catch (e: ProblemException) {
            problem = e.problem
        } finally {
            busy = false
            loaded = true
        }
    }
}

@Composable
private fun FeedScreen(api: BehaviourNotesApi, timezone: String?, onOpenNote: (String) -> Unit, onBack: () -> Unit, modifier: Modifier) {
    var filter by rememberSaveable { mutableStateOf(FeedFilter.All) }
    val list = rememberKept("feed", api, filter) { NoteListState { api.list(filter.filter(), it) } }
    var attempt by rememberKept("feed-attempt") { mutableIntStateOf(0) }
    LoadEffect("feed", list, attempt, failed = { list.problem != null }) { list.first() }
    var exporting by remember { mutableStateOf(false) }
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(
            title = stringResource(R.string.behaviour_feed_title),
            onBack = onBack,
            actions = {
                MbIconButton(icon = R.drawable.ic_download, contentDescription = stringResource(R.string.behaviour_action_export), onClick = { exporting = true })
            },
        )
        NoteListContent(
            list = list,
            timezone = timezone,
            onOpenNote = onOpenNote,
            onRetry = { attempt++ },
            showAuthor = true,
            header = {
                list.summary?.let { SummaryRow(it) }
                FilterRow(filter) { filter = it }
            },
        )
    }
    if (exporting) ExportSheet(api, filter.filter(), onDismiss = { exporting = false })
}

/** The list with its states; [header] scrolls with the rows. */
@Composable
internal fun NoteListContent(
    list: NoteListState,
    timezone: String?,
    onOpenNote: (String) -> Unit,
    onRetry: () -> Unit,
    showAuthor: Boolean,
    modifier: Modifier = Modifier,
    header: @Composable () -> Unit = {},
) {
    val space = LocalMbSpacing.current
    LazyColumn(modifier.fillMaxSize()) {
        item(key = "header") { Column(verticalArrangement = Arrangement.spacedBy(space.s3)) { header() } }
        when {
            !list.loaded -> item(key = "loading") { MbSkeleton(rows = 4, modifier = Modifier.padding(space.s4)) }
            list.problem != null && list.items.isEmpty() -> item(key = "problem") {
                MbEmptyState(
                    text = behaviourProblemText(list.problem!!),
                    actionLabel = stringResource(R.string.sync_retry),
                    onAction = onRetry,
                    modifier = Modifier.padding(space.s4),
                )
            }
            list.items.isEmpty() -> item(key = "empty") { MbEmptyState(text = stringResource(R.string.behaviour_feed_empty), modifier = Modifier.padding(space.s4)) }
            else -> itemsIndexed(list.items, key = { _, n -> n.id }) { i, note ->
                NoteRow(note, timezone, showAuthor, { onOpenNote(note.id) }, Modifier.padding(start = space.s4, end = space.s4, top = space.s2))
                if (i == list.items.lastIndex && list.next != null) LaunchedEffect(list.next) { list.more() }
            }
        }
        item(key = "end") { Spacer(Modifier.height(space.s6)) }
    }
}

/** The feed's figures (FR-019): unread, incidents waiting for the direction, follow-ups due. */
@Composable
internal fun SummaryRow(summary: BehaviourSummary) {
    val space = LocalMbSpacing.current
    Row(
        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(start = space.s4, end = space.s4, top = space.s3),
        horizontalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        Figure(stringResource(R.string.behaviour_feed_summary_unread), summary.unread)
        Figure(stringResource(R.string.behaviour_feed_summary_incidents), summary.incidents)
        Figure(stringResource(R.string.behaviour_feed_summary_follow_ups), summary.followUpsDue)
    }
}

@Composable
private fun Figure(label: String, value: Int) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(Modifier.mbCard().padding(horizontal = space.s3, vertical = space.s2).semantics(mergeDescendants = true) {}) {
        BasicText(LocalMbDigits.current.format(value.toString()), style = type.title.copy(color = colors.fg))
        BasicText(label, style = type.caption.copy(color = colors.fg2), maxLines = 2)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun FilterRow(selected: FeedFilter, onSelect: (FeedFilter) -> Unit) {
    val space = LocalMbSpacing.current
    FlowRow(
        Modifier.fillMaxWidth().padding(horizontal = space.s4),
        horizontalArrangement = Arrangement.spacedBy(space.s2),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        FeedFilter.entries.forEach { f ->
            val (label, icon) = when (f) {
                FeedFilter.All -> stringResource(R.string.behaviour_filter_all) to null
                FeedFilter.Unread -> stringResource(R.string.behaviour_filter_unread) to null
                FeedFilter.Praise -> stringResource(R.string.behaviour_kind_praise) to kindIcon("praise")
                FeedFilter.Concern -> stringResource(R.string.behaviour_kind_concern) to kindIcon("concern")
                FeedFilter.Incident -> stringResource(R.string.behaviour_kind_incident) to kindIcon("incident")
                FeedFilter.FollowUp -> stringResource(R.string.behaviour_filter_follow_up) to null
            }
            SelectChip(label, selected == f, { onSelect(f) }, icon = icon, role = Role.RadioButton)
        }
    }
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
                note.followUpOn?.let { stringResource(R.string.behaviour_state_follow_up, followUpDay(it)) },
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
