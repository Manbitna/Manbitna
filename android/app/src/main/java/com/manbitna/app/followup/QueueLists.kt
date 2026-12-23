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

/** Absent pupils (046 T016): to call, called, all; the row's button is the call. */
@Composable
internal fun AbsentPupilsList(
    api: AttendanceApi,
    onCall: (student: String, mark: String) -> Unit,
    onAttendance: (student: String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val call = stringResource(R.string.contact_call_action)
    val history = stringResource(R.string.pupil_attendance_title)
    val called = stringResource(R.string.contact_called)
    val notCalled = stringResource(R.string.contact_not_called)
    val outcomes = outcomeResources.mapValues { stringResource(it.value) }
    val marks = listOf("absent", "late", "excused").associateWith { stringResource(markResource(it)) }
    val call_ = { item: JSONObject -> onCall(item.getJSONObject("student").getString("id"), item.getString("mark_id")) }
    QueueScreen(
        source = api,
        path = "/attendance/absent-pupils",
        views = listOf(
            "tocall" to stringResource(R.string.contact_view_to_call),
            "called" to called,
            "all" to stringResource(R.string.behaviour_filter_all),
        ),
        filters = listOf("date" to stringResource(R.string.ui_col_date), "group" to stringResource(R.string.ui_col_group)),
        searchLabel = stringResource(R.string.contact_absent_search),
        emptyText = stringResource(R.string.contact_absent_empty),
        printName = stringResource(R.string.contact_absent_title),
        modifier = modifier,
        onOpen = { onAttendance(it.getJSONObject("student").getString("id")) },
        row = { item, _, _ ->
            val contact = item.getJSONObject("contact")
            val followup = outcomes[contact.optString("last_outcome")] ?: if (contact.getInt("attempts") == 0) notCalled else called
            val mark = item.getString("mark")
            MbDataRow(
                id = item.getString("mark_id"),
                title = item.getJSONObject("student").getString("name"),
                second = "${item.getJSONObject("group").getString("label")} · $followup",
                chip = MbDataChip(
                    when (mark) { "late" -> MbStatusKind.Late; "excused" -> MbStatusKind.Excused; else -> MbStatusKind.Absent },
                    marks[mark] ?: mark,
                ),
                button = MbDataAction(call, R.drawable.ic_phone) { call_(item) },
                menu = listOf(MbDataAction(history, R.drawable.ic_clipboard_check) { onAttendance(item.getJSONObject("student").getString("id")) }),
            )
        },
    )
}

/** Register release (046 T016). */
@Composable
internal fun ReleaseQueueList(api: AttendanceApi, onOpenRegister: (String) -> Unit, modifier: Modifier = Modifier) {
    val digits = LocalMbDigits.current
    val release = stringResource(R.string.release_action)
    val openRegister = stringResource(R.string.outstanding_open)
    val labels = listOf(
        "present" to stringResource(R.string.mark_present), "absent" to stringResource(R.string.mark_absent),
        "late" to stringResource(R.string.mark_late), "excused" to stringResource(R.string.mark_excused),
    )
    QueueScreen(
        source = api,
        path = "/registers/awaiting-release/view",
        printPath = "/registers/awaiting-release/print",
        views = emptyList(),
        filters = listOf("group" to stringResource(R.string.ui_col_group), "date" to stringResource(R.string.ui_col_date)),
        searchLabel = null,
        emptyText = stringResource(R.string.release_queue_empty),
        printName = stringResource(R.string.release_queue_title),
        modifier = modifier,
        onOpen = { onOpenRegister(it.getJSONObject("session").getString("id")) },
        row = { item, _, run ->
            val session = item.getJSONObject("session")
            val id = session.getString("id")
            val counts = item.getJSONObject("counts")
            val time = digits.format("${session.getString("start_time").take(5)}–${session.getString("end_time").take(5)}")
            MbDataRow(
                id = id,
                title = session.getJSONObject("group").getString("label"),
                second = "${mbLtr(digits.format(session.getString("session_date").drop(5)))} · ${mbLtr(time)} · " +
                    labels.take(2).joinToString(" · ") { (key, label) -> "$label ${digits.format(counts.getInt(key).toString())}" },
                button = MbDataAction(release, R.drawable.ic_send) { run { api.releaseRegister(id) } },
                menu = listOf(MbDataAction(openRegister, R.drawable.ic_clipboard_check) { onOpenRegister(id) }),
            )
        },
    )
}
