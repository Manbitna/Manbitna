package com.manbitna.app.attendance

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.home.DataList
import com.manbitna.app.home.DataListView
import com.manbitna.app.home.DataPage
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import org.json.JSONObject

/**
 * A sent or read-only register as the office reads it, on the data view (046): everyone, the absent, the late.
 * The register is already on the phone, so the views and the search narrow it here.
 */
@Composable
internal fun RegisterOfficeList(
    reg: RegisterViewDto,
    title: String,
    onBack: () -> Unit,
    print: suspend (JSONObject) -> ByteArray,
    modifier: Modifier = Modifier,
    onCorrect: ((studentId: String, current: String?) -> Unit)? = null,
    onOpenStudent: ((String) -> Unit)? = null,
    onHistory: ((String) -> Unit)? = null,
    banner: (@Composable () -> Unit)? = null,
) {
    val current by rememberUpdatedState(reg)
    val list = remember(reg.session.id) {
        DataList<RosterEntryDto> { query, _ ->
            val roster = current.roster
            val needle = query["q"].orEmpty().trim()
            val view = query["view"] ?: "all"
            val kept = roster.filter { (view == "all" || it.mark == view) && it.name.contains(needle, ignoreCase = true) }
            DataPage(kept, views = listOf("all", "absent", "late").map { key -> key to roster.count { key == "all" || it.mark == key } })
        }
    }
    LaunchedEffect(reg) { list.load() }
    val correct = stringResource(R.string.register_correct_action)
    val history = stringResource(R.string.pupil_attendance_title)
    val corrected = stringResource(R.string.register_corrected_flag)
    val onActivity = stringResource(R.string.activities_register_mark)
    val announced = stringResource(R.string.absence_notice_register_mark)
    val rows = list.page.items.map { pupil ->
        MbDataRow(
            id = pupil.studentId,
            title = pupil.name,
            second = listOfNotNull(onActivity.takeIf { pupil.activity }, announced.takeIf { pupil.announced }, corrected.takeIf { pupil.corrected }).joinToString(" · "),
            chip = when (pupil.mark) {
                "present" -> MbDataChip(MbStatusKind.Present, reg.labels.present)
                "absent" -> MbDataChip(MbStatusKind.Absent, reg.labels.absent)
                "late" -> MbDataChip(MbStatusKind.Late, reg.labels.late)
                "excused" -> MbDataChip(MbStatusKind.Excused, reg.labels.excused)
                else -> null
            },
            // In the menu, so the whole name shows and namesakes can be told apart.
            menu = listOfNotNull(
                onCorrect?.let { MbDataAction(correct, R.drawable.ic_pencil) { it(pupil.studentId, pupil.mark) } },
                onHistory?.let { MbDataAction(history, R.drawable.ic_clipboard_check) { it(pupil.studentId) } },
            ),
        )
    }
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(title = title, onBack = onBack, backLabel = stringResource(R.string.action_back))
        banner?.let { Column(Modifier.padding(horizontal = LocalMbSpacing.current.s4)) { it() } }
        DataListView(
            name = "register",
            list = list,
            rows = rows,
            printTitle = title,
            emptyText = stringResource(R.string.records_no_pupils),
            print = print,
            modifier = Modifier.weight(1f),
            views = list.page.views.map { (key, count) ->
                val label = when (key) {
                    "absent" -> R.string.register_view_absent
                    "late" -> R.string.register_view_late
                    else -> R.string.register_view_all
                }
                MbViewTab(key, stringResource(label), count)
            },
            searchLabel = stringResource(R.string.groups_roster_search),
            onOpen = onOpenStudent?.let { open -> { row -> open(row.id) } },
        )
    }
}
