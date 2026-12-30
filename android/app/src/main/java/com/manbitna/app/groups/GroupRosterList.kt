package com.manbitna.app.groups

import android.content.res.Resources
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.StudentStatus
import com.manbitna.app.R
import com.manbitna.app.api.RosterEntry
import com.manbitna.app.home.DataList
import com.manbitna.app.home.DataListView
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.SchoolDates
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataFilter
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import org.json.JSONObject

/** The office's roster of one group on the data view (046): current, joining later and left, on a chosen day. */
@Composable
internal fun GroupRosterScreen(
    list: DataList<RosterEntry>,
    title: String,
    onBack: () -> Unit,
    print: suspend (JSONObject) -> ByteArray,
    modifier: Modifier = Modifier,
    onOpenStudent: ((String) -> Unit)? = null,
    onTransfer: (RosterEntry) -> Unit,
    onEnd: (RosterEntry) -> Unit,
    /** 040: the behaviour note for the selected pupils. */
    onNote: ((List<RosterEntry>) -> Unit)? = null,
) {
    val res = LocalContext.current.resources
    val transfer = stringResource(R.string.groups_transfer)
    val end = stringResource(R.string.groups_membership_end)
    val write = com.manbitna.app.conversations.rememberWrite(list.page.items.mapNotNull { it.guardianId }, "guardian")
    val writeLabel = stringResource(R.string.conversations_write_guardian)
    val dates = schoolDates()
    val rows = list.page.items.map { entry ->
        // Current rows are one per pupil; a pupil may have left twice, so the others go by membership.
        val current = (list.state.view ?: "current") == "current"
        MbDataRow(
            id = if (current) entry.studentId else entry.enrolmentId ?: entry.studentId,
            title = entry.name,
            second = rosterSecond(res, dates, entry),
            chip = entry.status?.let {
                MbDataChip(if (it == StudentStatus.Enrolled) MbStatusKind.Present else MbStatusKind.Neutral, res.getString(StudentLabels.status(it)))
            },
            menu = listOfNotNull(write[entry.guardianId]?.let { MbDataAction(writeLabel, R.drawable.ic_message_circle, onClick = it) }) +
                if (entry.enrolmentId == null || (entry.endsOn != null && !current)) {
                    emptyList()
                } else {
                    listOf(
                        MbDataAction(transfer, R.drawable.ic_arrow_right) { onTransfer(entry) },
                        MbDataAction(end, R.drawable.ic_circle_minus, danger = true) { onEnd(entry) },
                    )
                },
        )
    }
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(title = title, onBack = onBack, backLabel = stringResource(R.string.action_back))
        DataListView(
            name = "group-roster",
            list = list,
            rows = rows,
            printTitle = title,
            emptyText = stringResource(R.string.sched_empty_roster),
            print = print,
            modifier = Modifier.weight(1f),
            views = list.page.views.map { (key, count) ->
                val label = when (key) {
                    "upcoming" -> R.string.groups_roster_view_upcoming
                    "ended" -> R.string.groups_roster_view_ended
                    else -> R.string.groups_roster_view_current
                }
                MbViewTab(key, stringResource(label), count)
            },
            searchLabel = stringResource(R.string.groups_roster_search),
            filters = listOf(MbDataFilter("on", stringResource(R.string.groups_roster_on), emptyList(), date = true)),
            onOpen = onOpenStudent?.let { open -> { row -> list.page.items.firstOrNull { it.studentId == row.id || it.enrolmentId == row.id }?.let { open(it.studentId) } } },
            bulk = if (onNote == null) {
                emptyList()
            } else {
                listOf(
                    MbDataAction(stringResource(R.string.behaviour_note_button), R.drawable.ic_pencil) {
                        onNote(list.page.items.filter { list.state.all || it.studentId in list.state.ids })
                    },
                )
            },
        )
    }
}

private fun rosterSecond(res: Resources, dates: SchoolDates, entry: RosterEntry): String = listOfNotNull(
    entry.dateOfBirth?.let(dates::date),
    entry.guardianName?.let { name ->
        res.getString(R.string.students_row_guardian, entry.relationship?.let { res.getString(StudentLabels.relationship(it)) }.orEmpty(), name).trim()
    },
).joinToString(" · ")
