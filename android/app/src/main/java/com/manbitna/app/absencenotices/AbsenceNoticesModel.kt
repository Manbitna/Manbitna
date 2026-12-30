package com.manbitna.app.absencenotices

import androidx.annotation.StringRes
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.R
import com.manbitna.app.api.AbsenceNotice
import com.manbitna.app.api.AbsenceNotices
import com.manbitna.app.api.AbsenceNoticesApi
import com.manbitna.app.api.ProblemException
import com.manbitna.app.ui.FailureKind
import com.manbitna.app.ui.classifyFailure
import java.time.LocalDate
import java.util.UUID
import kotlinx.coroutines.CancellationException

/** Why a report did not go through, when no field is to blame. [notice] is the one to change instead, or its newer state. */
internal data class AbsenceProblem(@StringRes val text: Int? = null, val error: Throwable? = null, val notice: AbsenceNotice? = null)

/** What is typed in the sheet: a new report, a change of [notice], or its cancellation. Kept in memory only (FR-013). */
internal class AbsenceDraft(val kind: Kind, val notice: AbsenceNotice?, today: String, var clientId: String) {
    enum class Kind { Report, Change, Cancel }

    /** `today`, `tomorrow` or `other`; a change always names its days. */
    var day by mutableStateOf(if (kind == Kind.Report) "today" else "other")
    var first by mutableStateOf(notice?.firstDay ?: today)
    var last by mutableStateOf(notice?.lastDay ?: today)
    var category by mutableStateOf(notice?.category)
    var channel by mutableStateOf("phone")
    var reason by mutableStateOf("")
    var saving by mutableStateOf(false)
        internal set
    var problem by mutableStateOf<AbsenceProblem?>(null)
        internal set
    /** `days`, `category` or `reason` to what is wrong with it. */
    var refused by mutableStateOf<Map<String, Int>>(emptyMap())
        internal set

    /** One other day needs only the first field. */
    fun startOn(iso: String) {
        first = iso
        if (last < iso) last = iso
    }

    fun span(today: String): Pair<String, String> = when (day) {
        "today" -> today to today
        "tomorrow" -> LocalDate.parse(today).plusDays(1).toString().let { it to it }
        else -> first to last
    }
}

/**
 * The announced absences of one pupil (059) and the sheet over them. Nothing is queued: without an answer the person
 * is told, and the next try carries the same id, so the school records one report.
 */
internal class AbsenceNoticesModel(
    private val api: AbsenceNoticesApi,
    val studentId: String,
    val office: Boolean = false,
    private val newId: () -> String = { UUID.randomUUID().toString() },
) {
    var list by mutableStateOf<AbsenceNotices?>(null)
        private set
    var failure by mutableStateOf<Throwable?>(null)
        private set
    var draft by mutableStateOf<AbsenceDraft?>(null)
        private set

    /** A new report whose answer never came: opening the form again finds it, with its id. */
    private var unanswered: AbsenceDraft? = null
    private var begun = false

    suspend fun load() {
        try {
            list = api.list(studentId)
            failure = null
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            // The link may have ended (FR-012): what was read before goes with it.
            if ((e as? ProblemException)?.problem?.status in setOf(403, 404)) list = null
            failure = e
        }
    }

    /** Opens what the page before asked for, once: `new`, or the id of the report to cancel. */
    fun begin(start: String?) {
        val items = list?.items ?: return
        if (begun || start == null) return
        begun = true
        if (start == START_NEW) report() else items.firstOrNull { it.id == start && it.canCancel }?.let(::cancel)
    }

    fun report() {
        val today = list?.takeIf { it.canReport }?.today ?: return
        draft = unanswered ?: AbsenceDraft(AbsenceDraft.Kind.Report, null, today, newId())
    }

    fun change(notice: AbsenceNotice) {
        draft = AbsenceDraft(AbsenceDraft.Kind.Change, notice, notice.firstDay, "")
    }

    fun cancel(notice: AbsenceNotice) {
        draft = AbsenceDraft(AbsenceDraft.Kind.Cancel, notice, notice.firstDay, "")
    }

    fun dismiss() {
        draft = null
    }

    /** Sends the draft; what to tell the person once the school has it, else null and the draft says why. */
    suspend fun send(): Int? {
        val d = draft ?: return null
        val list = list ?: return null
        if (d.saving) return null
        d.problem = null
        d.refused = check(d, list)
        if (d.refused.isNotEmpty()) return null
        val (first, last) = d.span(list.today)
        val reason = d.reason.trim().takeIf { office }
        if (d.kind == AbsenceDraft.Kind.Report) unanswered = d
        d.saving = true
        try {
            val saved = when (d.kind) {
                AbsenceDraft.Kind.Report -> api.report(studentId, d.clientId, first, last, d.category!!, d.channel.takeIf { office })
                AbsenceDraft.Kind.Change -> api.change(d.notice!!, first, last, d.category!!, reason)
                AbsenceDraft.Kind.Cancel -> api.cancel(d.notice!!, reason)
            }
            unanswered = null
            keep(saved)
            // An earlier try had arrived and the form was edited since: the school holds what was sent first.
            if (d.kind == AbsenceDraft.Kind.Report && (saved.firstDay != first || saved.lastDay != last || saved.category != d.category)) {
                d.clientId = newId()
                d.problem = AbsenceProblem(R.string.absence_notice_problem_overlap, notice = saved)
                return null
            }
            if (draft === d) draft = null
            return when (d.kind) {
                AbsenceDraft.Kind.Report -> if (office) R.string.absence_notice_recorded else R.string.absence_notice_sent
                AbsenceDraft.Kind.Change -> R.string.absence_notice_changed
                AbsenceDraft.Kind.Cancel -> R.string.absence_notice_cancelled
            }
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            d.problem = problem(e)
            return null
        } finally {
            d.saving = false
        }
    }

    private fun problem(e: Exception): AbsenceProblem {
        if (classifyFailure(e) in setOf(FailureKind.Offline, FailureKind.Timeout, FailureKind.Unrecognized)) {
            return AbsenceProblem(R.string.absence_notice_not_sent)
        }
        val answer = (e as? ProblemException)?.problem
        // Refused, so nothing was recorded under this id; after a server error the next try still needs it.
        if (answer != null && answer.status < 500) unanswered = null
        answer?.absence?.let(::keep)
        return AbsenceProblem(error = e, notice = answer?.absence)
    }

    private fun keep(notice: AbsenceNotice) {
        val before = list ?: return
        val known = before.items.any { it.id == notice.id }
        list = before.copy(items = if (known) before.items.map { if (it.id == notice.id) notice else it } else listOf(notice) + before.items)
    }

    /** The server's own rules (`domain::pupil_absence`), said beside the field before anything is sent. */
    private fun check(d: AbsenceDraft, list: AbsenceNotices): Map<String, Int> = buildMap {
        if (office && d.kind != AbsenceDraft.Kind.Report && d.reason.isBlank()) put("reason", R.string.absence_notice_problem_reason)
        if (d.kind == AbsenceDraft.Kind.Cancel) return@buildMap
        if (d.category == null) put("category", R.string.absence_notice_problem_category)
        val today = LocalDate.parse(list.today)
        val (first, last) = d.span(list.today).let { LocalDate.parse(it.first) to LocalDate.parse(it.second) }
        val fixed = !office && d.notice?.started == true
        when {
            last < first -> R.string.absence_notice_problem_order
            !office && (if (fixed) last else first) < today -> R.string.absence_notice_problem_past
            first.plusDays(list.maxDays.toLong()) <= last -> R.string.absence_notice_problem_too_long
            last > today.plusDays(list.maxDaysAhead.toLong()) -> R.string.absence_notice_problem_too_far
            else -> null
        }?.let { put("days", it) }
    }

    companion object {
        const val START_NEW = "new"
    }
}
