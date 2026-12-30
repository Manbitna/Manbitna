package com.manbitna.app.attendance.local

import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.MarkLabelsDto
import com.manbitna.app.api.MarkOpDto
import com.manbitna.app.api.MyRegisterItemDto
import com.manbitna.app.api.RegisterCanDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.RoomRef
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.api.SubmitIntentDto
import com.manbitna.app.api.SyncConflictDto
import com.manbitna.app.api.SyncRequestDto
import com.manbitna.app.api.TeacherOfRecordDto
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * The on-phone JSON of cached registers and sealed batches (004 R4). Private mirrors of the API
 * models, so the store does not change when an API model gains a field, and a stored value that
 * no longer decodes is treated as not cached rather than crashing the register.
 */
private val storeJson = Json {
    ignoreUnknownKeys = true
    encodeDefaults = true
}

@Serializable
private data class SessionJ(
    val id: String,
    val groupId: String,
    val groupLabel: String,
    val sessionDate: String,
    val startTime: String,
    val endTime: String,
    val roomId: String? = null,
    val roomName: String? = null,
    val status: String = "scheduled",
)

@Serializable
private data class RosterJ(
    val studentId: String,
    val name: String,
    val mark: String? = null,
    val submittedMark: String? = null,
    val corrected: Boolean = false,
    val markedAt: String? = null,
    val source: String? = null,
    val activity: Boolean = false,
    val announced: Boolean = false,
)

@Serializable
private data class ViewJ(
    val session: SessionJ,
    val scope: String,
    val status: String,
    val revision: Int,
    val dueAt: String,
    val overdue: Boolean,
    val teacherStaffId: String,
    val teacherName: String,
    val teacherSource: String,
    val labels: List<String>,
    val roster: List<RosterJ>,
    val submittedAt: String? = null,
    val releasedAt: String? = null,
    val correctionWindowEndsAt: String,
    val can: List<Boolean>,
    val serverTime: String,
)

@Serializable
private data class ItemJ(
    val session: SessionJ,
    val scope: String,
    val status: String,
    val dueAt: String,
    val cover: Boolean,
    val rosterSize: Int,
    val canWrite: Boolean,
    val view: String? = null,
)

@Serializable
private data class OpJ(val opId: String, val studentId: String, val mark: String? = null, val markedAt: String, val fromMark: String? = null)

@Serializable
private data class SubmitJ(val submittedAt: String, val studentIds: List<String>, val lateReason: String? = null)

@Serializable
private data class BatchJ(val batchId: String, val baseRevision: Int? = null, val ops: List<OpJ>, val submit: SubmitJ? = null)

@Serializable
private data class ConflictJ(val studentId: String, val serverMark: String? = null, val setByName: String? = null, val setAt: String)

private fun AttendanceSessionRef.j() = SessionJ(id, group.id, group.label, sessionDate, startTime, endTime, room?.id, room?.name, status)

private fun SessionJ.dto() = AttendanceSessionRef(
    id = id,
    group = GroupRef(groupId, groupLabel),
    sessionDate = sessionDate,
    startTime = startTime,
    endTime = endTime,
    room = if (roomId != null && roomName != null) RoomRef(roomId, roomName) else null,
    status = status,
)

fun encodeRegisterView(v: RegisterViewDto): String = storeJson.encodeToString(
    ViewJ.serializer(),
    ViewJ(
        session = v.session.j(),
        scope = v.scope,
        status = v.status,
        revision = v.revision,
        dueAt = v.dueAt,
        overdue = v.overdue,
        teacherStaffId = v.teacherOfRecord.staffId,
        teacherName = v.teacherOfRecord.name,
        teacherSource = v.teacherOfRecord.source,
        labels = listOf(v.labels.present, v.labels.absent, v.labels.late, v.labels.excused),
        roster = v.roster.map { RosterJ(it.studentId, it.name, it.mark, it.submittedMark, it.corrected, it.markedAt, it.source, it.activity, it.announced) },
        submittedAt = v.submittedAt,
        releasedAt = v.releasedAt,
        correctionWindowEndsAt = v.correctionWindowEndsAt,
        can = listOf(v.can.write, v.can.submit, v.can.correct, v.can.release, v.can.submitLate, v.can.excuse),
        serverTime = v.serverTime,
    ),
)

fun decodeRegisterView(json: String?): RegisterViewDto? = json?.let {
    runCatching {
        val j = storeJson.decodeFromString(ViewJ.serializer(), it)
        RegisterViewDto(
            session = j.session.dto(),
            scope = j.scope,
            status = j.status,
            revision = j.revision,
            dueAt = j.dueAt,
            overdue = j.overdue,
            teacherOfRecord = TeacherOfRecordDto(j.teacherStaffId, j.teacherName, j.teacherSource),
            labels = MarkLabelsDto(j.labels[0], j.labels[1], j.labels[2], j.labels[3]),
            roster = j.roster.map { r -> RosterEntryDto(r.studentId, r.name, r.mark, r.submittedMark, r.corrected, r.markedAt, source = r.source, activity = r.activity, announced = r.announced) },
            submittedAt = j.submittedAt,
            releasedAt = j.releasedAt,
            correctionWindowEndsAt = j.correctionWindowEndsAt,
            can = RegisterCanDto(j.can[0], j.can[1], j.can[2], j.can[3], j.can[4], j.can.getOrElse(5) { false }),
            serverTime = j.serverTime,
        )
    }.getOrNull()
}

fun encodeRegisterItem(item: MyRegisterItemDto): String = storeJson.encodeToString(
    ItemJ.serializer(),
    ItemJ(item.session.j(), item.scope, item.status, item.dueAt, item.cover, item.rosterSize, item.canWrite, item.view),
)

fun decodeRegisterItem(json: String?): MyRegisterItemDto? = json?.let {
    runCatching {
        val j = storeJson.decodeFromString(ItemJ.serializer(), it)
        MyRegisterItemDto(j.session.dto(), j.scope, j.status, j.dueAt, j.cover, j.rosterSize, j.canWrite, j.view)
    }.getOrNull()
}

/** Refused changes the person has not dealt with yet (004 FR-026); null when there are none. */
fun encodeConflicts(conflicts: List<SyncConflictDto>): String? = conflicts.takeIf { it.isNotEmpty() }?.let { all ->
    storeJson.encodeToString(ListSerializer(ConflictJ.serializer()), all.map { ConflictJ(it.studentId, it.serverMark, it.setByName, it.setAt) })
}

fun decodeConflicts(json: String?): List<SyncConflictDto> = json?.let {
    runCatching {
        storeJson.decodeFromString(ListSerializer(ConflictJ.serializer()), it).map { c -> SyncConflictDto(c.studentId, c.serverMark, c.setByName, c.setAt) }
    }.getOrNull()
}.orEmpty()

/** A sealed batch body; [decodeSyncRequest] returns exactly what was sealed (004 R3). */
fun encodeSyncRequest(req: SyncRequestDto): String = storeJson.encodeToString(
    BatchJ.serializer(),
    BatchJ(
        batchId = req.batchId,
        baseRevision = req.baseRevision,
        ops = req.ops.map { OpJ(it.opId, it.studentId, it.mark, it.markedAt, it.fromMark) },
        submit = req.submit?.let { SubmitJ(it.submittedAt, it.studentIds, it.lateReason) },
    ),
)

fun decodeSyncRequest(json: String): SyncRequestDto? = runCatching {
    val j = storeJson.decodeFromString(BatchJ.serializer(), json)
    SyncRequestDto(
        batchId = j.batchId,
        baseRevision = j.baseRevision,
        ops = j.ops.map { MarkOpDto(it.opId, it.studentId, it.mark, it.markedAt, it.fromMark) },
        submit = j.submit?.let { SubmitIntentDto(it.submittedAt, it.studentIds, it.lateReason) },
    )
}.getOrNull()
