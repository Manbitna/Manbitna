package com.manbitna.app.api

import org.json.JSONObject

data class SuggestionAccess(
    val visible: Boolean,
    val canSend: Boolean,
    val canReview: Boolean,
    val staffEnabled: Boolean,
    val guardiansEnabled: Boolean,
)

data class SuggestionEvent(val state: String, val at: String, val explanation: String?, val correctionReason: String?)

data class Suggestion(
    val id: String,
    val text: String,
    val sentAt: String,
    val state: String,
    val version: Int,
    val unseen: Boolean,
    val authorName: String?,
    val authorRole: String?,
    val events: List<SuggestionEvent>,
) {
    val decided: Boolean get() = state == "adopted" || state == "deferred"
}

data class SuggestionPage(val items: List<Suggestion>, val nextCursor: String?)

/** The suggestion box endpoints (030 contracts/openapi.yaml). */
interface SuggestionsApi {
    suspend fun access(): SuggestionAccess
    suspend fun list(answered: Boolean, cursor: String?): SuggestionPage
    suspend fun send(id: String, text: String): Suggestion
    suspend fun detail(id: String): Suggestion
    suspend fun act(id: String, version: Int, state: String, explanation: String?, correctionReason: String?): Suggestion
    suspend fun participation(staff: Boolean, guardians: Boolean, reason: String): SuggestionAccess
}

class HttpSuggestionsApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : SuggestionsApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun access(): SuggestionAccess = parseAccess(http.get("/suggestions/access"))

    override suspend fun list(answered: Boolean, cursor: String?): SuggestionPage =
        http.get("/suggestions", "state" to if (answered) "answered" else "open", "cursor" to cursor).let {
            SuggestionPage(it.list("items").mapJson(::parseSuggestion), it.str("nextCursor"))
        }

    override suspend fun send(id: String, text: String): Suggestion =
        parseSuggestion(JSONObject(http.request("POST", "/suggestions", JSONObject().put("id", id).put("text", text))))

    override suspend fun detail(id: String): Suggestion = parseSuggestion(http.get("/suggestions/$id"))

    override suspend fun act(id: String, version: Int, state: String, explanation: String?, correctionReason: String?): Suggestion {
        val body = JSONObject().put("version", version).put("state", state)
            .putOpt("explanation", explanation).putOpt("correctionReason", correctionReason)
        return parseSuggestion(JSONObject(http.request("POST", "/suggestions/$id/events", body)))
    }

    override suspend fun participation(staff: Boolean, guardians: Boolean, reason: String): SuggestionAccess {
        val body = JSONObject().put("staff", staff).put("guardians", guardians).put("reason", reason)
        return parseAccess(JSONObject(http.request("PUT", "/suggestions/participation", body)))
    }
}

private fun parseAccess(o: JSONObject) = SuggestionAccess(
    o.optBoolean("visible"), o.optBoolean("canSend"), o.optBoolean("canReview"),
    o.optBoolean("staffEnabled"), o.optBoolean("guardiansEnabled"),
)

internal fun parseSuggestion(o: JSONObject) = Suggestion(
    o.getString("id"), o.optString("text"), o.optString("sentAt"), o.optString("state"), o.optInt("version"),
    o.optBoolean("unseen"), o.str("authorName"), o.str("authorRole"),
    o.list("events").mapJson { e ->
        SuggestionEvent(e.optString("state"), e.optString("at"), e.str("explanation"), e.str("correctionReason"))
    },
)
