package com.manbitna.app.followup

import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.timeRange
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.absencenotices.AbsenceNoticesModel
import com.manbitna.app.absencenotices.absenceDays
import com.manbitna.app.api.AbsenceDto
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.cover.coverStateLabel
import com.manbitna.app.api.strings
import com.manbitna.app.home.payerContact
import com.manbitna.app.home.statusKind
import com.manbitna.app.home.statusLabel
import com.manbitna.app.ui.currencySymbol
import com.manbitna.app.ui.formatMoney
import com.manbitna.app.ui.formatMonthYear
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.schoolMinorUnits
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.absence.absenceRange
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.mbLtr
import java.time.Instant
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.YearMonth
import org.json.JSONObject

/** Late registers (046 T014): the views of the web, a reminder per row and for a selection. */
@Composable
internal fun LateRegistersScreen(
    api: AttendanceApi,
    onOpenRegister: (session: String, group: String, date: String) -> Unit,
    /** The school's date: a row of another day says which. */
    today: String,
    modifier: Modifier = Modifier,
    preview: JSONObject? = null,
) {
    val digits = LocalMbDigits.current
    val dates = schoolDates()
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
            val time = timeRange(session.getString("start_time"), session.getString("end_time"), digits)
            MbDataRow(
                id = id,
                title = session.getJSONObject("group").getString("label"),
                // The teacher first: the line is cut at its end, and the reminder goes to them.
                second = listOfNotNull(
                    teacher,
                    time,
                    session.getString("session_date").takeIf { it != today }?.let { dates.day(it) },
                ).joinToString(" · "),
                chip = if (sent) MbDataChip(MbStatusKind.Neutral, reminded) else null,
                button = if (sent) null else MbDataAction(remind, R.drawable.ic_bell) { run { api.remindRegisterTeacher(id) } },
                menu = listOf(MbDataAction(openRegister, R.drawable.ic_clipboard_check) { open(item) }),
            )
        },
    )
}

/** The announced pupils come in their own field, because they may have no mark (059 plan): here they are rows as the others. */
internal class AbsentPupilsSource(private val api: QueueSource) : QueueSource by api {
    override suspend fun page(path: String, query: List<Pair<String, String>>): JSONObject =
        api.page(path, query).apply { optJSONArray("announced")?.let { put("items", it) } }
}

/**
 * Absent pupils (046 T016): to call, called, all; the row's button is the call. «مُبلَّغ عنهم» lists the pupils whose
 * family announced the day, marked or not, and never says why (059 FR-009, FR-013).
 */
@Composable
internal fun AbsentPupilsList(
    api: QueueSource,
    onCall: (student: String, mark: String?) -> Unit,
    onAttendance: (student: String) -> Unit,
    /** The pupil's reports; [start] opens a new one or cancels the one with that id. */
    onReports: (student: String, start: String?) -> Unit,
    modifier: Modifier = Modifier,
    initialView: String? = null,
    preview: JSONObject? = null,
) {
    val source = remember(api) { AbsentPupilsSource(api) }
    val days = absenceDays()
    val announced = stringResource(R.string.contact_announced)
    val notMarked = stringResource(R.string.contact_not_marked)
    val reports = stringResource(R.string.absence_notice_title)
    val record = stringResource(R.string.absence_notice_office_record)
    val cancel = stringResource(R.string.absence_notice_cancel)
    val call = stringResource(R.string.contact_call_action)
    val history = stringResource(R.string.pupil_attendance_title)
    val called = stringResource(R.string.contact_called)
    val notCalled = stringResource(R.string.contact_not_called)
    val outcomes = outcomeResources.mapValues { stringResource(it.value) }
    val marks = listOf("present", "absent", "late", "excused").associateWith { stringResource(markResource(it)) }
    QueueScreen(
        source = source,
        path = "/attendance/absent-pupils",
        views = listOf(
            "tocall" to stringResource(R.string.contact_view_to_call),
            "called" to called,
            "all" to stringResource(R.string.behaviour_filter_all),
            "announced" to stringResource(R.string.contact_view_announced),
        ),
        filters = listOf("date" to stringResource(R.string.ui_col_date), "group" to stringResource(R.string.ui_col_group)),
        searchLabel = stringResource(R.string.contact_absent_search),
        emptyText = stringResource(R.string.contact_absent_empty),
        printName = stringResource(R.string.contact_absent_title),
        modifier = modifier,
        onOpen = {
            val student = it.getJSONObject("student").getString("id")
            if (it.has("first_day")) onReports(student, null) else onAttendance(student)
        },
        initialView = initialView,
        preview = preview,
        row = { item, _, _ ->
            val student = item.getJSONObject("student").getString("id")
            val group = item.getJSONObject("group").getString("label")
            val contact = item.getJSONObject("contact")
            val calls = contact.getInt("attempts")
            // A row of the announced view names its days; a mark of the other views only says the family told.
            val span = item.optString("first_day").takeIf { it.isNotEmpty() }?.let { days(it, item.getString("last_day")) }
            val told = item.optBoolean("announced")
            val followup = outcomes[contact.optString("last_outcome")]?.let { "$called: $it" } ?: when { calls > 0 -> called; told -> announced; else -> notCalled }
            val mark = item.optString("mark").takeIf { it.isNotEmpty() && !item.isNull("mark") }
            val markId = item.optString("mark_id").takeIf { it.isNotEmpty() && !item.isNull("mark_id") }
            MbDataRow(
                id = if (span == null) item.getString("mark_id") else item.getString("id"),
                title = item.getJSONObject("student").getString("name"),
                second = listOfNotNull(group, span, followup.takeIf { span == null || calls > 0 }).joinToString(" · "),
                chip = MbDataChip(
                    when (mark) {
                        null -> MbStatusKind.Neutral
                        "present" -> MbStatusKind.Present
                        "late" -> MbStatusKind.Late
                        "excused" -> MbStatusKind.Excused
                        else -> MbStatusKind.Absent
                    },
                    mark?.let { marks[it] ?: it } ?: notMarked,
                ),
                button = MbDataAction(call, R.drawable.ic_phone) { onCall(student, markId) },
                menu = listOf(
                    MbDataAction(history, R.drawable.ic_clipboard_check) { onAttendance(student) },
                    when {
                        span != null -> MbDataAction(cancel, R.drawable.ic_x, danger = true) { onReports(student, item.getString("id")) }
                        told -> MbDataAction(reports, R.drawable.ic_calendar) { onReports(student, null) }
                        else -> MbDataAction(record, R.drawable.ic_calendar) { onReports(student, AbsenceNoticesModel.START_NEW) }
                    },
                ),
            )
        },
    )
}

/** Register release (046 T016). */
@Composable
internal fun ReleaseQueueList(api: AttendanceApi, onOpenRegister: (String) -> Unit, modifier: Modifier = Modifier) {
    val digits = LocalMbDigits.current
    val dates = schoolDates()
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
            val time = timeRange(session.getString("start_time"), session.getString("end_time"), digits)
            MbDataRow(
                id = id,
                title = session.getJSONObject("group").getString("label"),
                second = "${dates.day(session.getString("session_date"))} · ${time} · " +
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
    /** «تسجيل غياب» (004 FR-041); null for whoever may not choose a teacher. */
    onRecord: (() -> Unit)? = null,
    onOpenAbsences: (() -> Unit)? = null,
    /** Writes to the guardians of a covered group (FR-010), by its id. */
    onNotifyFamilies: ((group: String) -> Unit)? = null,
) {
    val digits = LocalMbDigits.current
    val record = stringResource(R.string.absence_record)
    val absences = stringResource(R.string.absence_office_title)
    val row = deskRow(onDecide, onHistory, onNotifyFamilies) { session, substitute ->
        val time = timeRange(session.getString("start_time"), session.getString("end_time"), digits)
        listOfNotNull(time, substitute.first, substitute.second).joinToString(" · ")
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
        header = if (onRecord == null && onOpenAbsences == null) null else {
            {
                MbButtonRow(Modifier.padding(vertical = LocalMbSpacing.current.s2)) { button ->
                    onOpenAbsences?.let { MbButton(absences, it, button, MbButtonVariant.Secondary) }
                    onRecord?.let { MbButton(record, it, button, icon = R.drawable.ic_plus) }
                }
            }
        },
        row = { item, _, _ -> row(item) },
    )
}

/** The sessions one absence hits (046 T015), under the absence itself as [header]. */
@Composable
internal fun AffectedSessionsList(
    api: AttendanceApi,
    absence: AbsenceDto,
    onDecide: (JSONObject) -> Unit,
    onHistory: (session: String) -> Unit,
    header: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    monthNames: String? = null,
    onNotifyFamilies: ((group: String) -> Unit)? = null,
) {
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val allDecided = absence.affectedSessions.isNotEmpty() && absence.affectedSessions.all { it.decision != null }
    val row = deskRow(onDecide, onHistory, onNotifyFamilies) { session, substitute ->
        val date = formatDayDate(LocalDate.parse(session.getString("session_date")), language, monthNames, digits)
        val time = timeRange(session.getString("start_time"), session.getString("end_time"), digits)
        listOfNotNull("$date $time", substitute.second).joinToString(" · ")
    }
    QueueScreen(
        source = api,
        path = "/absences/${absence.id}/sessions",
        // Everything is decided: whoever just decided sees the result (004 FR-041).
        initialView = if (allDecided) "decided" else null,
        views = deskViews(),
        filters = emptyList(),
        searchLabel = null,
        emptyText = stringResource(
            when {
                absence.affectedSessions.isEmpty() -> R.string.absence_affected_empty
                allDecided -> R.string.absence_affected_none_open
                else -> R.string.absence_affected_none_decided
            },
        ),
        printName = stringResource(R.string.absence_affected_title),
        modifier = modifier,
        onOpen = onDecide,
        header = header,
        refreshKey = absence.status,
        row = { item, _, _ -> row(item) },
    )
}

/** The office's list of teacher absences (046 T015). */
@Composable
internal fun TeacherAbsencesList(
    api: AttendanceApi,
    onOpenAbsence: (String) -> Unit,
    onEnterOnBehalf: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val range = absenceRange()
    val confirm = stringResource(R.string.absence_action_confirm)
    val openAbsence = stringResource(R.string.absence_action_open)
    val record = stringResource(R.string.absence_record)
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
        header = onEnterOnBehalf?.let { enter -> { MbButton(record, enter, Modifier.fillMaxWidth().padding(vertical = LocalMbSpacing.current.s2), icon = R.drawable.ic_plus) } },
        row = { item, _, run ->
            val id = item.getString("id")
            val status = item.getString("status")
            val chip = statuses[status]
            // The server's «past»: ended or withdrawn. There is nothing left to confirm there.
            val running = runCatching { OffsetDateTime.parse(item.getString("ends_at")).toInstant() > Instant.now() }.getOrDefault(true)
            MbDataRow(
                id = id,
                title = item.getJSONObject("staff").getString("name"),
                second = range.write(item.getString("starts_at"), item.getString("ends_at")),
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
    onNotifyFamilies: ((String) -> Unit)?,
    second: (JSONObject, Pair<String, String?>) -> String,
): (JSONObject) -> MbDataRow {
    val decide = stringResource(R.string.cover_action_decide)
    val history = stringResource(R.string.cover_action_history)
    val notify = stringResource(R.string.cover_notify_families)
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
            menu = listOfNotNull(
                MbDataAction(history, R.drawable.ic_clock) { onHistory(id) },
                onNotifyFamilies?.takeIf { state == "assigned" }?.let { write ->
                    MbDataAction(notify, R.drawable.ic_message_circle) { write(session.getJSONObject("group").getString("id")) }
                },
            ),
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
    val dates = schoolDates()
    val symbol = currencySymbol(currency)
    val units = schoolMinorUnits(currency)
    val pay = stringResource(R.string.tuition_pay_action)
    val account = stringResource(R.string.tuition_open_account)
    val contact = payerContact()
    var view by rememberSaveable { mutableStateOf<String?>(null) }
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
        filters = listOf(
            "by" to stringResource(R.string.tuition_view), "month" to stringResource(R.string.tuition_filter_month), "group" to stringResource(R.string.tuition_filter_group),
        ),
        sorts = listOf("student" to stringResource(R.string.tuition_student), "amount" to stringResource(R.string.tuition_outstanding)),
        searchLabel = stringResource(R.string.tuition_filter_search),
        emptyText = stringResource(R.string.tuition_followup_empty),
        printName = stringResource(R.string.tuition_followup_title),
        modifier = modifier,
        onOpen = { if (isFamily(it)) onAccount(it.getString("id")) else onOpenCharge(it.getString("id")) },
        preview = preview,
        refreshKey = version,
        onState = { view = it.view },
        row = { item, _, _ ->
            fun text(key: String) = if (item.isNull(key)) "" else item.optString(key)
            val payer = text("payerId")
            val status = text("status")
            val outstanding = item.getLong("outstanding")
            val overdue = item.optLong("overdueAmount")
            val family = isFamily(item)
            val due = text("nextDueOn").takeIf { it.isNotEmpty() }?.let(dates::date)
            val months = item.optJSONArray("months")?.strings().orEmpty()
                .mapNotNull { runCatching { formatMonthYear(YearMonth.parse(it.take(7)), language, dates.settings.monthNames, digits) }.getOrNull() }
            val amount = when {
                view == "paid" || status == "paid" -> item.optLong("paidAmount")
                family && (view == null || view == "overdue") -> overdue
                else -> outstanding
            }
            MbDataRow(
                id = item.getString("id"),
                title = if (family) text("payerName") else item.getString("studentName"),
                second = (if (family) listOf(months.joinToString("، "), mbLtr(text("payerPhone")).takeIf { text("payerPhone").isNotEmpty() }, text("studentName"))
                else listOf(due, text("payerName"))).filterNot { it.isNullOrEmpty() }.joinToString(" · "),
                amount = isolate(formatMoney(amount, currency, symbol, digits, units)),
                amountDanger = status == "overdue",
                // «متأخر» and «مدفوع» already name every row of their view, and the name needs the room.
                chip = if (view == "month" || view == "all") MbDataChip(statusKind(status), statuses[status] ?: status) else null,
                menu = if (payer.isEmpty()) emptyList() else listOfNotNull(
                    if (outstanding > 0) MbDataAction(pay, R.drawable.ic_banknote) { onPay(payer) } else null,
                ) + contact(text("payerPersonId").ifEmpty { null }, text("payerPhone").ifEmpty { null }, text("reminder").ifEmpty { null }) +
                    MbDataAction(account, R.drawable.ic_wallet) { onAccount(payer) },
            )
        },
    )
}

/** A row of the by-family view (006 FR-014): its id is the payer's. */
private fun isFamily(item: JSONObject) = item.getString("id") == item.optString("payerId")
