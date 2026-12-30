package com.manbitna.app.api

import org.json.JSONObject

// 059 contracts/openapi.yaml: a family's report that a pupil will be absent. Days are inclusive.

/** The reasons, in the order of the sheet. */
val ABSENCE_CATEGORIES = listOf("illness", "appointment", "family", "travel", "other")

/** One version of a report, latest first in [AbsenceNotice.history]. The last three fields are for the office only. */
data class AbsenceVersion(
    val event: String,
    val firstDay: String,
    val lastDay: String,
    val at: String,
    val by: String,
    val byName: String? = null,
    val channel: String? = null,
    val reason: String? = null,
)

data class AbsenceNotice(
    val id: String,
    val studentId: String,
    val version: Int,
    val firstDay: String,
    val lastDay: String,
    /** Health data (FR-013): the office and the pupil's guardians only. Null once erased (FR-017). */
    val category: String?,
    val state: String,
    val started: Boolean,
    val canChange: Boolean,
    val canCancel: Boolean,
    val history: List<AbsenceVersion> = emptyList(),
) {
    /** Never the reason, so that no log or crash report holds it (FR-013). */
    override fun toString() = "AbsenceNotice($id, $version)"
}

data class AbsenceNotices(
    val today: String,
    val maxDays: Int,
    val maxDaysAhead: Int,
    val canReport: Boolean,
    val items: List<AbsenceNotice>,
)

/** The verified guardians of the pupil and the office; anyone else is refused (FR-012). */
interface AbsenceNoticesApi {
    suspend fun list(studentId: String): AbsenceNotices

    /** Sending the same [clientId] again adds nothing and answers with the report as it is. */
    suspend fun report(studentId: String, clientId: String, firstDay: String, lastDay: String, category: String, channel: String?): AbsenceNotice

    suspend fun change(notice: AbsenceNotice, firstDay: String, lastDay: String, category: String, reason: String?): AbsenceNotice

    suspend fun cancel(notice: AbsenceNotice, reason: String?): AbsenceNotice
}

class HttpAbsenceNoticesApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : AbsenceNoticesApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun list(studentId: String) = parseAbsenceNotices(http.get("/children/$studentId/absence-notices"))

    // `put` leaves out a null, as the contract's missing property.
    override suspend fun report(studentId: String, clientId: String, firstDay: String, lastDay: String, category: String, channel: String?) = send(
        "POST", "/children/$studentId/absence-notices",
        JSONObject().put("clientId", clientId).put("firstDay", firstDay).put("lastDay", lastDay).put("category", category).put("channel", channel),
    )

    override suspend fun change(notice: AbsenceNotice, firstDay: String, lastDay: String, category: String, reason: String?) = send(
        "PUT", "/absence-notices/${notice.id}",
        JSONObject().put("version", notice.version).put("firstDay", firstDay).put("lastDay", lastDay).put("category", category).put("reason", reason),
    )

    override suspend fun cancel(notice: AbsenceNotice, reason: String?) =
        send("POST", "/absence-notices/${notice.id}/cancel", JSONObject().put("version", notice.version).put("reason", reason))

    private suspend fun send(method: String, path: String, body: JSONObject) = parseAbsenceNotice(JSONObject(http.request(method, path, body)))
}

internal fun parseAbsenceNotices(o: JSONObject) = AbsenceNotices(
    today = o.getString("today"),
    maxDays = o.getInt("maxDays"),
    maxDaysAhead = o.getInt("maxDaysAhead"),
    canReport = o.optBoolean("canReport"),
    items = o.list("items").mapJson(::parseAbsenceNotice),
)

internal fun parseAbsenceNotice(o: JSONObject) = AbsenceNotice(
    id = o.getString("id"),
    studentId = o.getString("studentId"),
    version = o.getInt("version"),
    firstDay = o.getString("firstDay"),
    lastDay = o.getString("lastDay"),
    category = o.str("category"),
    state = o.getString("state"),
    started = o.optBoolean("started"),
    canChange = o.optBoolean("canChange"),
    canCancel = o.optBoolean("canCancel"),
    history = o.list("history").mapJson {
        AbsenceVersion(
            it.getString("event"), it.getString("firstDay"), it.getString("lastDay"), it.getString("at"), it.getString("by"),
            it.str("byName"), it.str("channel"), it.str("reason"),
        )
    },
)
