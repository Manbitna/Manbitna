package com.manbitna.app.api

import org.json.JSONArray
import org.json.JSONObject

data class PaperSheet(val id: String, val number: Int, val title: String, val teacher: String, val group: String, val period: String, val stateLabel: String, val state: String)

data class PaperTeacher(val staffId: String, val name: String, val onPaper: Boolean)

data class PaperList(val sheets: List<PaperSheet>, val teachers: List<PaperTeacher>)

/** What a scan or a typed number answered: the sheet, the pile and what to say first. */
data class PaperCheckedIn(val sheet: PaperSheet, val returned: Int, val expected: Int, val warnings: List<String>)

data class PaperPupil(val id: String, val name: String)

/** A column of the sheet; [state] is open, sent, upcoming or cancelled. */
data class PaperSession(val id: String, val label: String, val state: String, val alerts: Boolean, val landing: Boolean, val students: List<String>)

data class PaperEntry(val sheet: PaperSheet, val students: List<PaperPupil>, val sessions: List<PaperSession>)

data class PaperReview(val present: Int, val exceptions: Int, val alerts: Boolean, val sent: Boolean)

/** Teachers on paper (059 contracts/openapi.yaml), director and administrator only. */
interface PaperApi {
    suspend fun list(): PaperList
    suspend fun setWork(staffId: String, onPaper: Boolean)
    suspend fun print(week: String): ByteArray
    /** [code] is what a camera read; a typed [number] stands for every page. */
    suspend fun checkIn(code: String? = null, number: Int? = null): PaperCheckedIn
    suspend fun undoReturn(sheetId: String)
    suspend fun entry(sheetId: String): PaperEntry
    suspend fun attendance(sheetId: String, batchId: String, sessionId: String, taken: Boolean, preview: Boolean, marks: Map<String, String>): PaperReview
}

class HttpPaperApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : PaperApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun list(): PaperList {
        val o = http.get("/paper/sheets")
        return PaperList(
            o.list("items").mapJson(::parseSheet),
            o.list("teachers").mapJson { PaperTeacher(it.getString("staff_id"), it.getString("name"), it.getBoolean("on_paper")) },
        )
    }

    override suspend fun setWork(staffId: String, onPaper: Boolean) {
        http.request("PUT", "/staff/$staffId/work", JSONObject().put("on_paper", onPaper))
    }

    override suspend fun print(week: String): ByteArray =
        http.request("POST", "/paper/print", JSONObject().put("week", week).put("parts", JSONArray().put("attendance")), pdf = true)
            .toByteArray(Charsets.ISO_8859_1)

    override suspend fun checkIn(code: String?, number: Int?): PaperCheckedIn {
        val body = JSONObject()
        if (code != null) body.put("code", code) else body.put("number", number)
        val o = JSONObject(http.request("POST", "/paper/check-in", body))
        return PaperCheckedIn(parseSheet(o.getJSONObject("sheet")), o.getInt("returned"), o.getInt("expected"), o.list("warnings").strings())
    }

    override suspend fun undoReturn(sheetId: String) {
        http.request("POST", "/paper/sheets/$sheetId/undo-return")
    }

    override suspend fun entry(sheetId: String): PaperEntry {
        val o = http.get("/paper/sheets/$sheetId")
        return PaperEntry(
            parseSheet(o.getJSONObject("sheet")),
            o.list("students").mapJson { PaperPupil(it.getString("id"), it.getString("name")) },
            o.list("sessions").mapJson {
                PaperSession(it.getString("id"), it.getString("label"), it.getString("state"), it.optBoolean("alerts"), it.optBoolean("landing"), it.list("students").strings())
            },
        )
    }

    override suspend fun attendance(sheetId: String, batchId: String, sessionId: String, taken: Boolean, preview: Boolean, marks: Map<String, String>): PaperReview {
        val exceptions = JSONArray()
        marks.forEach { (student, mark) -> exceptions.put(JSONObject().put("student_id", student).put("mark", mark)) }
        val body = JSONObject().put("batch_id", batchId).put("session_id", sessionId).put("taken", taken).put("preview", preview).put("exceptions", exceptions)
        val o = JSONObject(http.request("POST", "/paper/sheets/$sheetId/attendance", body))
        return PaperReview(o.getInt("present"), o.getInt("exceptions"), o.getBoolean("alerts"), o.getBoolean("sent"))
    }
}

private fun parseSheet(o: JSONObject) = PaperSheet(
    o.getString("id"), o.getInt("number"), o.optString("title"), o.optString("teacher"), o.optString("group"),
    o.optString("period"), o.optString("state_label"), o.optString("state"),
)
