package com.manbitna.app.sessioncancel

import com.manbitna.app.api.MembershipHttp
import com.manbitna.app.api.obj
import com.manbitna.app.api.str
import com.manbitna.app.presence.PresenceGroupPreview
import com.manbitna.app.presence.parseGroupPreview
import org.json.JSONObject

/** openapi `SessionCancelPreview` (038, tag `session-cancel`): the school decides what this person may do. */
data class SessionCancelPreview(
    val sessionId: String,
    val revision: String,
    val sessionLabel: String,
    val teacherName: String? = null,
    val cancelled: Boolean = false,
    val canCancel: Boolean = false,
    val refusal: String? = null,
    val canRestore: Boolean = false,
    val canCallGuardians: Boolean = false,
    val reasonRequired: Boolean = true,
    val suggestedReason: String? = null,
    val noticeOffered: Boolean = false,
    val noticeTicked: Boolean = false,
    val guardianCount: Int = 0,
    val noticePreview: String? = null,
    val callOffered: Boolean = false,
    val callTicked: Boolean = false,
    val officeWillBeAlerted: Boolean = false,
    val openPresenceGroupId: String? = null,
    val call: PresenceGroupPreview? = null,
)

data class SessionCancelInput(
    val cancellationId: String,
    val revision: String,
    val reason: String?,
    val reasonText: String?,
    val notifyFamilies: Boolean,
    val callGuardians: Boolean,
    val waitingPlace: String?,
)

interface SessionCancelApi {
    suspend fun preview(sessionId: String): SessionCancelPreview
    /** The group request it sent, when guardians were called. */
    suspend fun cancel(sessionId: String, input: SessionCancelInput): String?
    suspend fun restore(sessionId: String)
    suspend fun callGuardians(sessionId: String, waitingPlace: String?): String?
    suspend fun seen(sessionId: String)
}

class HttpSessionCancelApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : SessionCancelApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun preview(sessionId: String) = parseSessionCancelPreview(http.get("/sessions/$sessionId/cancellation"))
    override suspend fun cancel(sessionId: String, input: SessionCancelInput): String? =
        JSONObject(http.request("POST", "/sessions/$sessionId/cancellation", sessionCancelJson(input))).str("presenceGroupId")
    override suspend fun restore(sessionId: String) {
        http.request("POST", "/sessions/$sessionId/restoration", JSONObject())
    }
    override suspend fun callGuardians(sessionId: String, waitingPlace: String?): String? =
        JSONObject(http.request("POST", "/sessions/$sessionId/presence-group", JSONObject().putOpt("waitingPlace", waitingPlace))).str("presenceGroupId")
    override suspend fun seen(sessionId: String) {
        http.request("POST", "/sessions/$sessionId/cancellation/seen", JSONObject())
    }
}

internal fun sessionCancelJson(input: SessionCancelInput): JSONObject = JSONObject()
    .put("cancellationId", input.cancellationId).put("revision", input.revision)
    .putOpt("reason", input.reason).putOpt("reasonText", input.reasonText)
    .put("notifyFamilies", input.notifyFamilies).put("callGuardians", input.callGuardians)
    .putOpt("waitingPlace", input.waitingPlace)

internal fun parseSessionCancelPreview(o: JSONObject) = SessionCancelPreview(
    sessionId = o.getString("sessionId"),
    revision = o.getString("revision"),
    sessionLabel = o.optString("sessionLabel"),
    teacherName = o.str("teacherName"),
    cancelled = o.optString("status") == "cancelled",
    canCancel = o.optBoolean("canCancel"),
    refusal = o.str("refusal"),
    canRestore = o.optBoolean("canRestore"),
    canCallGuardians = o.optBoolean("canCallGuardians"),
    reasonRequired = o.optBoolean("reasonRequired", true),
    suggestedReason = o.str("suggestedReason"),
    noticeOffered = o.optBoolean("noticeOffered"),
    noticeTicked = o.optBoolean("noticeTicked"),
    guardianCount = o.optInt("guardianCount"),
    noticePreview = o.str("noticePreview"),
    callOffered = o.optBoolean("callOffered"),
    callTicked = o.optBoolean("callTicked"),
    officeWillBeAlerted = o.optBoolean("officeWillBeAlerted"),
    openPresenceGroupId = o.str("openPresenceGroupId"),
    call = o.obj("call")?.let(::parseGroupPreview),
)
