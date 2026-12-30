package com.manbitna.app.groups

import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.GroupRoster
import com.manbitna.app.api.printBody
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import com.manbitna.app.home.rememberListPrint
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataPhase
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataView
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.foldedContains
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

/** 046: «مجموعاتي», the classes taught today. */
@Composable
internal fun MyGroupsScreen(vm: GroupsViewModel, onOpenGroup: (String) -> Unit, onBack: (() -> Unit)?, modifier: Modifier) {
    val digits = LocalMbDigits.current
    var state by rememberSaveable { mutableStateOf(MbDataViewState()) }
    var printing by remember { mutableStateOf(MbDataViewState()) }
    var attempt by rememberKept("my-groups-attempt") { mutableStateOf(0) }
    var loaded by rememberKept("my-groups", vm) { mutableStateOf<Boolean?>(null) }
    LoadEffect("my-groups", vm, attempt, failed = { loaded == false }) { loaded = vm.loadGroups() }
    val title = stringResource(R.string.groups_teacher_title)
    val printer = rememberListPrint(title) { vm.api.printList("/groups/print", printing.printBody()) }
    val counts = vm.groups.associate { it.id to digits.format(stringResource(R.string.groups_count_plain, it.studentCount)) }
    val rows = vm.groups.filter { foldedContains(it.label, state.q) }
        .map { MbDataRow(it.id, it.label, second = "${it.programmeName} · ${counts.getValue(it.id)}") }
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(title = title, onBack = onBack, backLabel = stringResource(R.string.action_back))
        printer.failure?.let { MbBanner(MbBannerKind.Error, it) }
        MbDataView(
            state = state,
            onStateChange = { state = it },
            rows = rows,
            total = rows.size,
            emptyText = stringResource(R.string.groups_teacher_empty),
            printTitle = title,
            onPrint = { printing = it; printer.print() },
            searchLabel = stringResource(R.string.groups_search_or_teacher),
            phase = when (loaded) {
                null -> MbDataPhase.Loading
                false -> MbDataPhase.Failed
                true -> MbDataPhase.Ready
            },
            onRetry = { attempt++ },
            onOpen = { onOpenGroup(it.id) },
        )
    }
}

/** 046: a teacher's class: names, this month's results, and one behaviour note for the ticked pupils. */
@Composable
internal fun ClassRosterScreen(
    vm: GroupsViewModel,
    groupId: String,
    onBack: (() -> Unit)?,
    modifier: Modifier,
    onOpenStudent: ((String) -> Unit)?,
    onOpenWeek: (() -> Unit)?,
    onAddExtra: (() -> Unit)?,
    onNotice: (() -> Unit)?,
    onRecite: (() -> Unit)?,
    behaviour: BehaviourNotesApi?,
) {
    val space = LocalMbSpacing.current
    val context = LocalContext.current
    var state by rememberSaveable(groupId) { mutableStateOf(MbDataViewState()) }
    var printing by remember { mutableStateOf(MbDataViewState()) }
    var roster by remember(groupId) { mutableStateOf<GroupRoster?>(null) }
    var phase by remember(groupId) { mutableStateOf(MbDataPhase.Loading) }
    var attempt by remember { mutableStateOf(0) }
    var composing by remember { mutableStateOf<List<com.manbitna.app.behaviour.ComposePupil>>(emptyList()) }
    val view = state.view ?: "all"
    val printer = rememberListPrint(stringResource(R.string.groups_roster_title)) {
        vm.api.printList("/groups/$groupId/roster/print", printing.printBody())
    }
    LaunchedEffect(groupId) { vm.loadGroup(groupId, onDate = null, office = false) }
    LaunchedEffect(groupId, view, state.q, attempt) {
        runCatching { vm.api.classRoster(groupId, view, state.q) }
            .onSuccess { roster = it; phase = MbDataPhase.Ready }
            .onFailure { phase = MbDataPhase.Failed }
    }
    val entries = roster?.entries.orEmpty()
    val counts = roster?.views.orEmpty()
    val noteLabel = stringResource(R.string.behaviour_compose_title)
    fun note(ids: Set<String>?) {
        composing = entries.filter { ids == null || it.studentId in ids }.map { com.manbitna.app.behaviour.ComposePupil(it.studentId, it.name) }
    }
    fun noteAction(ids: () -> Set<String>?) = MbDataAction(noteLabel, R.drawable.ic_pencil) { note(ids()) }
    val group = vm.currentGroup?.takeIf { it.id == groupId }

    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(title = group?.label ?: stringResource(R.string.groups_title), onBack = onBack, backLabel = stringResource(R.string.action_back))
        MbDataView(
            state = state,
            onStateChange = { state = it },
            rows = entries.map { entry ->
                MbDataRow(
                    entry.studentId, entry.name,
                    second = listOf(entry.absence, entry.memorization).filter { it.isNotEmpty() }.joinToString(" · "),
                    menu = if (behaviour == null) emptyList() else listOf(noteAction { setOf(entry.studentId) }),
                )
            },
            total = entries.size,
            emptyText = stringResource(R.string.progress_roster_empty),
            printTitle = stringResource(R.string.groups_roster_title),
            onPrint = { printing = it.copy(view = view); printer.print() },
            views = listOf(
                MbViewTab("all", stringResource(R.string.dv_all), counts["all"]),
                MbViewTab("repetition", stringResource(R.string.progress_view_repetition), counts["repetition"]),
                MbViewTab("absent", stringResource(R.string.progress_filter_absent), counts["absent"]),
            ),
            searchLabel = stringResource(R.string.groups_student_search),
            phase = phase,
            onRetry = { phase = MbDataPhase.Loading; attempt++ },
            onOpen = onOpenStudent?.let { open -> { row -> open(row.id) } },
            bulk = if (behaviour == null) emptyList() else listOf(noteAction { state.ids.takeIf { !state.all } }),
            header = {
                Column(Modifier.padding(vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    printer.failure?.let { MbBanner(MbBannerKind.Error, it) }
                    if (group != null) BasicText(
                        listOfNotNull(group.programmeName, group.periodLabel).filter { it.isNotBlank() }.joinToString(" · "),
                        style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg2),
                    )
                    val extra = stringResource(R.string.extra_add_action)
                    val notice = stringResource(R.string.inbox_notice_to_class)
                    MbButtonRow(
                        more = if (group?.archived != false) emptyList() else listOfNotNull(
                            onNotice?.let { MbDataAction(notice, R.drawable.ic_pencil, onClick = it) },
                            onAddExtra?.let { MbDataAction(extra, R.drawable.ic_plus, onClick = it) },
                        ),
                    ) { button ->
                        onOpenWeek?.let { MbButton(stringResource(R.string.subject_timetable_action), it, button, MbButtonVariant.Secondary) }
                        onRecite?.let { MbButton(stringResource(R.string.recitation_title), it, button) }
                    }
                }
            },
        )
    }
    if (behaviour != null && composing.isNotEmpty()) {
        val sentText = stringResource(R.string.behaviour_compose_sent)
        com.manbitna.app.behaviour.BehaviourComposeSheet(
            api = behaviour,
            pupils = composing,
            onDismiss = { composing = emptyList() },
            send = { com.manbitna.app.behaviour.onlineSend(behaviour, it) },
            onDone = {
                composing = emptyList()
                state = state.leaveSelection()
                Toast.makeText(context, sentText, Toast.LENGTH_SHORT).show()
            },
            groupId = groupId,
        )
    }
}
