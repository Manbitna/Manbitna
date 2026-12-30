package com.manbitna.app.presence

import com.manbitna.app.api.MembershipHttp
import com.manbitna.app.api.int
import com.manbitna.app.api.list
import com.manbitna.app.api.mapJson
import com.manbitna.app.api.obj
import com.manbitna.app.api.str
import org.json.JSONArray
import org.json.JSONObject

/** Models of `specs/038-guardian-presence-request/contracts/openapi.yaml` (0.2.0, camelCase). */
data class PresenceAnswer(
    val kind: String,
    val label: String,
    val etaMin: Int? = null,
    val otherName: String? = null,
    val otherRelationship: String? = null,
    val slotId: String? = null,
    val proposedAt: String? = null,
    val at: String = "",
)

data class PresenceSlot(val id: String, val startsAt: String, val durationMin: Int, val label: String)

data class PresenceGuardianRow(
    val guardianId: String,
    val name: String,
    val relationship: String,
    val state: String,
    val stateLabel: String,
    val answer: PresenceAnswer?,
    val appActive: Boolean,
    val openedAt: String?,
)

data class PresenceCoGuardian(val name: String, val relationship: String, val answer: PresenceAnswer?)

data class PresenceHistoryEvent(val kind: String, val at: String, val actor: String, val label: String)

data class PresenceCounts(
    val coming: Int, val someoneElse: Int, val callMe: Int, val noAnswer: Int,
    val notReached: Int, val handedOver: Int, val answered: Int, val total: Int,
    val noGuardian: Int = 0,
)

/** The guardian's answer buttons, gendered by the server (FR-013). */
data class PresenceLabels(val coming: String, val someoneElse: String, val callMe: String, val waiting: String)

data class PresenceHandover(val collector: String, val at: String, val recordedBy: String)

data class PresenceDetail(
    val id: String,
    val viewer: String,
    val studentId: String,
    val studentName: String,
    val title: String,
    val urgency: String,
    val reasonLabel: String?,
    val note: String?,
    val waitingPlace: String?,
    val subject: String?,
    val message: String?,
    val slots: List<PresenceSlot>,
    val slotPolicy: String?,
    val replyBy: String?,
    val state: String,
    val stateLabel: String,
    val sentAt: String,
    val sentBy: String,
    val groupId: String?,
    val escalated: Boolean,
    val myAnswer: PresenceAnswer?,
    val labels: PresenceLabels?,
    val coGuardians: List<PresenceCoGuardian>,
    val schoolPhone: String?,
    val canAnswer: Boolean,
    val recipients: List<PresenceGuardianRow>,
    val counts: PresenceCounts?,
    val canCall: Boolean,
    val handover: PresenceHandover?,
    val cancelReason: String?,
    val history: List<PresenceHistoryEvent>,
    /** FR-065: no verified guardian received the request; [stateLabel] says so and nobody can be reminded. */
    val noGuardian: Boolean = false,
) {
    val urgent: Boolean get() = urgency == URGENT
    val open: Boolean get() = state == "open"
    val office: Boolean get() = viewer == "office"
}

data class PresenceRecipient(
    val guardianId: String,
    val name: String,
    val relationship: String,
    val selected: Boolean,
    val receivesAttendance: Boolean,
    val numberVerified: Boolean,
    val appActive: Boolean,
)

data class PresenceRecipientPage(
    val studentName: String,
    val guardians: List<PresenceRecipient>,
    val escalationMinutes: Int,
    val openUrgentRequestId: String?,
    val pushPreview: String,
    /** Linked but not verified, so never a recipient (002 FR-030): id and name. */
    val unverified: List<Pair<String, String>> = emptyList(),
)

data class PresenceExcluded(val studentId: String, val name: String, val cause: String, val causeLabel: String)

data class PresenceGroupPreview(
    val pupilCount: Int,
    val recipientCount: Int,
    val withoutAppCount: Int,
    val excluded: List<PresenceExcluded>,
    val messagePreview: String,
    /** FR-065: included pupils with no verified guardian to receive it. */
    val withoutRecipient: Int = 0,
)

data class PresenceTrackingRow(
    val requestId: String,
    val groupId: String?,
    val studentId: String,
    val studentName: String,
    val urgent: Boolean,
    val firstGuardian: String?,
    val state: String,
    val stateLabel: String,
    val answerLabel: String?,
    val minutesSince: Int,
    val answered: Boolean,
    val escalated: Boolean,
    /** The waiting time in words from the server («ساعتين و14 دقيقة»); null from an older server. */
    val sinceLabel: String? = null,
)

/** FR-065: guardians a reminder reaches, and those to call instead; none reached means nothing was recorded. */
data class PresenceReminder(val reminded: Int, val unreachable: Int)

data class PresenceGroup(
    val groupId: String,
    val sessionLabel: String,
    val waitingPlace: String,
    val counts: PresenceCounts,
    val repliesLabel: String,
    val escalatedTo: String?,
    val rows: List<PresenceTrackingRow>,
    /** FR-065: the rows offer the call (contact permission). */
    val canCall: Boolean = false,
)

data class PresenceSlotInput(val startsAt: String, val durationMin: Int)

data class PresenceInput(
    val urgency: String,
    val recipientGuardianIds: List<String>,
    val reason: String? = null,
    val note: String? = null,
    val subject: String? = null,
    val message: String? = null,
    val slotPolicy: String? = null,
    val slots: List<PresenceSlotInput> = emptyList(),
    val replyBy: String? = null,
    val confirmNoRecipient: Boolean = false,
)

data class PresenceAnswerInput(
    val kind: String,
    val etaMin: Int? = null,
    val otherName: String? = null,
    val otherRelationship: String? = null,
    val slotId: String? = null,
    val proposedAt: String? = null,
    val source: String = "app",
)

data class PresenceHandoverInput(
    val collectorKind: String,
    val guardianId: String? = null,
    val collectorName: String? = null,
    val collectorRelationship: String? = null,
)

/** A 004 contact attempt started from the call sheet with purpose `presence_request` (FR-024). */
data class PresenceCall(val attemptId: String, val tel: String?)

const val URGENT = "urgent"
const val NON_URGENT = "nonUrgent"
const val PRESENCE_ITEM_TYPE = "presence_request"

interface PresenceApi {
    suspend fun detail(id: String): PresenceDetail
    suspend fun answer(id: String, input: PresenceAnswerInput): PresenceDetail
    suspend fun recipients(studentId: String, urgency: String): PresenceRecipientPage
    suspend fun send(studentId: String, input: PresenceInput): PresenceDetail
    suspend fun list(state: String = "open"): List<PresenceTrackingRow>
    suspend fun group(groupId: String): PresenceGroup
    suspend fun remind(id: String): PresenceReminder
    suspend fun handover(id: String, input: PresenceHandoverInput): PresenceDetail
    suspend fun cancel(id: String, reason: String): PresenceDetail
    suspend fun close(id: String): PresenceDetail
    suspend fun startCall(studentId: String, guardianId: String, requestId: String, clientId: String): PresenceCall
    suspend fun recordOutcome(attemptId: String, outcome: String)
}

class HttpPresenceApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : PresenceApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    private suspend fun post(path: String, body: JSONObject = JSONObject()) = JSONObject(http.request("POST", path, body))

    override suspend fun detail(id: String) = parseDetail(http.get("/presence-requests/$id"))
    override suspend fun answer(id: String, input: PresenceAnswerInput) =
        parseDetail(post("/presence-requests/$id/answers", answerJson(input)))
    override suspend fun recipients(studentId: String, urgency: String) =
        parseRecipients(http.get("/students/$studentId/presence-requests/recipients", "urgency" to urgency))
    override suspend fun send(studentId: String, input: PresenceInput) =
        parseDetail(post("/students/$studentId/presence-requests", inputJson(input)))
    override suspend fun group(groupId: String) = parseGroup(http.get("/presence-request-groups/$groupId"))
    override suspend fun list(state: String) = http.get("/presence-requests", "state" to state).list("rows").mapJson(::parseRow)
    override suspend fun remind(id: String) = post("/presence-requests/$id/reminders").let { PresenceReminder(it.optInt("reminded"), it.optInt("unreachable")) }
    override suspend fun handover(id: String, input: PresenceHandoverInput) =
        parseDetail(post("/presence-requests/$id/handover", handoverJson(input)))
    override suspend fun cancel(id: String, reason: String) =
        parseDetail(post("/presence-requests/$id/cancel", JSONObject().put("reason", reason)))
    override suspend fun close(id: String) = parseDetail(post("/presence-requests/$id/close"))

    // The 004 call sheet endpoints are snake_case (see the 038 contract's description).
    override suspend fun startCall(studentId: String, guardianId: String, requestId: String, clientId: String): PresenceCall {
        val body = JSONObject().put("client_id", clientId).put("guardian_id", guardianId)
            .put("purpose", PRESENCE_ITEM_TYPE).put("presence_request_id", requestId)
        val o = post("/students/$studentId/contact-attempts", body)
        return PresenceCall(o.getJSONObject("attempt").getString("id"), o.str("tel"))
    }

    override suspend fun recordOutcome(attemptId: String, outcome: String) {
        post("/contact-attempts/$attemptId/outcome", JSONObject().put("outcome", outcome))
    }
}

internal fun answerJson(input: PresenceAnswerInput): JSONObject = JSONObject().put("kind", input.kind)
    .putOpt("etaMin", input.etaMin).putOpt("otherName", input.otherName).putOpt("otherRelationship", input.otherRelationship)
    .putOpt("slotId", input.slotId).putOpt("proposedAt", input.proposedAt).put("source", input.source)

internal fun inputJson(input: PresenceInput): JSONObject = JSONObject()
    .put("urgency", input.urgency)
    .put("recipientGuardianIds", JSONArray(input.recipientGuardianIds))
    .putOpt("reason", input.reason).putOpt("note", input.note)
    .putOpt("subject", input.subject).putOpt("message", input.message)
    .putOpt("slotPolicy", input.slotPolicy).putOpt("replyBy", input.replyBy)
    .put("slots", JSONArray(input.slots.map { JSONObject().put("startsAt", it.startsAt).put("durationMin", it.durationMin) }))
    .put("confirmNoRecipient", input.confirmNoRecipient)

internal fun handoverJson(input: PresenceHandoverInput): JSONObject = JSONObject().put("collectorKind", input.collectorKind)
    .putOpt("guardianId", input.guardianId).putOpt("collectorName", input.collectorName)
    .putOpt("collectorRelationship", input.collectorRelationship)

private fun parseAnswer(o: JSONObject?): PresenceAnswer? = o?.let {
    PresenceAnswer(
        it.optString("kind"), it.optString("label"), it.int("etaMin"), it.str("otherName"), it.str("otherRelationship"),
        it.str("slotId"), it.str("proposedAt"), it.optString("at"),
    )
}

private fun parseCounts(o: JSONObject?): PresenceCounts? = o?.let {
    PresenceCounts(
        it.optInt("coming"), it.optInt("someoneElse"), it.optInt("callMe"), it.optInt("noAnswer"),
        it.optInt("notReached"), it.optInt("handedOver"), it.optInt("answered"), it.optInt("total"), it.optInt("noGuardian"),
    )
}

internal fun parseDetail(o: JSONObject) = PresenceDetail(
    id = o.getString("id"),
    viewer = o.optString("viewer", "guardian"),
    studentId = o.optString("studentId"),
    studentName = o.optString("studentName"),
    title = o.optString("title"),
    urgency = o.optString("urgency", URGENT),
    reasonLabel = o.str("reasonLabel"),
    note = o.str("note"),
    waitingPlace = o.str("waitingPlace"),
    subject = o.str("subject"),
    message = o.str("message"),
    slots = o.list("slots").mapJson { PresenceSlot(it.optString("id"), it.optString("startsAt"), it.optInt("durationMin"), it.optString("label")) },
    slotPolicy = o.str("slotPolicy"),
    replyBy = o.str("replyBy"),
    state = o.optString("state", "open"),
    stateLabel = o.optString("stateLabel"),
    sentAt = o.optString("sentAt"),
    sentBy = o.optString("sentBy"),
    groupId = o.str("groupId"),
    escalated = o.optBoolean("escalated"),
    myAnswer = parseAnswer(o.obj("myAnswer")),
    labels = o.obj("labels")?.let { PresenceLabels(it.optString("coming"), it.optString("someoneElse"), it.optString("callMe"), it.optString("waiting")) },
    coGuardians = o.list("coGuardians").mapJson { PresenceCoGuardian(it.optString("name"), it.optString("relationship"), parseAnswer(it.obj("answer"))) },
    schoolPhone = o.str("schoolPhone"),
    canAnswer = o.optBoolean("canAnswer"),
    recipients = o.list("recipients").mapJson {
        PresenceGuardianRow(
            it.optString("guardianId"), it.optString("name"), it.optString("relationship"), it.optString("state"),
            it.optString("stateLabel"), parseAnswer(it.obj("answer")), it.optBoolean("appActive"), it.str("openedAt"),
        )
    },
    counts = parseCounts(o.obj("counts")),
    canCall = o.optBoolean("canCall"),
    handover = o.obj("handover")?.let { PresenceHandover(it.optString("collector"), it.optString("at"), it.optString("recordedBy")) },
    cancelReason = o.str("cancelReason"),
    history = o.list("history").mapJson { PresenceHistoryEvent(it.optString("kind"), it.optString("at"), it.optString("actor"), it.optString("label")) },
    noGuardian = o.optBoolean("noGuardian"),
)

internal fun parseRecipients(o: JSONObject) = PresenceRecipientPage(
    o.optString("studentName"),
    o.list("guardians").mapJson {
        PresenceRecipient(
            it.optString("guardianId"), it.optString("name"), it.optString("relationship"), it.optBoolean("selected"),
            it.optBoolean("receivesAttendance"), it.optBoolean("numberVerified"), it.optBoolean("appActive"),
        )
    },
    o.optInt("escalationMinutes", 10),
    o.str("openUrgentRequestId"),
    o.optString("pushPreview"),
    o.list("unverifiedGuardians").mapJson { it.optString("guardianId") to it.optString("name") },
)

internal fun parseGroupPreview(o: JSONObject) = PresenceGroupPreview(
    o.optInt("pupilCount"), o.optInt("recipientCount"), o.optInt("withoutAppCount"),
    o.list("excluded").mapJson { PresenceExcluded(it.optString("studentId"), it.optString("name"), it.optString("cause"), it.optString("causeLabel")) },
    o.optString("messagePreview"),
    o.optInt("withoutRecipient"),
)

private fun parseRow(o: JSONObject) = PresenceTrackingRow(
    o.optString("requestId"), o.str("groupId"), o.optString("studentId"), o.optString("studentName"), o.optBoolean("urgent"),
    o.str("firstGuardian"), o.optString("state"), o.optString("stateLabel"), o.str("answerLabel"), o.optInt("minutesSince"),
    o.optBoolean("answered"), o.optBoolean("escalated"), o.str("sinceLabel"),
)

internal fun parseGroup(o: JSONObject) = PresenceGroup(
    o.getString("groupId"), o.optString("sessionLabel"), o.optString("waitingPlace"),
    parseCounts(o.obj("counts")) ?: PresenceCounts(0, 0, 0, 0, 0, 0, 0, 0),
    o.optString("repliesLabel"), o.str("escalatedTo"), o.list("rows").mapJson(::parseRow), o.optBoolean("canCall"),
)
