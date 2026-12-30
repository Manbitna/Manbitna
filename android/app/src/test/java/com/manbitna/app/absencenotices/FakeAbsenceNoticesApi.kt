package com.manbitna.app.absencenotices

import com.manbitna.app.api.AbsenceNotice
import com.manbitna.app.api.AbsenceNotices
import com.manbitna.app.api.AbsenceNoticesApi
import com.manbitna.app.api.AbsenceVersion
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ProblemException
import java.io.IOException

internal const val TODAY = "2026-12-29"

/** The school of 059: one report per client id, no overlap, and only the version that was read may be changed. Fictional data. */
internal class FakeAbsenceNoticesApi(var items: List<AbsenceNotice> = emptyList(), private val canReport: Boolean = true) : AbsenceNoticesApi {
    var offline = false
    /** The next write is recorded and its answer is lost on the way back. */
    var loseNextAnswer = false
    /** The link ended, or was never verified. */
    var refused = false
    val clientIds = mutableListOf<String>()
    val channels = mutableListOf<String?>()
    val reasons = mutableListOf<String?>()

    override suspend fun list(studentId: String): AbsenceNotices {
        reach()
        return AbsenceNotices(TODAY, 14, 60, canReport, items)
    }

    override suspend fun report(studentId: String, clientId: String, firstDay: String, lastDay: String, category: String, channel: String?): AbsenceNotice {
        reach()
        clientIds += clientId
        channels += channel
        items.firstOrNull { it.id == clientId }?.let { return it }
        items.firstOrNull { it.state == "active" && it.firstDay <= lastDay && firstDay <= it.lastDay }?.let { throw conflict("absence_overlap", it) }
        return answer(absence(clientId, firstDay, lastDay, category).also { items = listOf(it) + items })
    }

    override suspend fun change(notice: AbsenceNotice, firstDay: String, lastDay: String, category: String, reason: String?): AbsenceNotice {
        reach()
        reasons += reason
        return write(notice) { it.copy(version = it.version + 1, firstDay = firstDay, lastDay = lastDay, category = category) }
    }

    override suspend fun cancel(notice: AbsenceNotice, reason: String?): AbsenceNotice {
        reach()
        reasons += reason
        return write(notice) { it.copy(version = it.version + 1, state = "cancelled", canChange = false, canCancel = false) }
    }

    private fun reach() {
        if (offline) throw IOException("airplane mode")
        if (refused) throw ProblemException(ApiProblem(404, "not_found", "غير موجود"))
    }

    private fun write(read: AbsenceNotice, change: (AbsenceNotice) -> AbsenceNotice): AbsenceNotice {
        val now = items.first { it.id == read.id }
        if (now.version != read.version) throw conflict("stale_version", now)
        return answer(change(now).also { next -> items = items.map { if (it.id == next.id) next else it } })
    }

    private fun answer(notice: AbsenceNotice): AbsenceNotice {
        if (!loseNextAnswer) return notice
        loseNextAnswer = false
        throw IOException("connection reset after the school stored it")
    }

    private fun conflict(code: String, notice: AbsenceNotice) = ProblemException(ApiProblem(409, code, "كلمات المدرسة", absence = notice))
}

internal fun absence(
    id: String, first: String = TODAY, last: String = first, category: String? = "illness", state: String = "active", started: Boolean = first < TODAY,
    open: Boolean = state == "active", history: List<AbsenceVersion> = listOf(AbsenceVersion("reported", first, last, "2026-12-29T07:10:00Z", "you")),
) = AbsenceNotice(id, "p-1", 1, first, last, category, state, started, canChange = open, canCancel = open, history = history)
