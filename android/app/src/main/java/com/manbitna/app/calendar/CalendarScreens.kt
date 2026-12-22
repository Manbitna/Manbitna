package com.manbitna.app.calendar

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbBottomSheet
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTabItem
import com.manbitna.app.ui.components.MbTabs
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.weekdayStringRes
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** US1 Calendar screen: years & terms, holidays/closures (drafts), programmes with teaching days, rooms. */
@Composable
fun CalendarScreen(
    vm: CalendarViewModel,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    onOpenRoomWeek: ((String) -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var tab by rememberSaveable { mutableStateOf("years") }

    LoadEffect("calendar", vm) { if (!vm.loadAll()) markFailed() }

    val tabs = listOf(
        MbTabItem("years", stringResource(R.string.calendar_tab_years)),
        MbTabItem("exceptions", stringResource(R.string.calendar_tab_exceptions)),
        MbTabItem("programmes", stringResource(R.string.calendar_tab_programmes)),
        MbTabItem("rooms", stringResource(R.string.calendar_tab_rooms)),
    )

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.calendar_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        MbTabs(tabs = tabs, selectedId = tab, onSelect = { tab = it })

        vm.problem?.let { p ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = p.title,
                onClose = vm::clearProblem,
                closeLabel = stringResource(R.string.action_close),
                modifier = Modifier.padding(space.s4),
            )
        }

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(bottom = space.s6),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            when (tab) {
                "years" -> YearsAndTermsTab(vm = vm, onLaunch = { block -> scope.launch { block() } })
                "exceptions" -> ExceptionsTab(vm = vm, onLaunch = { block -> scope.launch { block() } })
                "programmes" -> ProgrammesTab(vm = vm, onLaunch = { block -> scope.launch { block() } })
                "rooms" -> RoomsTab(vm = vm, onLaunch = { block -> scope.launch { block() } }, onOpenWeek = onOpenRoomWeek)
            }
        }
    }
}

@Composable
private fun YearsAndTermsTab(vm: CalendarViewModel, onLaunch: (suspend () -> Unit) -> Unit) {
    val space = LocalMbSpacing.current
    var yearLabel by remember { mutableStateOf("") }
    var yearStart by remember { mutableStateOf("") }
    var yearEnd by remember { mutableStateOf("") }
    var termLabel by remember { mutableStateOf("") }
    var termStart by remember { mutableStateOf("") }
    var termEnd by remember { mutableStateOf("") }
    val errors = vm.problem?.errors.orEmpty()

    if (vm.years.isEmpty()) {
        MbEmptyState(text = stringResource(R.string.calendar_tab_years))
    } else {
        vm.years.forEach { year ->
            MbSectionHeader(
                text = year.label,
                count = stringResource(R.string.calendar_range, year.startsOn, year.endsOn),
            )
            if (year.terms.isNotEmpty()) MbListCard(Modifier.padding(horizontal = space.s4)) {
                year.terms.forEachIndexed { i, term ->
                    MbListRow(
                        primary = term.label,
                        secondary = stringResource(R.string.calendar_range, term.startsOn, term.endsOn),
                        icon = R.drawable.ic_calendar, showDivider = i < year.terms.lastIndex,
                    )
                }
            }
            Column(
                modifier = Modifier.padding(horizontal = space.s4),
                verticalArrangement = Arrangement.spacedBy(space.s2),
            ) {
                MbTextField(termLabel, { termLabel = it }, label = stringResource(R.string.calendar_term_add), error = errors["label"])
                MbTextField(termStart, { termStart = it }, label = stringResource(R.string.calendar_first_day), kind = MbFieldKind.Ltr, error = errors["starts_on"])
                MbTextField(termEnd, { termEnd = it }, label = stringResource(R.string.calendar_last_day), kind = MbFieldKind.Ltr, error = errors["ends_on"])
                MbButton(
                    text = stringResource(R.string.calendar_term_add),
                    onClick = {
                        onLaunch {
                            if (vm.createTerm(year.id, termLabel, termStart, termEnd)) {
                                termLabel = ""
                                termStart = ""
                                termEnd = ""
                            }
                        }
                    },
                    loading = vm.loading,
                )
            }
        }
    }

    MbSectionHeader(text = stringResource(R.string.calendar_year_add))
    Column(
        modifier = Modifier.padding(horizontal = space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        MbTextField(yearLabel, { yearLabel = it }, label = stringResource(R.string.calendar_label), error = errors["label"])
        MbTextField(yearStart, { yearStart = it }, label = stringResource(R.string.calendar_first_day), kind = MbFieldKind.Ltr, error = errors["starts_on"])
        MbTextField(yearEnd, { yearEnd = it }, label = stringResource(R.string.calendar_last_day), kind = MbFieldKind.Ltr, error = errors["ends_on"])
        MbButton(
            text = stringResource(R.string.calendar_year_add),
            onClick = {
                onLaunch {
                    if (vm.createYear(yearLabel, yearStart, yearEnd)) {
                        yearLabel = ""
                        yearStart = ""
                        yearEnd = ""
                    }
                }
            },
            loading = vm.loading,
        )
    }
}

@Composable
private fun ExceptionsTab(vm: CalendarViewModel, onLaunch: (suspend () -> Unit) -> Unit) {
    val space = LocalMbSpacing.current
    var kind by remember { mutableStateOf("holiday") }
    var label by remember { mutableStateOf("") }
    var startsOn by remember { mutableStateOf("") }
    var endsOn by remember { mutableStateOf("") }
    val errors = vm.problem?.errors.orEmpty()

    if (vm.exceptions.isNotEmpty()) MbListCard(Modifier.padding(horizontal = space.s4)) {
    vm.exceptions.forEachIndexed { i, ex ->
        val statusRes = when (ex.status) {
            "published" -> R.string.calendar_status_published
            "withdrawn" -> R.string.calendar_status_withdrawn
            else -> R.string.calendar_status_draft
        }
        val chipKind = when (ex.status) {
            "published" -> MbStatusKind.Present
            "draft" -> MbStatusKind.Late
            else -> MbStatusKind.Neutral
        }
        MbListRow(
            primary = ex.label,
            secondary = stringResource(R.string.calendar_range, ex.startsOn, ex.endsOn),
            icon = R.drawable.ic_calendar, showDivider = i < vm.exceptions.lastIndex,
            trailing = { MbStatusChip(kind = chipKind, label = stringResource(statusRes)) },
        )
    }
    }

    MbSectionHeader(text = stringResource(R.string.calendar_exception_add))
    Column(
        modifier = Modifier.padding(horizontal = space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        MbSegmented(
            options = listOf(
                MbOption("holiday", stringResource(R.string.calendar_kind_holiday)),
                MbOption("closure", stringResource(R.string.calendar_kind_closure)),
            ),
            selectedId = kind,
            onSelect = { kind = it },
        )
        MbTextField(label, { label = it }, label = stringResource(R.string.calendar_label), error = errors["label"])
        MbTextField(startsOn, { startsOn = it }, label = stringResource(R.string.calendar_first_day), kind = MbFieldKind.Ltr, error = errors["starts_on"])
        MbTextField(endsOn, { endsOn = it }, label = stringResource(R.string.calendar_last_day), kind = MbFieldKind.Ltr, error = errors["ends_on"])
        MbButton(
            text = stringResource(R.string.calendar_exception_draft),
            onClick = {
                onLaunch {
                    if (vm.draftException(kind, label, startsOn, endsOn, null)) {
                        label = ""
                        startsOn = ""
                        endsOn = ""
                    }
                }
            },
            loading = vm.loading,
        )
    }
}

@Composable
private fun ProgrammesTab(vm: CalendarViewModel, onLaunch: (suspend () -> Unit) -> Unit) {
    val space = LocalMbSpacing.current
    var name by remember { mutableStateOf("") }
    var selectedDays by remember { mutableStateOf<Set<Int>>(emptySet()) }
    val errors = vm.problem?.errors.orEmpty()

    var form by rememberSaveable { mutableStateOf(false) }
    MbSectionHeader(
        text = stringResource(R.string.calendar_tab_programmes),
        actionLabel = stringResource(R.string.calendar_programme_add), onAction = { form = true },
    )
    MbListCard(Modifier.padding(horizontal = space.s4)) {
        vm.programmes.forEachIndexed { i, prog ->
            val dayLabels = prog.effectiveTeachingDays.map { stringResource(weekdayStringRes(it)) }.joinToString("، ")
            MbListRow(
                primary = prog.name,
                secondary = if (prog.teachingDays == null) stringResource(R.string.calendar_programme_default) else dayLabels,
                icon = R.drawable.ic_book_open, showDivider = i < vm.programmes.lastIndex,
                trailing = if (!prog.enabled) {
                    { MbStatusChip(MbStatusKind.Neutral, stringResource(R.string.calendar_programme_disabled)) }
                } else null,
            )
        }
    }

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
private fun RoomsTab(vm: CalendarViewModel, onLaunch: (suspend () -> Unit) -> Unit, onOpenWeek: ((String) -> Unit)? = null) {
    val space = LocalMbSpacing.current
    var roomName by remember { mutableStateOf("") }
    val errors = vm.problem?.errors.orEmpty()

    if (vm.rooms.isNotEmpty()) MbListCard(Modifier.padding(horizontal = space.s4)) {
    vm.rooms.forEachIndexed { i, room ->
        MbListRow(
            primary = room.name, icon = R.drawable.ic_school, showDivider = i < vm.rooms.lastIndex,
            trailing = {
                if (room.archived) {
                    MbStatusChip(MbStatusKind.Neutral, stringResource(R.string.calendar_room_archived))
                } else {
                    Row {
                        onOpenWeek?.let { open ->
                            MbButton(stringResource(R.string.subject_timetable_action), { open(room.id) }, variant = MbButtonVariant.Quiet)
                        }
                        MbButton(
                            text = stringResource(R.string.action_archive),
                            onClick = { onLaunch { vm.archiveRoom(room.id) } },
                            variant = MbButtonVariant.Quiet,
                        )
                    }
                }
            },
        )
    }
    }

    MbSectionHeader(text = stringResource(R.string.calendar_room_add))
    Column(
        modifier = Modifier.padding(horizontal = space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        MbTextField(roomName, { roomName = it }, label = stringResource(R.string.calendar_room_name), error = errors["name"])
        MbButton(
            text = stringResource(R.string.calendar_room_add),
            onClick = {
                onLaunch {
                    if (vm.createRoom(roomName)) roomName = ""
                }
            },
            loading = vm.loading,
        )
    }
}
