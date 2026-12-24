package com.manbitna.app.followup

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.cover.coverStateLabel
import com.manbitna.app.home.statusKind
import com.manbitna.app.home.statusLabel
import com.manbitna.app.ui.currencySymbol
import com.manbitna.app.ui.formatMoney
import com.manbitna.app.ui.formatShortDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.schoolMinorUnits
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.formatMoment
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.mbLtr
import java.time.Instant
import java.time.LocalDate
import java.time.OffsetDateTime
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

/** Cover desk (046 T015): the sessions of one day that an absence hits. */
@Composable
internal fun CoverDeskList(
    api: AttendanceApi,
    date: String?,
    onDecide: (JSONObject) -> Unit,
    onHistory: (session: String) -> Unit,
    modifier: Modifier = Modifier,
    preview: JSONObject? = null,
) {
    val digits = LocalMbDigits.current
    val row = deskRow(onDecide, onHistory) { session, substitute ->
        val time = digits.format("${session.getString("start_time")}–${session.getString("end_time")}")
        listOfNotNull(mbLtr(time), substitute.first, substitute.second).joinToString(" · ")
    }
    QueueScreen(
        source = api,
        path = "/cover/desk",
        views = deskViews(),
        filters = listOf("date" to stringResource(R.string.ui_col_date), "teacher" to stringResource(R.string.ui_col_teacher)),
        searchLabel = stringResource(R.string.cover_search),
        emptyText = stringResource(R.string.cover_desk_empty),
        printName = stringResource(R.string.cover_desk_title),
        modifier = modifier,
        onOpen = onDecide,
        preview = preview,
        initialFilters = if (date == null) emptyMap() else mapOf("date" to date),
        row = { item, _, _ -> row(item) },
    )
}

/** The sessions one absence hits (046 T015), under the absence itself as [header]. */
@Composable
internal fun AffectedSessionsList(
    api: AttendanceApi,
    absenceId: String,
    status: String,
    onDecide: (JSONObject) -> Unit,
    onHistory: (session: String) -> Unit,
    header: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    monthNames: String? = null,
) {
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val row = deskRow(onDecide, onHistory) { session, substitute ->
        val date = formatDayDate(LocalDate.parse(session.getString("session_date")), language, monthNames, digits)
        val time = mbLtr(digits.format("${session.getString("start_time")}–${session.getString("end_time")}"))
        listOfNotNull("$date $time", substitute.second).joinToString(" · ")
    }
    QueueScreen(
        source = api,
        path = "/absences/$absenceId/sessions",
        views = deskViews(),
        filters = emptyList(),
        searchLabel = null,
        emptyText = stringResource(R.string.absence_affected_empty),
        printName = stringResource(R.string.absence_affected_title),
        modifier = modifier,
        onOpen = onDecide,
        header = header,
        refreshKey = status,
        row = { item, _, _ -> row(item) },
    )
}

/** The office's list of teacher absences (046 T015). */
@Composable
internal fun TeacherAbsencesList(
    api: AttendanceApi,
    zone: String,
    monthNames: String?,
    onOpenAbsence: (String) -> Unit,
    onEnterOnBehalf: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val confirm = stringResource(R.string.absence_action_confirm)
    val openAbsence = stringResource(R.string.absence_action_open)
    val onBehalf = stringResource(R.string.absence_on_behalf_title)
    val statuses = mapOf(
        "reported" to (MbStatusKind.Late to stringResource(R.string.absence_status_reported)),
        "confirmed" to (MbStatusKind.Present to stringResource(R.string.absence_status_confirmed)),
        "withdrawn" to (MbStatusKind.Neutral to stringResource(R.string.absence_status_withdrawn)),
    )
    QueueScreen(
        source = api,
        path = "/absences",
        views = listOf(
            "reported" to stringResource(R.string.absence_status_reported),
            "confirmed" to stringResource(R.string.absence_status_confirmed),
            "past" to stringResource(R.string.absence_view_past),
        ),
        filters = listOf(
            "teacher" to stringResource(R.string.absence_field_teacher),
            "from" to stringResource(R.string.absence_field_starts),
            "to" to stringResource(R.string.absence_field_ends),
        ),
        searchLabel = stringResource(R.string.absence_search),
        emptyText = stringResource(R.string.absence_empty),
        printName = stringResource(R.string.absence_office_title),
        modifier = modifier,
        onOpen = { onOpenAbsence(it.getString("id")) },
        header = onEnterOnBehalf?.let { enter -> { MbButton(onBehalf, enter, variant = MbButtonVariant.Secondary) } },
        row = { item, _, run ->
            val id = item.getString("id")
            val status = item.getString("status")
            val chip = statuses[status]
            // The server's «past»: ended or withdrawn. There is nothing left to confirm there.
            val running = runCatching { OffsetDateTime.parse(item.getString("ends_at")).toInstant() > Instant.now() }.getOrDefault(true)
            MbDataRow(
                id = id,
                title = item.getJSONObject("staff").getString("name"),
                second = listOf("starts_at", "ends_at").joinToString(" – ") { formatMoment(item.getString(it), zone, language, monthNames, digits) },
                chip = chip?.let { MbDataChip(it.first, it.second) },
                button = if (status == "reported" && running) {
                    MbDataAction(confirm, R.drawable.ic_check) { run { api.confirmAbsence(id) } }
                } else {
                    null
                },
                menu = listOf(MbDataAction(openAbsence, R.drawable.ic_clock) { onOpenAbsence(id) }),
            )
        },
    )
}

@Composable
private fun deskViews() = listOf(
    "todecide" to stringResource(R.string.cover_view_to_decide),
    "decided" to stringResource(R.string.cover_view_decided),
)

/** A session an absence hits; [second] gets the session and the (absent teacher, substitute) names. */
@Composable
private fun deskRow(
    onDecide: (JSONObject) -> Unit,
    onHistory: (String) -> Unit,
    second: (JSONObject, Pair<String, String?>) -> String,
): (JSONObject) -> MbDataRow {
    val decide = stringResource(R.string.cover_action_decide)
    val history = stringResource(R.string.cover_action_history)
    val states = listOf("pending_confirmation", "pending", "assigned", "cancelled", "uncovered")
        .associateWith { stringResource(coverStateLabel(it)) }
    return { item ->
        val session = item.getJSONObject("session")
        val id = session.getString("id")
        val state = item.getString("state")
        val substitute = item.optJSONObject("decision")?.optJSONObject("substitute")?.optString("name")?.takeIf { it.isNotEmpty() }
        MbDataRow(
            id = id,
            title = session.getJSONObject("group").getString("label"),
            second = second(session, item.getJSONObject("absent_teacher").getString("name") to substitute),
            chip = MbDataChip(
                when (state) {
                    "assigned" -> MbStatusKind.Present
                    "uncovered" -> MbStatusKind.Absent
                    "cancelled" -> MbStatusKind.Neutral
                    else -> MbStatusKind.Late
                },
                states[state] ?: state,
            ),
            button = if (item.getString("absence_status") == "confirmed") {
                MbDataAction(decide, R.drawable.ic_users) { onDecide(item) }
            } else {
                null
            },
            menu = listOf(MbDataAction(history, R.drawable.ic_clock) { onHistory(id) }),
        )
    }
}

/** Fee follow-up (046 T019): the charges by view, with the total of what the filters leave. */
@Composable
internal fun FeeFollowUpList(
    api: QueueSource,
    currency: String,
    onOpenCharge: (String) -> Unit,
    onPay: (payer: String) -> Unit,
    onAccount: (payer: String) -> Unit,
    modifier: Modifier = Modifier,
    /** Changes after a payment was recorded or reversed. */
    version: Int = 0,
    preview: JSONObject? = null,
) {
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val symbol = currencySymbol(currency)
    val units = schoolMinorUnits(currency)
    val pay = stringResource(R.string.tuition_pay_action)
    val account = stringResource(R.string.tuition_open_account)
    val statuses = listOf("due", "overdue", "paid", "partly_paid", "waived").associateWith { stringResource(statusLabel(it)) }
    QueueScreen(
        source = api,
        path = "/tuition/charges",
        views = listOf(
            "overdue" to stringResource(R.string.tuition_status_overdue),
            "month" to stringResource(R.string.tuition_view_month),
            "paid" to stringResource(R.string.tuition_status_paid),
            "all" to stringResource(R.string.behaviour_filter_all),
        ),
        filters = listOf("month" to stringResource(R.string.tuition_filter_month), "group" to stringResource(R.string.tuition_filter_group)),
        sorts = listOf("student" to stringResource(R.string.tuition_student), "amount" to stringResource(R.string.tuition_outstanding)),
        searchLabel = stringResource(R.string.tuition_filter_search),
        emptyText = stringResource(R.string.tuition_followup_empty),
        printName = stringResource(R.string.tuition_followup_title),
        modifier = modifier,
        onOpen = { onOpenCharge(it.getString("id")) },
        preview = preview,
        refreshKey = version,
        row = { item, _, _ ->
            fun text(key: String) = if (item.isNull(key)) "" else item.optString(key)
            val payer = text("payerId")
            val status = text("status")
            val outstanding = item.getLong("outstanding")
            val due = runCatching { LocalDate.parse(text("nextDueOn")) }.getOrNull()?.let { formatShortDate(it, language, null, digits) }
            MbDataRow(
                id = item.getString("id"),
                title = item.getString("studentName"),
                // The amount leads: the row's button and chip leave room for little of this line.
                second = listOfNotNull(isolate(formatMoney(outstanding, currency, symbol, digits, units)), due, text("payerName").takeIf { it.isNotEmpty() })
                    .joinToString(" · "),
                chip = MbDataChip(statusKind(status), statuses[status] ?: status),
                button = if (outstanding > 0 && payer.isNotEmpty()) MbDataAction(pay, R.drawable.ic_wallet) { onPay(payer) } else null,
                menu = if (payer.isEmpty()) emptyList() else listOf(MbDataAction(account, R.drawable.ic_wallet) { onAccount(payer) }),
            )
        },
    )
}
