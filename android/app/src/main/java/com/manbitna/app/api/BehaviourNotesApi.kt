package com.manbitna.app.api

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

// 040 contracts/openapi.yaml. Kinds and motives arrive worded by the school for each pupil: the app shows
// every label as sent and never words a preset itself.

data class BehaviourMotive(val key: String, val label: String, val other: Boolean)
data class BehaviourKindChoice(val kind: String, val label: String, val motives: List<BehaviourMotive>)
data class BehaviourCompose(val studentName: String, val guardianRecipients: Int, val kinds: List<BehaviourKindChoice>)

data class BehaviourNoteTarget(val clientNoteId: String, val studentId: String)

/** One send (or preview): one note per pupil (FR-009), idempotent per [BehaviourNoteTarget.clientNoteId]. */
data class BehaviourNewNotes(
    val notes: List<BehaviourNoteTarget>,
    val kind: String,
    val motives: List<String>,
    val text: String?,
    val audience: String,
    val groupId: String? = null,
    val sessionRef: String? = null,
)

data class BehaviourVersion(
    val version: Int,
    val kind: String,
    val motiveLabels: List<String>,
    val text: String?,
    val reason: String?,
    val at: String,
)

data class BehaviourFamilyCopy(
    val studentName: String,
    val kind: String,
    val kindLabel: String,
    val motiveLabels: List<String>,
    val text: String?,
    val authorName: String,
    val directionWord: String?,
    val sentAt: String,
    val corrected: Boolean,
    val versions: List<BehaviourVersion>,
    val withdrawnReason: String?,
    /** `male`, `female` or null (the masculine form) for «من المعلّمة» and «سحبت المعلّمة». */
    val authorGender: String? = null,
    /** FR-046: `teacher` or `director`, the role held when writing; then who withdrew the note, by role and gender. */
    val authorRole: String? = null,
    val withdrawnByRole: String? = null,
    val withdrawnByGender: String? = null,
)

data class BehaviourEvent(
    val kind: String,
    val actorName: String,
    val at: String,
    val detail: String?,
    val actorGender: String? = null,
    /** FR-045: with `follow_up_cleared`, the follow-up happened rather than being cancelled. */
    val followUpDone: Boolean = false,
)

data class BehaviourNote(
    val id: String,
    val studentId: String,
    val studentName: String,
    val authorName: String?,
    val kind: String,
    val motiveLabels: List<String>,
    val audience: String,
    val sentAt: String,
    val unread: Boolean,
    val followUpOn: String?,
    val status: String,
    val authorGender: String? = null,
    val authorRole: String? = null,
)

data class BehaviourNoteDetail(
    val note: BehaviourNote,
    val versions: List<BehaviourVersion>,
    val events: List<BehaviourEvent>,
    val canCorrect: Boolean,
    val canWithdraw: Boolean,
    val familyThreadId: String?,
) {
    /** The version a correction must name (`expectedVersion`). */
    val currentVersion: Int get() = versions.maxOfOrNull { it.version } ?: 1
    val current: BehaviourVersion? get() = versions.maxByOrNull { it.version }
}

data class BehaviourSummary(val unread: Int, val incidents: Int, val followUpsDue: Int)
data class BehaviourNotePage(val items: List<BehaviourNote>, val next: String?, val summary: BehaviourSummary?)

data class BehaviourRecipient(val guardianId: String, val name: String, val relationship: String, val ticked: Boolean)
data class BehaviourForwardPreview(val recipients: List<BehaviourRecipient>, val copy: BehaviourFamilyCopy)

data class BehaviourStaffMessage(val id: String, val senderName: String, val text: String, val at: String)

data class BehaviourTermCounts(val praise: Int, val concern: Int, val incident: Int, val termLabel: String? = null)
data class BehaviourTimeline(val notes: List<BehaviourNote>, val termCounts: BehaviourTermCounts?)

/** Feed filters (`listBehaviourNotes`, `exportBehaviourNotes`). */
data class BehaviourFilter(
    val unread: Boolean = false,
    val kind: String? = null,
    val followUp: Boolean = false,
    val groupId: String? = null,
    val authorId: String? = null,
    val studentId: String? = null,
)

/** The 040 operations for one membership. */
interface BehaviourNotesApi {
    suspend fun compose(studentId: String): BehaviourCompose
    suspend fun preview(notes: BehaviourNewNotes): List<BehaviourFamilyCopy>
    suspend fun send(notes: BehaviourNewNotes): List<BehaviourNote>
    suspend fun list(filter: BehaviourFilter = BehaviourFilter(), cursor: String? = null): BehaviourNotePage
    suspend fun detail(noteId: String): BehaviourNoteDetail
    suspend fun correct(noteId: String, kind: String, motives: List<String>, text: String?, reason: String, expectedVersion: Int): BehaviourNoteDetail
    suspend fun withdraw(noteId: String, reason: String): BehaviourNoteDetail
    suspend fun acknowledge(noteId: String): BehaviourNoteDetail
    suspend fun forwardPreview(noteId: String): BehaviourForwardPreview
    suspend fun forward(noteId: String, guardianIds: List<String>, directionWord: String?, ackRequested: Boolean): BehaviourNoteDetail
    /** A date sets or moves the follow-up; without one, [done] closes it as done and otherwise it is cancelled (FR-045). */
    suspend fun setFollowUp(noteId: String, on: String?, done: Boolean = false): BehaviourNoteDetail
    /** [id] is fixed per call attempt, so a retried save is recorded once. */
    suspend fun recordContactOutcome(noteId: String, guardianId: String, outcome: String, note: String?, id: String? = null): BehaviourNoteDetail
    suspend fun staffMessages(noteId: String): List<BehaviourStaffMessage>
    suspend fun sendStaffMessage(noteId: String, id: String, text: String): BehaviourStaffMessage
    suspend fun studentNotes(studentId: String): BehaviourTimeline
    /** The director's CSV (FR-031a), as text for the share sheet. [purpose] is required and audited. */
    suspend fun export(filter: BehaviourFilter, purpose: String): String
    /** Notes per pupil written in this lesson that the caller may read, withdrawn ones left out (FR-002's row count). */
    suspend fun lessonCounts(sessionId: String): Map<String, Int>
    /** The guardian's copy behind a 005 child-specific item; [noticeId] is the item's notice id. */
    suspend fun familyNote(noticeId: String): BehaviourFamilyCopy
}

class HttpBehaviourNotesApi(
    baseUrl: String,
    private val membershipId: String,
    private val token: String,
    private val language: () -> String? = { null },
) : BehaviourNotesApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)
    private val root = schoolApiRoot(baseUrl)

    override suspend fun compose(studentId: String) = parseBehaviourCompose(http.get("/students/$studentId/behaviour-notes/compose"))

    override suspend fun preview(notes: BehaviourNewNotes) =
        JSONArray(http.request("POST", "/behaviour-notes/preview", notes.toJson())).mapJson(::parseFamilyCopy)

    override suspend fun send(notes: BehaviourNewNotes) =
        JSONArray(http.request("POST", "/behaviour-notes", notes.toJson())).mapJson(::parseBehaviourNote)

    override suspend fun list(filter: BehaviourFilter, cursor: String?) = http.get(
        "/behaviour-notes",
        "unread" to "true".takeIf { filter.unread }, "kind" to filter.kind, "followUp" to "true".takeIf { filter.followUp },
        "groupId" to filter.groupId, "authorId" to filter.authorId, "cursor" to cursor,
    ).let { o ->
        BehaviourNotePage(
            o.list("items").mapJson(::parseBehaviourNote),
            o.str("next"),
            o.obj("summary")?.let { BehaviourSummary(it.optInt("unread"), it.optInt("incidents"), it.optInt("followUpsDue")) },
        )
    }

    override suspend fun detail(noteId: String) = parseNoteDetail(http.get("/behaviour-notes/$noteId"))

    override suspend fun correct(noteId: String, kind: String, motives: List<String>, text: String?, reason: String, expectedVersion: Int) =
        post(
            "/behaviour-notes/$noteId/corrections",
            JSONObject().put("kind", kind).put("motives", JSONArray(motives)).putOpt("text", text?.trim()?.ifEmpty { null })
                .put("reason", reason).put("expectedVersion", expectedVersion),
        )

    override suspend fun withdraw(noteId: String, reason: String) =
        post("/behaviour-notes/$noteId/withdraw", JSONObject().put("reason", reason))

    override suspend fun acknowledge(noteId: String) = post("/behaviour-notes/$noteId/acknowledge", JSONObject())

    override suspend fun forwardPreview(noteId: String) = http.get("/behaviour-notes/$noteId/forward").let { o ->
        BehaviourForwardPreview(
            o.list("recipients").mapJson {
                BehaviourRecipient(it.optString("guardianId"), it.optString("name"), it.optString("relationship"), it.optBoolean("ticked"))
            },
            parseFamilyCopy(o.obj("copy") ?: JSONObject()),
        )
    }

    override suspend fun forward(noteId: String, guardianIds: List<String>, directionWord: String?, ackRequested: Boolean) =
        post(
            "/behaviour-notes/$noteId/forward",
            JSONObject().put("guardianIds", JSONArray(guardianIds)).putOpt("directionWord", directionWord?.trim()?.ifEmpty { null })
                .put("ackRequested", ackRequested),
        )

    override suspend fun setFollowUp(noteId: String, on: String?, done: Boolean) =
        parseNoteDetail(JSONObject(http.request("PUT", "/behaviour-notes/$noteId/follow-up", if (done) JSONObject().put("done", true) else JSONObject().put("on", on ?: JSONObject.NULL))))

    override suspend fun recordContactOutcome(noteId: String, guardianId: String, outcome: String, note: String?, id: String?) =
        post(
            "/behaviour-notes/$noteId/contact-outcome",
            JSONObject().putOpt("id", id).put("guardianId", guardianId).put("outcome", outcome).putOpt("note", note?.trim()?.ifEmpty { null }),
        )

    override suspend fun lessonCounts(sessionId: String): Map<String, Int> =
        http.getArray("/sessions/$sessionId/behaviour-note-counts").mapJson { it.optString("studentId") to it.optInt("count") }.toMap()

    override suspend fun staffMessages(noteId: String) =
        http.getArray("/behaviour-notes/$noteId/staff-messages").mapJson(::parseStaffMessage)

    override suspend fun sendStaffMessage(noteId: String, id: String, text: String) =
        parseStaffMessage(JSONObject(http.request("POST", "/behaviour-notes/$noteId/staff-messages", JSONObject().put("id", id).put("text", text))))

    override suspend fun studentNotes(studentId: String) = http.get("/students/$studentId/behaviour-notes").let { o ->
        BehaviourTimeline(
            o.list("notes").mapJson(::parseBehaviourNote),
            o.obj("termCounts")?.let { BehaviourTermCounts(it.optInt("praise"), it.optInt("concern"), it.optInt("incident"), it.str("termLabel")) },
        )
    }

    // The CSV is not JSON, so it does not go through MembershipHttp's JSON check.
    override suspend fun export(filter: BehaviourFilter, purpose: String): String = withContext(Dispatchers.IO) {
        val query = listOf(
            "studentId" to filter.studentId, "kind" to filter.kind, "groupId" to filter.groupId,
            "authorId" to filter.authorId, "purpose" to purpose,
        ).filter { !it.second.isNullOrEmpty() }.joinToString("&") { (k, v) -> "$k=${URLEncoder.encode(v!!, "UTF-8")}" }
        translatingTransport {
            val conn = (URL("$root/api/v1/m/$membershipId/behaviour-notes/export?$query").openConnection() as HttpURLConnection).apply {
                connectTimeout = CONNECT_TIMEOUT_MS
                readTimeout = READ_TIMEOUT_MS
                setRequestProperty("Accept", "text/csv")
                setRequestProperty("Authorization", "Bearer $token")
                language()?.takeIf { it.isNotBlank() }?.let { setRequestProperty("Accept-Language", it) }
            }
            try {
                val code = conn.responseCode
                val text = (if (code in 200..299) conn.inputStream else conn.errorStream)
                    ?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }.orEmpty()
                if (code !in 200..299) throw ProblemException(parseProblem(code, text))
                text
            } finally {
                conn.disconnect()
            }
        }
    }

    override suspend fun familyNote(noticeId: String) = parseFamilyCopy(http.get("/family/items/$noticeId/behaviour-note"))

    private suspend fun post(path: String, body: JSONObject) = parseNoteDetail(JSONObject(http.request("POST", path, body)))
}

internal fun BehaviourNewNotes.toJson(): JSONObject = JSONObject()
    .put("notes", JSONArray(notes.map { JSONObject().put("clientNoteId", it.clientNoteId).put("studentId", it.studentId) }))
    .put("kind", kind)
    .put("motives", JSONArray(motives))
    .putOpt("text", text?.trim()?.ifEmpty { null })
    .put("audience", audience)
    .putOpt("groupId", groupId)
    .putOpt("sessionRef", sessionRef)

internal fun parseNewNotes(o: JSONObject) = BehaviourNewNotes(
    notes = o.list("notes").mapJson { BehaviourNoteTarget(it.optString("clientNoteId"), it.optString("studentId")) },
    kind = o.optString("kind"),
    motives = o.list("motives").strings(),
    text = o.str("text"),
    audience = o.optString("audience"),
    groupId = o.str("groupId"),
    sessionRef = o.str("sessionRef"),
)

internal fun parseBehaviourCompose(o: JSONObject) = BehaviourCompose(
    o.optString("studentName"),
    o.optInt("guardianRecipients"),
    o.list("kinds").mapJson { k ->
        BehaviourKindChoice(
            k.optString("kind"), k.optString("label"),
            k.list("motives").mapJson { BehaviourMotive(it.optString("key"), it.optString("label"), it.optBoolean("other")) },
        )
    },
)

private fun parseVersion(o: JSONObject) = BehaviourVersion(
    o.optInt("version"), o.optString("kind"), o.list("motiveLabels").strings(), o.str("text"), o.str("reason"), o.optString("at"),
)

internal fun parseFamilyCopy(o: JSONObject) = BehaviourFamilyCopy(
    studentName = o.optString("studentName"),
    kind = o.optString("kind"),
    kindLabel = o.optString("kindLabel"),
    motiveLabels = o.list("motiveLabels").strings(),
    text = o.str("text"),
    authorName = o.optString("authorName"),
    directionWord = o.str("directionWord"),
    sentAt = o.optString("sentAt"),
    corrected = o.optBoolean("corrected"),
    versions = o.list("versions").mapJson(::parseVersion),
    withdrawnReason = o.str("withdrawnReason"),
    authorGender = o.str("authorGender"),
    authorRole = o.str("authorRole"),
    withdrawnByRole = o.str("withdrawnByRole"),
    withdrawnByGender = o.str("withdrawnByGender"),
)

internal fun parseBehaviourNote(o: JSONObject) = BehaviourNote(
    id = o.optString("id"),
    studentId = o.optString("studentId"),
    studentName = o.optString("studentName"),
    authorName = o.str("authorName"),
    kind = o.optString("kind"),
    motiveLabels = o.list("motiveLabels").strings(),
    audience = o.optString("audience"),
    sentAt = o.optString("sentAt"),
    unread = o.optBoolean("unread"),
    followUpOn = o.str("followUpOn"),
    status = o.optString("status"),
    authorGender = o.str("authorGender"),
    authorRole = o.str("authorRole"),
)

internal fun parseNoteDetail(o: JSONObject) = BehaviourNoteDetail(
    note = parseBehaviourNote(o),
    versions = o.list("versions").mapJson(::parseVersion),
    events = o.list("events").mapJson { BehaviourEvent(it.optString("kind"), it.optString("actorName"), it.optString("at"), it.str("detail"), it.str("actorGender"), it.optBoolean("followUpDone")) },
    canCorrect = o.optBoolean("canCorrect"),
    canWithdraw = o.optBoolean("canWithdraw"),
    familyThreadId = o.str("familyThreadId"),
)

private fun parseStaffMessage(o: JSONObject) =
    BehaviourStaffMessage(o.optString("id"), o.optString("senderName"), o.optString("text"), o.optString("at"))
