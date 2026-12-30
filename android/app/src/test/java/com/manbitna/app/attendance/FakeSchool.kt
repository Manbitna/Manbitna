package com.manbitna.app.attendance

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.RegisterSummaryDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.api.SyncConflictDto
import com.manbitna.app.api.SyncRequestDto
import com.manbitna.app.api.SyncResultDto
import java.io.IOException
import java.time.Instant

/**
 * A school that answers the 004 R3 sync protocol like the server: a receipt per `batch_id` (the
 * same body is answered again unchanged, another body under the same id is `batch_id_reused`),
 * per-pupil last write by `min(marked_at, received_at)` for an op that names the mark it replaces
 * (`from_mark`, FR-026: a change to a mark it does not name is a conflict, and a conflict stops the
 * submission), an atomic submission that needs every
 * pupil on its roster (`roster_incomplete` applies nothing), and `register_submitted` afterwards.
 * Fictional data only.
 */
internal class FakeSchool(roster: List<String>) : FakeAttendanceApi() {
    val roster = roster.toMutableList()
    var status = "untouched"
    var revision = 0
    private var receivedSeq = 0L

    /** The school's marks: pupil → (mark, effective time, op id). */
    val school = linkedMapOf<String, Triple<String?, Instant, String>>()

    /** Every op the school applied, in order: an op id appears at most once. */
    val appliedOps = mutableListOf<String>()

    /** Batches in the order they arrived (replays included). */
    val arrivals = mutableListOf<SyncRequestDto>()
    private val receipts = linkedMapOf<String, Pair<SyncRequestDto, SyncResultDto>>()

    /** No connection: the next request fails before reaching the school. */
    var offline = false

    /** The next applied batch's answer is lost on the way back (the school keeps it). */
    var loseNextResponse = false

    override suspend fun syncRegister(sessionId: String, request: SyncRequestDto): SyncResultDto {
        maybeThrow()
        if (offline) throw IOException("airplane mode")
        arrivals += request
        receipts[request.batchId]?.let { (body, answer) ->
            if (body != request) throw ProblemException(ApiProblem(422, "batch_id_reused", ""))
            return answer.copy(replayed = true)
        }
        if (status == "submitted") throw ProblemException(ApiProblem(409, "register_submitted", ""))
        val receivedAt = Instant.parse("2026-11-01T08:00:00Z").plusSeconds(++receivedSeq)
        val after = LinkedHashMap(school)
        val applied = mutableListOf<String>()
        val conflicts = mutableListOf<SyncConflictDto>()
        for (op in request.ops) {
            val effective = minOf(Instant.parse(op.markedAt), receivedAt)
            val current = after[op.studentId]
            val seen = current?.first == null || current.first == op.mark || current.first == op.fromMark
            if (seen && (current == null || effective >= current.second)) {
                after[op.studentId] = Triple(op.mark, effective, op.opId)
                applied += op.opId
            } else {
                conflicts += SyncConflictDto(op.studentId, current!!.first, "الإدارة", current.second.toString())
            }
        }
        request.submit?.takeIf { conflicts.isEmpty() }?.let {
            val missing = roster.filter { pupil -> after[pupil]?.first == null }
            if (missing.isNotEmpty()) {
                throw ProblemException(
                    ApiProblem(
                        422, "roster_incomplete", "",
                        missing = missing,
                        roster = roster.map { pupil -> RosterEntryDto(pupil, "تلميذ $pupil", after[pupil]?.first) },
                    ),
                )
            }
        }
        school.clear()
        school.putAll(after)
        appliedOps += applied
        revision += 1
        status = if (request.submit != null && conflicts.isEmpty()) "submitted" else "in_progress"
        val answer = SyncResultDto(
            register = RegisterSummaryDto(sessionId, status, revision, if (status == "submitted") receivedAt.toString() else null),
            applied = applied,
            conflicts = conflicts,
            receivedAt = receivedAt.toString(),
        )
        receipts[request.batchId] = request to answer
        if (loseNextResponse) {
            loseNextResponse = false
            throw IOException("connection reset after the school stored the batch")
        }
        return answer
    }

    /** Another device (the office, the web) marks a pupil. */
    fun markElsewhere(pupil: String, mark: String, at: String = "2026-11-01T06:00:00Z") {
        school[pupil] = Triple(mark, Instant.parse(at), "elsewhere-$pupil")
        revision += 1
        if (status == "untouched") status = "in_progress"
    }

    /** What `GET …/register` answers now, once a test asks for a live register. */
    var live = false
    var failRegisterReads = 0
    var cover = false
    override suspend fun getRegister(sessionId: String): RegisterViewDto {
        if (!live) return super.getRegister(sessionId)
        maybeThrow()
        if (offline) throw IOException("airplane mode")
        if (failRegisterReads > 0) {
            failRegisterReads--
            throw IOException("connection dropped")
        }
        val view = registerView(
            sessionId, roster.map { RosterEntryDto(it, "تلميذ $it", school[it]?.first) },
            status = status, revision = revision, canWrite = status != "submitted",
        )
        return if (cover) view.copy(teacherOfRecord = view.teacherOfRecord.copy(source = "cover")) else view
    }

    fun marks(): Map<String, String?> = school.mapValues { it.value.first }
}
