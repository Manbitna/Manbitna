package com.manbitna.app.staff

import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.StaffDirectory
import com.manbitna.app.api.StaffSummary
import com.manbitna.app.home.DataListView
import com.manbitna.app.home.printBody
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataFilter
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbColumn
import com.manbitna.app.ui.components.MbColumnKind
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbViewTab

/** The teachers or employees list on the data view (046). */
@Composable
internal fun StaffDirectoryList(
    vm: StaffViewModel,
    print: suspend (path: String, body: org.json.JSONObject) -> ByteArray,
    onOpenStaff: (String) -> Unit,
    onOpenWeek: ((String) -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val data = vm.data
    val teachers = vm.directoryFilter != StaffDirectory.Employees
    val view = data.state.view ?: "current"
    val path = "staff?directory=" + (if (teachers) "teachers" else "employees")
    val mark = com.manbitna.app.home.rememberInsuranceMark(path) { data.load() }
    val insuredLabel = com.manbitna.app.home.insuranceLabel(true)
    val uninsuredLabel = com.manbitna.app.home.insuranceLabel(false)
    val markLabel = stringResource(R.string.insurance_mark)
    val unmarkLabel = stringResource(R.string.insurance_unmark)
    val timetable = stringResource(R.string.staff_action_timetable)
    val end = stringResource(R.string.staff_end_title)
    val leaving = stringResource(R.string.staff_leaving_chip)
    val ended = stringResource(R.string.staff_ended_chip)
    val write = com.manbitna.app.conversations.rememberWrite(data.page.items.map { it.id }, "staff")
    val writeLabel = stringResource(R.string.conversations_write)
    val inviter = com.manbitna.app.ui.LocalInviter.current
    LaunchedEffect(inviter?.revision) { if ((inviter?.revision ?: 0) > 0) data.load() }
    val invites = com.manbitna.app.ui.rememberInviteParts()
    val rows = data.page.items.map { member: StaffSummary ->
        val parts = invites(member.personId, member.name, member.invite, if (teachers) "teacher" else null, null)
        val detail = if (teachers) member.currentGroups.joinToString("، ") { it.label } else member.title.orEmpty()
        MbDataRow(
            id = member.id,
            title = member.name,
            second = listOf(stringResource(staffKindRes(member.kind)), detail).filter { it.isNotEmpty() }.joinToString(" · "),
            details = mapOf(
                "kind" to stringResource(staffKindRes(member.kind)),
                "with" to detail,
                "insurance" to member.insured?.let { if (it) insuredLabel else uninsuredLabel }.orEmpty(),
            ),
            chip = when (view) {
                "ending" -> MbDataChip(MbStatusKind.Late, leaving)
                "ended" -> MbDataChip(MbStatusKind.Neutral, ended)
                else -> parts.chip
            },
            button = parts.button.takeIf { view != "ended" },
            menu = (if (view == "ended") emptyList() else parts.menu) + listOfNotNull(
                write[member.id]?.let { MbDataAction(writeLabel, R.drawable.ic_message_circle, onClick = it) },
                if (teachers && onOpenWeek != null) MbDataAction(timetable, R.drawable.ic_calendar) { onOpenWeek(member.id) } else null,
                if (vm.canCreate && view != "ended") MbDataAction(end, R.drawable.ic_log_out, danger = true) { onOpenStaff(member.id) } else null,
                member.insured?.let { insured ->
                    MbDataAction(if (insured) unmarkLabel else markLabel, if (insured) R.drawable.ic_circle_minus else R.drawable.ic_shield_check) {
                        mark(com.manbitna.app.home.oneForInsurance(member.id), !insured)
                    }
                },
            ),
        )
    }
    val fields = listOfNotNull(
        MbColumn("name", stringResource(R.string.ui_col_name), MbColumnKind.Fixed),
        MbColumn("kind", stringResource(R.string.staff_kind_label)),
        MbColumn("with", stringResource(if (teachers) R.string.ui_col_group else R.string.staff_title_label)),
        if (vm.canCreate) MbColumn("insurance", stringResource(R.string.insurance_col), MbColumnKind.Additional) else null,
        MbColumn("status", stringResource(R.string.ui_col_status), MbColumnKind.Fixed),
    )
    val views = data.page.views.map { (key, count) ->
        val label = when (key) {
            "ending" -> R.string.staff_view_ending
            "ended" -> R.string.staff_view_ended
            else -> R.string.staff_view_current
        }
        MbViewTab(key, stringResource(label), count)
    }
    DataListView(
        name = "staff-list",
        list = data,
        rows = rows,
        fields = fields,
        choiceList = if (teachers) "teachers" else "employees",
        printTitle = stringResource(if (teachers) R.string.teachers_directory_title else R.string.employees_directory_title),
        emptyText = stringResource(R.string.staff_empty),
        print = { print("staff/print?directory=" + (if (teachers) "teachers" else "employees"), it) },
        modifier = modifier,
        views = views,
        searchLabel = stringResource(R.string.staff_search_label),
        filters = listOfNotNull(
            if (vm.canCreate) com.manbitna.app.home.insuranceFilter() else null,
            MbDataFilter(
                "kind", stringResource(R.string.staff_filter_kind),
                listOf("regular", "occasional", "external").map { MbOption(it, stringResource(staffKindRes(it))) },
            ),
            MbDataFilter("on", stringResource(R.string.staff_filter_on), date = true),
        ),
        onOpen = { onOpenStaff(it.id) },
        bulk = if (vm.canCreate) com.manbitna.app.home.insuranceBulk(mark) { data.state.printBody() } else emptyList(),
    )
}
