package com.manbitna.app.calendar

import com.manbitna.app.followup.LocalRows
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.ui.components.MbBottomSheet
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTabItem
import com.manbitna.app.ui.components.MbTabs
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.weekdayStringRes
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** US1 Calendar screen: years & terms, holidays/closures (drafts), programmes with teaching days, rooms. */
@Composable
fun CalendarScreen(
    vm: CalendarViewModel,
    source: QueueSource,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    onOpenRoomWeek: ((String) -> Unit)? = null,
    /** 051: one section alone (`years`, `exceptions`, `programmes`, `rooms`); null shows the four as tabs. */
    section: String? = null,
    /** Opens the drafts, chosen and ready to publish (003 FR-025). */
    onPublish: () -> Unit = {},
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var tab by rememberSaveable { mutableStateOf(section ?: "years") }

    LoadEffect("calendar", vm) { if (!vm.loadAll()) markFailed() }

    val tabs = listOf(
        MbTabItem("years", stringResource(R.string.calendar_tab_years)),
        MbTabItem("exceptions", stringResource(R.string.calendar_tab_exceptions)),
        MbTabItem("programmes", stringResource(R.string.calendar_tab_programmes)),
        MbTabItem("rooms", stringResource(R.string.calendar_tab_rooms)),
    )

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = tabs.firstOrNull { it.id == section }?.label ?: stringResource(R.string.calendar_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        if (section == null) MbTabs(tabs = tabs, selectedId = tab, onSelect = { tab = it })

        vm.problem?.let { p ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = p.title,
                onClose = vm::clearProblem,
                closeLabel = stringResource(R.string.action_close),
                modifier = Modifier.padding(space.s4),
            )
        }

        val launch: (suspend () -> Unit) -> Unit = { block -> scope.launch { block() } }
        key(tab) {
            Column(Modifier.weight(1f)) {
                when (tab) {
                    "years" -> YearsAndTermsTab(vm, source, launch)
                    "exceptions" -> ExceptionsTab(vm, source, launch, onPublish)
                    "programmes" -> ProgrammesTab(vm, source, launch)
                    "rooms" -> RoomsTab(vm, source, launch, onOpenRoomWeek)
                }
            }
        }
    }
}

/** One of the calendar's lists: the button above it opens [form] in a sheet. */
@Composable
private fun CalendarList(
    source: QueueSource,
    path: String,
    title: String,
    emptyText: String,
    addLabel: String,
    rows: List<MbDataRow>,
    onAdd: () -> Unit,
    onOpen: ((String) -> Unit)? = null,
) {
    var state by rememberSaveable { mutableStateOf(MbDataViewState()) }
    LocalRows(
        source, path, title, emptyText, rows,
        state = state, onState = { state = it }, onOpen = onOpen,
        header = {
            MbButton(addLabel, onAdd, Modifier.padding(vertical = LocalMbSpacing.current.s3), variant = MbButtonVariant.Secondary, icon = R.drawable.ic_plus)
        },
    )
}

@Composable
private fun FormSheet(title: String, onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) =
    MbBottomSheet(onDismiss = onDismiss, title = title) {
        val space = LocalMbSpacing.current
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s2), content = content)
    }

@Composable
private fun YearsAndTermsTab(vm: CalendarViewModel, source: QueueSource, onLaunch: (suspend () -> Unit) -> Unit) {
    // The year a term is added to, or an empty id for a new year; null is closed.
    var adding by rememberSaveable { mutableStateOf<String?>(null) }
    var label by remember(adding) { mutableStateOf("") }
    var first by remember(adding) { mutableStateOf("") }
    var last by remember(adding) { mutableStateOf("") }
    val errors = vm.problem?.errors.orEmpty()
    val dates = schoolDates()
    val addTerm = stringResource(R.string.calendar_term_add)
    val addYear = stringResource(R.string.calendar_year_add)
    CalendarList(
        source, "/academic-years/print", stringResource(R.string.calendar_tab_years), stringResource(R.string.sched_empty_years), addYear, onAdd = { adding = "" },
        rows = vm.years.flatMap { year ->
            val row = MbDataRow(
                year.id, year.label, stringResource(R.string.calendar_range, dates.date(year.startsOn), dates.date(year.endsOn)), day = year.label,
                button = MbDataAction(addTerm, R.drawable.ic_plus) { adding = year.id },
            )
            listOf(row) + year.terms.map { MbDataRow(it.id, it.label, stringResource(R.string.calendar_range, dates.date(it.startsOn), dates.date(it.endsOn)), day = year.label) }
        },
    )
    adding?.let { year ->
        FormSheet(if (year.isEmpty()) addYear else addTerm, { adding = null }) {
            vm.problem?.let { MbBanner(MbBannerKind.Error, it.title) }
            MbTextField(label, { label = it }, label = stringResource(R.string.calendar_label), error = errors["label"])
            MbDateField(first, { first = it }, label = stringResource(R.string.calendar_first_day), error = errors["starts_on"])
            MbDateField(last, { last = it }, label = stringResource(R.string.calendar_last_day), error = errors["ends_on"])
            MbButton(
                if (year.isEmpty()) addYear else addTerm,
                { onLaunch { if (if (year.isEmpty()) vm.createYear(label, first, last) else vm.createTerm(year, label, first, last)) adding = null } },
                loading = vm.loading,
            )
        }
    }
}

@Composable
private fun ExceptionsTab(vm: CalendarViewModel, source: QueueSource, onLaunch: (suspend () -> Unit) -> Unit, onPublish: () -> Unit) {
    var kind by remember { mutableStateOf("holiday") }
    var label by remember { mutableStateOf("") }
    var startsOn by remember { mutableStateOf("") }
    var endsOn by remember { mutableStateOf("") }
    val errors = vm.problem?.errors.orEmpty()

    var form by rememberSaveable { mutableStateOf(false) }
    val dates = schoolDates()
    val add = stringResource(R.string.calendar_exception_add)
    val publish = stringResource(R.string.changes_preview_action)
    CalendarList(
        source, "/calendar-exceptions/print", stringResource(R.string.calendar_tab_exceptions), stringResource(R.string.sched_empty_exceptions), add, onAdd = { form = true },
        rows = vm.exceptions.map { ex ->
            val chip = when (ex.status) {
                "published" -> MbDataChip(MbStatusKind.Present, stringResource(R.string.calendar_status_published))
                "withdrawn" -> MbDataChip(MbStatusKind.Neutral, stringResource(R.string.calendar_status_withdrawn))
                else -> MbDataChip(MbStatusKind.Late, stringResource(R.string.calendar_status_draft))
            }
            MbDataRow(
                ex.id, ex.label, stringResource(R.string.calendar_range, dates.date(ex.startsOn), dates.date(ex.endsOn)), chip = chip,
                button = if (ex.status == "draft") MbDataAction(publish, R.drawable.ic_check, onClick = onPublish) else null,
            )
        },
    )
    if (form) FormSheet(add, { form = false }) {
        vm.problem?.let { MbBanner(MbBannerKind.Error, it.title) }
        MbSegmented(
            options = listOf(
                MbOption("holiday", stringResource(R.string.calendar_kind_holiday)),
                MbOption("closure", stringResource(R.string.calendar_kind_closure)),
            ),
            selectedId = kind,
            onSelect = { kind = it },
        )
        MbTextField(label, { label = it }, label = stringResource(R.string.calendar_label), error = errors["label"])
        MbDateField(startsOn, { startsOn = it }, label = stringResource(R.string.calendar_first_day), error = errors["starts_on"])
        MbDateField(endsOn, { endsOn = it }, label = stringResource(R.string.calendar_last_day), error = errors["ends_on"])
        MbButton(
            text = stringResource(R.string.calendar_exception_draft),
            onClick = {
                onLaunch {
                    if (vm.draftException(kind, label, startsOn, endsOn, null)) {
                        label = ""
                        startsOn = ""
                        endsOn = ""
                        form = false
                    }
                }
            },
            loading = vm.loading,
        )
    }
}

@Composable
private fun ProgrammesTab(vm: CalendarViewModel, source: QueueSource, onLaunch: (suspend () -> Unit) -> Unit) {
    val space = LocalMbSpacing.current
    var name by remember { mutableStateOf("") }
    var selectedDays by remember { mutableStateOf<Set<Int>>(emptySet()) }
    val errors = vm.problem?.errors.orEmpty()

    var form by rememberSaveable { mutableStateOf(false) }
    CalendarList(
        source, "/programmes/print", stringResource(R.string.calendar_tab_programmes), stringResource(R.string.sched_empty_programmes), stringResource(R.string.calendar_programme_add),
        onAdd = { form = true },
        rows = vm.programmes.map { prog ->
            MbDataRow(
                prog.id, prog.name,
                if (prog.teachingDays == null) stringResource(R.string.calendar_programme_default)
                else prog.effectiveTeachingDays.map { stringResource(weekdayStringRes(it)) }.joinToString("، "),
                chip = if (prog.enabled) null else MbDataChip(MbStatusKind.Neutral, stringResource(R.string.calendar_programme_disabled)),
            )
        },
    )

    // The separate programme form (028 M09): a name and the teaching days, none ticked meaning the school's days.
    if (form) MbBottomSheet(onDismiss = { form = false }, title = stringResource(R.string.calendar_programme_add)) {
    Column(
        modifier = Modifier.padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        MbTextField(name, { name = it }, label = stringResource(R.string.calendar_programme_name), error = errors["name"])
        listOf(7, 1, 2, 3, 4, 5, 6).forEach { day ->
            MbCheckbox(
                checked = day in selectedDays,
                onCheckedChange = { checked ->
                    selectedDays = if (checked) selectedDays + day else selectedDays - day
                },
                label = stringResource(weekdayStringRes(day)),
            )
        }
        MbButton(
            text = stringResource(R.string.calendar_programme_add),
            onClick = {
                onLaunch {
                    val days = if (selectedDays.isEmpty()) null else selectedDays.sorted()
                    if (vm.createProgramme(name, days)) {
                        name = ""
                        selectedDays = emptySet()
                        form = false
                    }
                }
            },
            loading = vm.loading,
        )
    }
    }
}

@Composable
private fun RoomsTab(vm: CalendarViewModel, source: QueueSource, onLaunch: (suspend () -> Unit) -> Unit, onOpenWeek: ((String) -> Unit)? = null) {
    var form by rememberSaveable { mutableStateOf(false) }
    var name by remember(form) { mutableStateOf("") }
    var campus by remember(form, vm.campuses) { mutableStateOf(vm.campuses.singleOrNull()?.id) }
    var archiving by rememberSaveable { mutableStateOf<String?>(null) }
    val add = stringResource(R.string.calendar_room_add)
    val archive = stringResource(R.string.action_archive)
    CalendarList(
        source, "/rooms/print", stringResource(R.string.calendar_tab_rooms), stringResource(R.string.sched_empty_rooms), add, onAdd = { form = true }, onOpen = onOpenWeek,
        rows = vm.rooms.map { room ->
            MbDataRow(
                room.id, room.name,
                chip = if (room.archived) MbDataChip(MbStatusKind.Neutral, stringResource(R.string.calendar_room_archived)) else null,
                menu = if (room.archived) emptyList() else listOf(MbDataAction(archive, R.drawable.ic_inbox) { archiving = room.id }),
            )
        },
    )
    // What keeps the room is said before it is archived (003 FR-027); the row itself opens the room's week.
    vm.rooms.firstOrNull { it.id == archiving }?.let { room ->
        MbDialog(
            title = "${stringResource(R.string.calendar_room_archive_title)} · ${room.name}",
            body = if (room.futureSessions > 0) LocalMbDigits.current.format(stringResource(R.string.calendar_room_archive_used, room.futureSessions))
            else stringResource(R.string.calendar_room_archive_body),
            confirmLabel = archive,
            destructive = true,
            onDismiss = { archiving = null },
            onConfirm = {
                archiving = null
                onLaunch { vm.archiveRoom(room.id) }
            },
        )
    }
    if (form) FormSheet(add, { form = false }) {
        vm.problem?.let { MbBanner(MbBannerKind.Error, it.title) }
        if (vm.campuses.isNotEmpty()) {
            MbSelect(
                options = vm.campuses.map { MbOption(it.id, it.name) }, selectedId = campus, onSelect = { campus = it },
                label = stringResource(R.string.calendar_room_campus), error = vm.problem?.errors.orEmpty()["campus_id"],
            )
        }
        MbTextField(name, { name = it }, label = stringResource(R.string.calendar_room_name), error = vm.problem?.errors.orEmpty()["name"])
        MbButton(add, { onLaunch { if (vm.createRoom(name, campus)) form = false } }, loading = vm.loading)
    }
}
