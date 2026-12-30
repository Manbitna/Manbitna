package com.manbitna.app.api

import org.json.JSONArray
import org.json.JSONObject

/** One sheet as a row names it; [chipKind] is waiting, missing, with_teacher or done; [day] the oldest day still to enter. */
data class PaperSheet(
    val id: String, val number: Int, val name: String, val teacher: String, val whenText: String,
    val state: String, val chipKind: String, val chipLabel: String, val day: String?,
)

data class PaperTeacher(val staffId: String, val name: String, val onPaper: Boolean)

data class PaperList(val sheets: List<PaperSheet>, val counts: Map<String, Int>, val teachers: List<PaperTeacher>)

data class PaperResolved(val sheet: PaperSheet, val warnings: List<String>)

/** What a scan or a typed number answered: the sheet, the pile and what to say first. */
data class PaperCheckedIn(val sheet: PaperSheet, val returned: Int, val expected: Int, val warnings: List<String>)

data class PaperPupil(val id: String, val name: String)

/** A column of the sheet; [state] is open, sent, upcoming or cancelled. */
data class PaperSession(val id: String, val day: String, val state: String, val alerts: Boolean, val landing: Boolean, val students: List<String>)

data class PaperEntry(val sheet: PaperSheet, val students: List<PaperPupil>, val sessions: List<PaperSession>)

data class PaperReview(val present: Int, val exceptions: Int, val alerts: Boolean, val sent: Boolean)

/** Teachers on paper (059 contracts/openapi.yaml), director and administrator only. */
interface PaperApi {
    /** [view] is waiting, not_returned, unprinted or entered. */
    suspend fun list(view: String = "waiting"): PaperList
    /** The sheet a code names, without checking it in. */
    suspend fun resolve(code: String): PaperResolved
    /** How many pages [print] would make. */
    suspend fun pages(week: String, staffIds: List<String>): Int
    suspend fun setWork(staffId: String, onPaper: Boolean)
    suspend fun print(week: String, staffIds: List<String>): ByteArray
    /** [code] is what a camera read; a typed [number] stands for every page. */
    suspend fun checkIn(code: String? = null, number: Int? = null): PaperCheckedIn
    suspend fun undoReturn(sheetId: String)
    suspend fun entry(sheetId: String): PaperEntry
    suspend fun attendance(sheetId: String, batchId: String, sessionId: String, taken: Boolean, preview: Boolean, marks: Map<String, String>): PaperReview
}

class HttpPaperApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : PaperApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun list(view: String): PaperList {
        val o = http.get("/paper/sheets", "view" to view)
        val counts = o.getJSONObject("counts")
        return PaperList(
            o.list("items").mapJson(::parseSheet),
            counts.keys().asSequence().associateWith(counts::getInt),
            o.list("teachers").mapJson { PaperTeacher(it.getString("staff_id"), it.getString("name"), it.getBoolean("on_paper")) },
        )
    }

    override suspend fun resolve(code: String): PaperResolved {
        val o = JSONObject(http.request("POST", "/paper/sheets/resolve", JSONObject().put("code", code)))
        return PaperResolved(parseSheet(o.getJSONObject("sheet")), o.list("warnings").strings())
    }

    override suspend fun pages(week: String, staffIds: List<String>): Int =
        JSONObject(http.request("POST", "/paper/print/preview", printBody(week, staffIds))).getInt("pages")

    private fun printBody(week: String, staffIds: List<String>) =
        JSONObject().put("week", week).put("parts", JSONArray().put("attendance")).put("staff_ids", JSONArray(staffIds))

    override suspend fun setWork(staffId: String, onPaper: Boolean) {
        http.request("PUT", "/staff/$staffId/work", JSONObject().put("on_paper", onPaper))
    }

    override suspend fun print(week: String, staffIds: List<String>): ByteArray =
        http.request("POST", "/paper/print", printBody(week, staffIds), pdf = true).toByteArray(Charsets.ISO_8859_1)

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
                PaperSession(it.getString("id"), it.getString("day"), it.getString("state"), it.optBoolean("alerts"), it.optBoolean("landing"), it.list("students").strings())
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

private fun parseSheet(o: JSONObject): PaperSheet {
    val chip = o.getJSONObject("chip")
    return PaperSheet(
        o.getString("id"), o.getInt("number"), o.optString("name"), o.optString("teacher"), o.optString("when"),
        o.optString("state"), chip.getString("kind"), chip.getString("label"), o.str("day"),
    )
}
