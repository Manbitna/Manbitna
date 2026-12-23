package com.manbitna.app.followup

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.mbLtr
import org.json.JSONObject

/** Late registers (046 T014): the views of the web, a reminder per row and for a selection. */
@Composable
internal fun LateRegistersScreen(
    api: AttendanceApi,
    onOpenRegister: (session: String, group: String, date: String) -> Unit,
    modifier: Modifier = Modifier,
    preview: JSONObject? = null,
) {
    val digits = LocalMbDigits.current
    val remind = stringResource(R.string.outstanding_remind)
    val reminded = stringResource(R.string.outstanding_reminded)
    val noTeacher = stringResource(R.string.schedule_no_teacher)
    val openRegister = stringResource(R.string.outstanding_open)
    val open: (JSONObject) -> Unit = { item ->
        val session = item.getJSONObject("session")
        onOpenRegister(session.getString("id"), session.getJSONObject("group").getString("id"), session.getString("session_date"))
    }
    QueueScreen(
        source = api,
        path = "/registers/outstanding",
        views = listOf(
            "today" to stringResource(R.string.outstanding_range_today),
            "week" to stringResource(R.string.outstanding_range_week, digits.format("7")),
            "unreminded" to stringResource(R.string.outstanding_view_unreminded),
        ),
        filters = listOf(
            "teacher" to stringResource(R.string.ui_col_teacher),
            "date" to stringResource(R.string.ui_col_date),
            "progress" to stringResource(R.string.outstanding_col_progress),
        ),
        searchLabel = stringResource(R.string.outstanding_search),
        emptyText = stringResource(R.string.outstanding_empty),
        printName = stringResource(R.string.outstanding_title),
        modifier = modifier,
        onOpen = open,
        preview = preview,
        bulk = listOf("remind" to MbDataAction(remind, R.drawable.ic_bell) {}),
        row = { item, _, run ->
            val session = item.getJSONObject("session")
            val id = session.getString("id")
            val sent = !item.isNull("last_reminded_at")
            val teacher = item.optJSONObject("teacher")?.takeUnless { it.isNull("name") }?.optString("name")?.takeIf { it.isNotEmpty() } ?: noTeacher
            val time = digits.format("${session.getString("start_time").take(5)}–${session.getString("end_time").take(5)}")
            MbDataRow(
                id = id,
                title = session.getJSONObject("group").getString("label"),
                second = "${mbLtr(digits.format(session.getString("session_date").drop(5)))} · ${mbLtr(time)} · $teacher",
                chip = if (sent) MbDataChip(MbStatusKind.Neutral, reminded) else null,
                button = if (sent) null else MbDataAction(remind, R.drawable.ic_bell) { run { api.remindRegisterTeacher(id) } },
                menu = listOf(MbDataAction(openRegister, R.drawable.ic_clipboard_check) { open(item) }),
            )
        },
    )
}
