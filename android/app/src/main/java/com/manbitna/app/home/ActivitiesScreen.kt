package com.manbitna.app.home

import androidx.compose.runtime.DisposableEffect
import com.manbitna.app.api.NextSteps
import androidx.compose.runtime.LaunchedEffect
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.manbitna.app.R
import com.manbitna.app.api.ActivitiesApi
import com.manbitna.app.api.ActivityChoice
import com.manbitna.app.api.ActivityDetail
import com.manbitna.app.api.ActivityInput
import com.manbitna.app.api.ActivityOptions
import com.manbitna.app.api.ActivityStudent
import com.manbitna.app.api.ActivitySummary
import com.manbitna.app.api.ProblemException
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbTimePicker
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTabItem
import com.manbitna.app.ui.components.MbTabs
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.components.MbViewTabs
import com.manbitna.app.ui.components.monthStyleOf
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.foldedContains
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.timeRange
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

private sealed interface ActivityMode {
    data object List : ActivityMode
    data object New : ActivityMode
    data class Detail(val id: String) : ActivityMode
    data class Edit(val id: String) : ActivityMode
}

/** School activities (047 US1, US3): the direction's list, the form and one activity's page. */
@Composable
internal fun ActivitiesScreen(
    api: ActivitiesApi,
    canPhones: Boolean,
    today: LocalDate,
    monthNames: String?,
    onBack: (() -> Unit)?,
    modifier: Modifier = Modifier,
    onOpenConversation: (String) -> Unit = {},
    /** The activity a notification opens on. */
    openId: String? = null,
    /** Opens the pupil's family tab, for a pupil without a verified guardian (FR-033). */
    onManageGuardians: ((studentId: String) -> Unit)? = null,
) {
    var mode by remember(openId) { mutableStateOf(openId?.let { ActivityMode.Detail(it) } ?: ActivityMode.List) }
    var version by rememberKept("activities-version") { mutableIntStateOf(0) }
    var notice by remember { mutableStateOf<Int?>(null) }
    // The activity just published, whose next steps are still proposed (FR-019).
    var proposing by remember { mutableStateOf<String?>(null) }
    fun published(id: String, message: Int?) {
        if (message == R.string.activities_notice_published) proposing = id
    }
    // The form holds something not saved: leaving it asks first.
    var unsaved by remember { mutableStateOf(false) }
    var leaving by remember { mutableStateOf(false) }
    AskBeforeLeaving { unsaved }
    // Inside the page, back goes one step: form to activity, activity to list.
    val leave = {
        mode = when (val m = mode) {
            is ActivityMode.Edit -> ActivityMode.Detail(m.id)
            else -> ActivityMode.List
        }
    }
    val up = { if (unsaved) leaving = true else leave() }
    BackHandler(mode != ActivityMode.List, up)
    Column(modifier.fillMaxSize()) {
        // The frame draws no header here: the list's «new» action sits in this one.
        MbTopBar(
            title = stringResource(
                when (mode) {
                    ActivityMode.New -> R.string.activities_new
                    is ActivityMode.Edit -> R.string.activities_edit
                    else -> R.string.activities_title
                },
            ),
            onBack = if (mode != ActivityMode.List) up else onBack,
            actions = if (mode != ActivityMode.List) null else {
                { MbIconButton(R.drawable.ic_plus, stringResource(R.string.activities_new), { notice = null; mode = ActivityMode.New }) }
            },
        )
        notice?.let { MbBanner(MbBannerKind.Success, stringResource(it), Modifier.padding(LocalMbSpacing.current.s4), onClose = { notice = null }) }
        when (val m = mode) {
            ActivityMode.List -> ActivityList(api, version, today, monthNames) {
                notice = null; mode = ActivityMode.Detail(it)
            }
            ActivityMode.New -> Loaded("activity-options", { api.options() }) { options, _ ->
                NoPull()
                ActivityForm(api, options, null, today, monthNames, { unsaved = it }) { id, message ->
                    version++; notice = message; published(id, message); mode = ActivityMode.Detail(id)
                }
            }
            is ActivityMode.Edit -> Loaded(m.id to "activity-edit", { api.options() to api.detail(m.id) }) { (options, detail), _ ->
                NoPull()
                ActivityForm(api, options, detail, today, monthNames, { unsaved = it }) { id, message ->
                    version++; notice = message; published(id, message); mode = ActivityMode.Detail(id)
                }
            }
            is ActivityMode.Detail -> Loaded(Triple("activity", m.id, version), { api.detail(m.id) }) { detail, reload ->
                ActivityPage(
                    api, detail, canPhones, today, monthNames,
                    onEdit = { notice = null; mode = ActivityMode.Edit(m.id) },
                    onChanged = { message -> notice = message; published(m.id, message); version++; reload() },
                    onDiscarded = { version++; notice = R.string.activities_notice_discarded; mode = ActivityMode.List },
                    onOpenConversation = onOpenConversation,
                    onManageGuardians = onManageGuardians,
                )
            }
        }
    }
    if (leaving) {
        MbDialog(
            title = stringResource(R.string.activities_leave_title), body = "",
            confirmLabel = stringResource(R.string.activities_leave_discard), cancelLabel = stringResource(R.string.activities_leave_keep),
            onConfirm = { leaving = false; leave() }, onDismiss = { leaving = false }, destructive = true,
        )
    }
    proposing?.let { id ->
        NextStepsSheet(api, id, onClose = { proposing = null }) {
            proposing = null
            notice = R.string.activities_notice_sent
            version++
        }
    }
}

/** The step proposed after publishing: nothing is sent until «send», and «later» leaves it all. */
@Composable
private fun NextStepsSheet(api: ActivitiesApi, id: String, onClose: () -> Unit, onDone: () -> Unit) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var steps by remember { mutableStateOf<NextSteps?>(null) }
    var invite by rememberSaveable { mutableStateOf(true) }
    var ask by rememberSaveable { mutableStateOf(true) }
    var supervisors by rememberSaveable { mutableStateOf(true) }
    // Off unless the person wants it: it puts families in one room (FR-020).
    var families by rememberSaveable { mutableStateOf(false) }
    var sending by remember { mutableStateOf(false) }
    fun failed(e: Exception) {
        val problem = (e as? ProblemException)?.problem
        Toast.makeText(context, problem?.errors?.values?.firstOrNull() ?: problem?.title.orEmpty(), Toast.LENGTH_LONG).show()
    }
    LaunchedEffect(id) {
        try {
            steps = api.nextSteps(id)
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            failed(e)
            onClose()
        }
    }
    val found = steps ?: return
    if (found.invite == 0 && found.ask == 0 && !found.supervisorsGroup && !found.familiesGroup) return

    @Composable
    fun without(count: Int) {
        if (count > 0) {
            BasicText(
                stringResource(R.string.activities_next_without_app, count),
                style = LocalMbType.current.caption.copy(color = LocalMbColors.current.fg2),
            )
        }
    }
    MbBottomSheet(onDismiss = onClose, title = stringResource(R.string.activities_next_title)) {
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            if (found.invite > 0) {
                MbCheckbox(invite, { invite = it }, stringResource(R.string.activities_next_invite, found.invite))
                without(found.inviteUnreachable)
            }
            if (found.ask > 0) {
                MbCheckbox(ask, { ask = it }, stringResource(R.string.activities_next_ask, found.ask))
                without(found.askUnreachable)
            }
            if (found.supervisorsGroup) MbCheckbox(supervisors, { supervisors = it }, stringResource(R.string.activities_next_group_supervisors))
            if (found.familiesGroup) {
                MbCheckbox(families, { families = it }, stringResource(R.string.activities_next_group_families))
                BasicText(stringResource(R.string.activities_next_group_families_help), style = LocalMbType.current.caption.copy(color = LocalMbColors.current.fg2))
            }
            MbButtonRow { button ->
                MbButton(stringResource(R.string.activities_next_later), onClose, button, variant = MbButtonVariant.Secondary, enabled = !sending)
                MbButton(stringResource(R.string.activities_next_send), {
                    sending = true
                    scope.launch {
                        try {
                            api.runNext(
                                id, invite && found.invite > 0, ask && found.ask > 0,
                                supervisors && found.supervisorsGroup, families && found.familiesGroup,
                            )
                            onDone()
                        } catch (c: CancellationException) {
                            throw c
                        } catch (e: Exception) {
                            failed(e)
                            sending = false
                        }
                    }
                }, button, loading = sending, enabled = !sending)
            }
        }
    }
}

@Composable
private fun stateChip(a: ActivitySummary): MbDataChip = when (a.state) {
    "draft" -> MbDataChip(MbStatusKind.Neutral, stringResource(R.string.activities_state_draft))
    "past" -> MbDataChip(MbStatusKind.Neutral, stringResource(R.string.activities_state_past))
    "cancelled" -> MbDataChip(MbStatusKind.Absent, stringResource(R.string.activities_state_cancelled))
    else -> if ((a.unanswered ?: 0) > 0) MbDataChip(MbStatusKind.Late, stringResource(R.string.activities_state_waiting))
    else MbDataChip(MbStatusKind.Present, stringResource(R.string.activities_state_published))
}

@Composable
private fun ActivityList(
    api: ActivitiesApi,
    version: Int,
    today: LocalDate,
    monthNames: String?,
    onOpen: (String) -> Unit,
) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val data = rememberKept("activities-data", api) { DataList(api::browse) }
    androidx.compose.runtime.LaunchedEffect(version) { if (version > 0) data.load() }
    val rows = data.page.items.map { a ->
        val confirmed = a.agreed?.takeIf { a.state != "draft" }
            ?.let { stringResource(R.string.activities_confirmed_of, isolate(digits.format(it)), isolate(digits.format(a.invited))) }
        MbDataRow(
            id = a.id,
            title = a.name,
            second = listOfNotNull(schoolDates().day(a.day), a.place, confirmed).joinToString(" · "),
            chip = stateChip(a),
        )
    }
    val views = data.page.views.map { (key, count) ->
        val label = when (key) {
            "drafts" -> R.string.activities_view_drafts
            "past" -> R.string.activities_view_past
            else -> R.string.activities_view_upcoming
        }
        MbViewTab(key, stringResource(label), count)
    }
    Column(Modifier.fillMaxSize()) {
        DataListView(
            name = "activities-list",
            list = data,
            rows = rows,
            printTitle = stringResource(R.string.activities_title),
            emptyText = stringResource(R.string.activities_empty),
            print = api::printList,
            modifier = Modifier.weight(1f).padding(top = space.s2),
            views = views,
            searchLabel = stringResource(R.string.activities_search),
            onOpen = { onOpen(it.id) },
        )
    }
}

/** The checkboxes of a long list: the chosen ones first and always shown, the rest matching the search. */
private fun shown(all: List<ActivityChoice>, chosen: Set<String>, query: String): List<ActivityChoice> =
    all.filter { it.id in chosen || foldedContains(it.name, query) }.sortedBy { it.id !in chosen }

private fun toggle(set: ArrayList<String>, id: String, on: Boolean): ArrayList<String> =
    ArrayList(if (on) set + id else set - id)

@Composable
internal fun ActivityForm(
    api: ActivitiesApi,
    options: ActivityOptions,
    existing: ActivityDetail?,
    today: LocalDate,
    monthNames: String?,
    /** Whether the form holds something not saved yet. */
    onUnsaved: (Boolean) -> Unit = {},
    onDone: (id: String, message: Int) -> Unit,
) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    // One id for one new activity: a second send after a lost answer creates nothing twice.
    val clientId = rememberSaveable { existing?.summary?.id ?: UUID.randomUUID().toString() }
    var created by rememberSaveable { mutableStateOf(existing != null) }
    val published = existing?.summary?.state == "published"
    var name by rememberSaveable { mutableStateOf(existing?.summary?.name.orEmpty()) }
    var place by rememberSaveable { mutableStateOf(existing?.summary?.place.orEmpty()) }
    var day by rememberSaveable { mutableStateOf(existing?.summary?.day.orEmpty()) }
    var starts by rememberSaveable { mutableStateOf(existing?.starts.orEmpty()) }
    var ends by rememberSaveable { mutableStateOf(existing?.ends.orEmpty()) }
    var description by rememberSaveable { mutableStateOf(existing?.description.orEmpty()) }
    var bring by rememberSaveable { mutableStateOf(existing?.bring.orEmpty()) }
    var consent by rememberSaveable { mutableStateOf(existing?.consentRequired ?: true) }
    var replyBy by rememberSaveable { mutableStateOf(existing?.replyBy.orEmpty()) }
    var groups by rememberSaveable { mutableStateOf(ArrayList<String>()) }
    var students by rememberSaveable { mutableStateOf(ArrayList(existing?.students?.map { it.id }.orEmpty())) }
    var supervisors by rememberSaveable { mutableStateOf(ArrayList(existing?.supervisors?.map { it.personId }.orEmpty())) }
    var studentQuery by rememberSaveable { mutableStateOf("") }
    var supervisorQuery by rememberSaveable { mutableStateOf("") }
    var errors by remember { mutableStateOf<Map<String, String>>(emptyMap()) }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    var saving by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val typed = listOf(
        name, place, day, starts, ends, description, bring, consent, replyBy, groups.sorted(), students.sorted(), supervisors.sorted(),
    ).toString()
    val untouched = rememberSaveable { typed }
    LaunchedEffect(typed) { onUnsaved(typed != untouched) }
    DisposableEffect(Unit) { onDispose { onUnsaved(false) } }

    fun send(publish: Boolean) {
        saving = true; failure = null; errors = emptyMap()
        scope.launch {
            try {
                val input = ActivityInput(
                    clientId, name, place, day, starts, ends, description, bring, consent,
                    replyBy.ifEmpty { null }.takeIf { consent }, groups.toSet(), students.toSet(), supervisors.toSet(),
                )
                if (created) api.update(clientId, input) else api.create(input)
                created = true
                if (publish) api.publish(clientId)
                onDone(
                    clientId,
                    when {
                        publish -> R.string.activities_notice_published
                        published -> R.string.activities_notice_changed
                        else -> R.string.activities_notice_saved
                    },
                )
            } catch (c: CancellationException) {
                throw c
            } catch (e: ProblemException) {
                if (e.problem.errors.isNotEmpty()) errors = e.problem.errors else failure = e
            } catch (e: Exception) {
                failure = e
            }
            saving = false
        }
    }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        if (published) item { MbBanner(MbBannerKind.Info, stringResource(R.string.activities_edit_published_help)) }
        item { MbTextField(name, { name = it.take(120); errors -= "name" }, stringResource(R.string.activities_name), error = errors["name"], required = true) }
        item { MbTextField(place, { place = it.take(120); errors -= "place" }, stringResource(R.string.activities_place), error = errors["place"], required = true) }
        item {
            MbDatePicker(
                stringResource(R.string.activities_day), runCatching { LocalDate.parse(day) }.getOrNull(), { day = it.toString(); errors -= "day" },
                today = today, monthStyle = monthStyleOf(monthNames), error = errors["day"],
            )
        }
        item { MbTimePicker(stringResource(R.string.activities_starts), starts, { starts = it; errors = errors - "starts" - "ends" }, error = errors["starts"], required = true) }
        item { MbTimePicker(stringResource(R.string.activities_ends), ends, { ends = it; errors -= "ends" }, error = errors["ends"], required = true) }
        item { MbTextArea(description, { description = it; errors -= "description" }, stringResource(R.string.activities_description), maxChars = 2000, error = errors["description"]) }
        item { MbTextArea(bring, { bring = it; errors -= "bring" }, stringResource(R.string.activities_bring), maxChars = 280, error = errors["bring"]) }

        item { MbSectionHeader(stringResource(R.string.activities_section_students), count = students.size.takeIf { it > 0 }?.let(digits::format)) }
        errors["students"]?.let { item { MbBanner(MbBannerKind.Error, it) } }
        items(options.groups, key = { "g" + it.id }) { g ->
            MbCheckbox(g.id in groups, { groups = toggle(groups, g.id, it); errors -= "students" }, "${g.name} · ${isolate(digits.format(g.detail))}")
        }
        item { MbSearchField(studentQuery, { studentQuery = it }, stringResource(R.string.activities_search_students)) }
        // A school's pupils are many: the chosen ones, and those the search finds.
        items(shown(options.students, students.toSet(), studentQuery).filter { it.id in students || studentQuery.isNotBlank() }, key = { "s" + it.id }) { s ->
            MbCheckbox(s.id in students, { students = toggle(students, s.id, it); errors -= "students" }, listOf(s.name, s.detail).filter(String::isNotEmpty).joinToString(" · "))
        }

        item { MbSectionHeader(stringResource(R.string.activities_section_supervisors), count = supervisors.size.takeIf { it > 0 }?.let(digits::format)) }
        errors["supervisors"]?.let { item { MbBanner(MbBannerKind.Error, it) } }
        item { MbSearchField(supervisorQuery, { supervisorQuery = it }, stringResource(R.string.activities_search_supervisors)) }
        items(shown(options.supervisors, supervisors.toSet(), supervisorQuery).filter { it.id in supervisors || supervisorQuery.isNotBlank() }, key = { "p" + it.id }) { p ->
            MbCheckbox(p.id in supervisors, { supervisors = toggle(supervisors, p.id, it); errors -= "supervisors" }, "${p.name} · ${p.detail}")
        }

        item { MbSectionHeader(stringResource(R.string.activities_section_replies)) }
        item {
            Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
                MbCheckbox(consent, { consent = it; errors -= "reply_by" }, stringResource(R.string.activities_consent_required))
                BasicText(stringResource(R.string.activities_consent_help), style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2))
            }
        }
        if (consent) item {
            MbDatePicker(
                stringResource(R.string.activities_reply_by), runCatching { LocalDate.parse(replyBy) }.getOrNull(), { replyBy = it.toString(); errors -= "reply_by" },
                today = today, monthStyle = monthStyleOf(monthNames), error = errors["reply_by"],
            )
        }
        if (errors.isNotEmpty()) item { MbBanner(MbBannerKind.Error, stringResource(R.string.activities_error_check)) }
        failure?.let { item { MbBanner(MbBannerKind.Error, failureText(it)) } }
        if (published) {
            item { MbButton(stringResource(R.string.activities_save_changes), { send(false) }, Modifier.fillMaxWidth(), loading = saving, enabled = !saving) }
        } else {
            item {
                MbButtonRow { button ->
                    MbButton(stringResource(R.string.activities_save_draft), { send(false) }, button, variant = MbButtonVariant.Secondary, enabled = !saving)
                    MbButton(stringResource(R.string.activities_publish), { send(true) }, button, loading = saving, enabled = !saving)
                }
            }
        }
    }
}

@Composable
private fun answerChip(answer: String): MbDataChip = when (answer) {
    "agree" -> MbDataChip(MbStatusKind.Present, stringResource(R.string.activities_answer_agreed))
    "decline" -> MbDataChip(MbStatusKind.Absent, stringResource(R.string.activities_answer_declined))
    "not_asked" -> MbDataChip(MbStatusKind.Neutral, stringResource(R.string.activities_not_asked))
    else -> MbDataChip(MbStatusKind.Unmarked, stringResource(R.string.activities_answer_none))
}

@Composable
private fun ActivityPage(
    api: ActivitiesApi,
    detail: ActivityDetail,
    canPhones: Boolean,
    today: LocalDate,
    monthNames: String?,
    onEdit: () -> Unit,
    onChanged: (Int?) -> Unit,
    onDiscarded: () -> Unit,
    onOpenConversation: (String) -> Unit,
    onManageGuardians: ((studentId: String) -> Unit)? = null,
) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val a = detail.summary
    var tab by rememberSaveable { mutableStateOf("students") }
    var view by rememberSaveable { mutableStateOf("all") }
    var query by rememberSaveable { mutableStateOf("") }
    var recording by remember { mutableStateOf<ActivityStudent?>(null) }
    var printing by remember { mutableStateOf(false) }
    var discarding by remember { mutableStateOf(false) }
    var cancelling by remember { mutableStateOf(false) }
    val printName = stringResource(R.string.activities_print)

    fun act(block: suspend () -> Unit) {
        scope.launch {
            try {
                block()
            } catch (c: CancellationException) {
                throw c
            } catch (e: Exception) {
                val problem = (e as? ProblemException)?.problem
                Toast.makeText(context, problem?.errors?.values?.firstOrNull() ?: problem?.title.orEmpty(), Toast.LENGTH_LONG).show()
            }
        }
    }

    val answered: (ActivityStudent) -> Boolean = {
        when (view) {
            "agreed" -> it.answer == "agree"
            "declined" -> it.answer == "decline"
            "unanswered" -> it.answer == "none"
            else -> true
        }
    }
    val listed = detail.students.filter { foldedContains(it.name, query) && answered(it) }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
                BasicText(a.name, Modifier.semantics { heading() }, style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg))
                BasicText(
                    "${schoolDates().day(a.day)} · ${timeRange(detail.starts, detail.ends, digits)} · ${a.place}",
                    style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg2),
                )
                stateChip(a).let { MbStatusChip(it.kind, it.label) }
            }
        }
        detail.cancelReason?.let { item { MbBanner(MbBannerKind.Warning, stringResource(R.string.activities_cancelled_banner, it)) } }
        if (a.state == "draft") item { MbBanner(MbBannerKind.Info, stringResource(R.string.activities_draft_banner)) }
        item {
            val remindLabel = stringResource(R.string.activities_remind)
            val discardLabel = stringResource(R.string.activities_discard)
            val cancelLabel = stringResource(R.string.activities_cancel)
            val remind = {
                act {
                    val count = api.remind(a.id, null)
                    Toast.makeText(context, context.getString(R.string.activities_notice_reminded, count), Toast.LENGTH_LONG).show()
                    onChanged(null)
                }
            }
            MbButtonRow(
                more = buildList {
                    if (detail.canInvite && detail.canRemind) add(MbDataAction(remindLabel, R.drawable.ic_bell) { remind() })
                    if (a.state == "draft") add(MbDataAction(discardLabel, R.drawable.ic_x, danger = true) { discarding = true })
                    if (detail.canChange) add(MbDataAction(cancelLabel, R.drawable.ic_x, danger = true) { cancelling = true })
                },
            ) { button ->
                if (a.state == "draft" || detail.canChange) {
                    MbButton(stringResource(R.string.activities_edit), onEdit, button, variant = MbButtonVariant.Secondary)
                }
                if (a.state == "draft") {
                    MbButton(stringResource(R.string.activities_publish), { act { api.publish(a.id); onChanged(R.string.activities_notice_published) } }, button)
                } else if (detail.canInvite) {
                    MbButton(stringResource(R.string.activities_invite), {
                        act {
                            val count = api.invite(a.id)
                            Toast.makeText(context, context.getString(R.string.activities_notice_invited, count), Toast.LENGTH_LONG).show()
                            onChanged(null)
                        }
                    }, button)
                } else if (detail.canRemind) {
                    MbButton(remindLabel, { remind() }, button, variant = MbButtonVariant.Tinted, icon = R.drawable.ic_bell)
                }
            }
        }
        item {
            MbTabs(
                listOf(
                    MbTabItem("students", stringResource(R.string.activities_tab_students), a.invited),
                    MbTabItem("supervisors", stringResource(R.string.activities_tab_supervisors), detail.supervisors.size),
                    MbTabItem("conversation", stringResource(R.string.activities_tab_conversation)),
                    MbTabItem("details", stringResource(R.string.activities_tab_details)),
                ),
                tab, { tab = it },
            )
        }
        when (tab) {
            "students" -> {
                if (detail.consentRequired) item {
                    fun count(answer: String) = detail.students.count { it.answer == answer }
                    MbViewTabs(
                        listOf(
                            MbViewTab("all", stringResource(R.string.activities_view_all), detail.students.size),
                            MbViewTab("agreed", stringResource(R.string.activities_answer_agreed), count("agree")),
                            MbViewTab("declined", stringResource(R.string.activities_answer_declined), count("decline")),
                            MbViewTab("unanswered", stringResource(R.string.activities_answer_none), count("none")),
                        ),
                        view, { view = it },
                    )
                }
                item {
                    Row(verticalAlignment = Alignment.Bottom) {
                        MbSearchField(query, { query = it }, stringResource(R.string.activities_search_students), Modifier.weight(1f))
                        MbIconButton(R.drawable.ic_printer, printName, { printing = true })
                    }
                }
                if (listed.isEmpty()) item { MbEmptyState(stringResource(R.string.activities_no_students)) }
                items(listed, key = { it.id }) { s ->
                    val dates = schoolDates()
                    val who = when {
                        s.noGuardian -> stringResource(R.string.activities_no_guardian)
                        s.adult -> stringResource(R.string.activities_adult)
                        else -> s.guardian
                    }
                    MbListRow(
                        primary = s.name,
                        secondary = listOfNotNull(s.birthDate?.let { dates.date(it) }, s.group.ifEmpty { null }, who).joinToString(" · "),
                        trailing = { answerChip(s.answer).let { MbStatusChip(it.kind, it.label) } },
                        onClick = { recording = s },
                        dataRow = true,
                    )
                }
            }
            "supervisors" -> {
                if (detail.canAsk) item {
                    MbButton(stringResource(R.string.activities_ask), {
                        act {
                            val count = api.ask(a.id)
                            Toast.makeText(context, context.getString(R.string.activities_notice_asked, count), Toast.LENGTH_LONG).show()
                            onChanged(null)
                        }
                    }, Modifier.fillMaxWidth(), icon = R.drawable.ic_bell)
                }
                if (detail.supervisors.any { it.clashes.isNotEmpty() }) item { MbBanner(MbBannerKind.Warning, stringResource(R.string.activities_clash_banner)) }
                if (detail.supervisors.isEmpty()) item { MbEmptyState(stringResource(R.string.activities_no_supervisors)) }
                items(detail.supervisors, key = { it.id }) { p ->
                    val clash = p.clashes.takeIf { it.isNotEmpty() }?.let { stringResource(R.string.activities_clash) + " " + isolate(digits.format(it.joinToString("، "))) }
                    val (kind, label) = when (p.reply) {
                        "accepted" -> MbStatusKind.Present to R.string.activities_reply_accepted
                        "declined" -> MbStatusKind.Absent to R.string.activities_reply_declined
                        else -> if (p.asked) MbStatusKind.Unmarked to R.string.activities_reply_none
                        else MbStatusKind.Neutral to R.string.activities_reply_not_asked
                    }
                    fun record(accepted: Boolean) = act {
                        api.recordReply(a.id, UUID.randomUUID().toString(), p.id, accepted)
                        onChanged(R.string.activities_notice_answered)
                    }
                    val write = com.manbitna.app.conversations.rememberWrite(listOf(p.personId), "staff")
                    Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                        MbListRow(primary = p.name, secondary = listOfNotNull(p.kindLabel, clash).joinToString(" · "), trailing = { MbStatusChip(kind, stringResource(label)) })
                        val open = write[p.personId]
                        if (a.state == "published") {
                            val writeLabel = stringResource(R.string.conversations_write)
                            MbButtonRow(more = listOfNotNull(open?.let { MbDataAction(writeLabel, R.drawable.ic_message_circle, onClick = it) })) { button ->
                                if (p.reply != "declined") {
                                    MbButton(stringResource(R.string.activities_reply_record_decline), { record(false) }, button, variant = MbButtonVariant.Secondary)
                                }
                                if (p.reply != "accepted") {
                                    MbButton(stringResource(R.string.activities_reply_record_accept), { record(true) }, button, variant = MbButtonVariant.Secondary)
                                }
                            }
                        } else open?.let { com.manbitna.app.conversations.WriteButton(it, Modifier.fillMaxWidth()) }
                    }
                }
            }
            "conversation" -> {
                if (!detail.chatEnabled) item { MbBanner(MbBannerKind.Info, stringResource(R.string.activities_group_chat_off)) }
                if (detail.groups.isEmpty() && detail.newGroups.isEmpty() && detail.chatEnabled) item { MbEmptyState(stringResource(R.string.activities_group_none)) }
                items(detail.groups, key = { it.conversationId }) { g ->
                    MbListRow(
                        primary = stringResource(if (g.kind == "supervisors") R.string.activities_group_supervisors else R.string.activities_group_families),
                        secondary = stringResource(R.string.activities_group_members, g.members),
                        onClick = { onOpenConversation(g.conversationId) },
                    )
                }
                items(detail.newGroups) { kind ->
                    MbButton(
                        stringResource(if (kind == "supervisors") R.string.activities_next_group_supervisors else R.string.activities_next_group_families),
                        { act { api.createGroup(a.id, kind); onChanged(null) } },
                        Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary,
                    )
                }
            }
            else -> item {
                val asked = detail.replyBy?.let { stringResource(R.string.activities_reply_before, schoolDates().day(it)) }
                    ?: stringResource(R.string.activities_not_asked)
                MbDetails(
                    listOfNotNull(
                        MbDetailRow(stringResource(R.string.activities_day), schoolDates().day(a.day)),
                        MbDetailRow(stringResource(R.string.activities_time), timeRange(detail.starts, detail.ends, digits), ltrValue = true),
                        MbDetailRow(stringResource(R.string.activities_place), a.place),
                        detail.description?.let { MbDetailRow(stringResource(R.string.activities_description), it) },
                        detail.bring?.let { MbDetailRow(stringResource(R.string.activities_bring), it) },
                        MbDetailRow(stringResource(R.string.activities_consent), asked),
                    ),
                )
            }
        }
    }

    recording?.let { student ->
        AnswerSheet(api, detail, student, onClose = { recording = null }, onManageGuardians = onManageGuardians) { message ->
            recording = null
            onChanged(message)
        }
    }
    if (printing) {
        var invited by rememberSaveable { mutableStateOf(false) }
        var phones by rememberSaveable { mutableStateOf(false) }
        MbBottomSheet(onDismiss = { printing = false }, title = printName) {
            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                MbRadioGroup(
                    listOf(
                        MbOption("participants", stringResource(R.string.activities_print_participants)),
                        MbOption("invited", stringResource(R.string.activities_print_invited)),
                    ),
                    if (invited) "invited" else "participants", { invited = it == "invited" }, stringResource(R.string.activities_print_who),
                )
                if (canPhones) MbCheckbox(phones, { phones = it }, stringResource(R.string.activities_print_phones))
                com.manbitna.app.ui.components.MbSheetButtons(
                    confirm = printName,
                    onCancel = { printing = false },
                    onConfirm = {
                        act {
                            printPdf(context, printName, api.printActivity(a.id, invited, phones))
                            printing = false
                        }
                    },
                )
            }
        }
    }
    if (cancelling) {
        var reason by rememberSaveable { mutableStateOf("") }
        var failure by remember { mutableStateOf<String?>(null) }
        var saving by remember { mutableStateOf(false) }
        val other = stringResource(R.string.activities_error_check)
        MbBottomSheet(onDismiss = { cancelling = false }, title = stringResource(R.string.activities_cancel)) {
            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                BasicText(stringResource(R.string.activities_cancel_effect), style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg))
                MbTextArea(reason, { reason = it }, stringResource(R.string.activities_cancel_reason), maxChars = 280)
                failure?.let { MbBanner(MbBannerKind.Error, it) }
                com.manbitna.app.ui.components.MbSheetButtons(
                    confirm = stringResource(R.string.activities_cancel),
                    danger = true,
                    enabled = reason.isNotBlank() && !saving,
                    loading = saving,
                    onCancel = { cancelling = false },
                    onConfirm = {
                        saving = true; failure = null
                        scope.launch {
                            try {
                                api.cancel(a.id, reason)
                                cancelling = false
                                onChanged(R.string.activities_notice_cancelled)
                            } catch (c: CancellationException) {
                                throw c
                            } catch (e: ProblemException) {
                                failure = e.problem.errors.values.firstOrNull() ?: e.problem.title.ifEmpty { other }
                            } catch (e: Exception) {
                                failure = other
                            }
                            saving = false
                        }
                    },
                )
            }
        }
    }
    if (discarding) {
        MbDialog(
            title = stringResource(R.string.activities_discard),
            body = stringResource(R.string.activities_discard_effect),
            confirmLabel = stringResource(R.string.activities_discard),
            onConfirm = { discarding = false; act { api.discard(a.id); onDiscarded() } },
            onDismiss = { discarding = false },
            destructive = true,
        )
    }
}

/** One family's line: who to call, what they said, and the office's record of it (FR-012). */
@Composable
private fun AnswerSheet(
    api: ActivitiesApi,
    detail: ActivityDetail,
    student: ActivityStudent,
    onClose: () -> Unit,
    onManageGuardians: ((studentId: String) -> Unit)?,
    onDone: (message: Int?) -> Unit,
) {
    val space = LocalMbSpacing.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val clientId = rememberSaveable(student.id) { UUID.randomUUID().toString() }
    var agrees by rememberSaveable(student.id) { mutableStateOf<String?>(null) }
    var guardian by rememberSaveable(student.id) { mutableStateOf(student.guardians.firstOrNull()?.id) }
    var channel by rememberSaveable(student.id) { mutableStateOf("phone") }
    var note by rememberSaveable(student.id) { mutableStateOf("") }
    var failure by remember { mutableStateOf<String?>(null) }
    var saving by remember { mutableStateOf(false) }
    val other = stringResource(R.string.activities_error_check)
    MbBottomSheet(onDismiss = onClose, title = student.name) {
        // The sheet scrolls itself: a lazy list here has no height to measure and crashes.
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            student.guardians.filter { it.phone != null }.forEach { g ->
                MbButton(
                    stringResource(R.string.activities_call, g.name),
                    { context.startActivity(Intent(Intent.ACTION_DIAL, Uri.parse("tel:${g.phone}"))) },
                    Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary, icon = R.drawable.ic_phone,
                )
            }
            if (student.noGuardian && onManageGuardians != null) {
                BasicText(stringResource(R.string.activities_no_guardian), style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg))
                MbButton(stringResource(R.string.presence_manage_guardians), { onClose(); onManageGuardians(student.id) }, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary)
            }
            answerChip(student.answer).let { MbStatusChip(it.kind, it.label) }
            if (detail.canRemind && student.invited && student.answer == "none") {
                MbButton(stringResource(R.string.activities_remind_one), {
                    scope.launch {
                        try {
                            api.remind(detail.summary.id, student.id)
                            onDone(null)
                        } catch (c: CancellationException) {
                            throw c
                        } catch (e: Exception) {
                            failure = (e as? ProblemException)?.problem?.title?.ifEmpty { null } ?: other
                        }
                    }
                }, Modifier.fillMaxWidth(), variant = MbButtonVariant.Tinted, icon = R.drawable.ic_bell)
                failure?.takeIf { !detail.canRecord }?.let { MbBanner(MbBannerKind.Error, it) }
            }
            student.note?.let { said -> BasicText(said, style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg)) }
            if (detail.canRecord) {
                MbRadioGroup(
                        listOf(MbOption("agree", stringResource(R.string.activities_answer_agree)), MbOption("decline", stringResource(R.string.activities_answer_decline))),
                        agrees, { agrees = it }, stringResource(R.string.activities_col_answer),
                    )
                if (!student.adult && student.guardians.isNotEmpty()) {
                    MbRadioGroup(student.guardians.map { MbOption(it.id, it.name) }, guardian, { guardian = it }, stringResource(R.string.activities_col_guardian))
                }
                MbRadioGroup(
                        listOf(MbOption("phone", stringResource(R.string.activities_channel_phone)), MbOption("desk", stringResource(R.string.activities_channel_desk))),
                        channel, { channel = it }, stringResource(R.string.activities_channel),
                    )
                MbTextArea(note, { note = it }, stringResource(R.string.activities_note), maxChars = 280, help = stringResource(R.string.activities_note_help))
                failure?.let { text -> MbBanner(MbBannerKind.Error, text) }
                MbButton(stringResource(R.string.activities_save), {
                        saving = true; failure = null
                        scope.launch {
                            try {
                                api.record(detail.summary.id, clientId, student.id, agrees == "agree", note, guardian.takeUnless { student.adult }, channel)
                                onDone(R.string.activities_notice_answered)
                            } catch (c: CancellationException) {
                                throw c
                            } catch (e: ProblemException) {
                                failure = e.problem.errors.values.firstOrNull() ?: e.problem.title.ifEmpty { other }
                            } catch (e: Exception) {
                                failure = other
                            }
                            saving = false
                        }
                    }, Modifier.fillMaxWidth(), enabled = agrees != null && !saving, loading = saving)
            }
        }
    }
}
