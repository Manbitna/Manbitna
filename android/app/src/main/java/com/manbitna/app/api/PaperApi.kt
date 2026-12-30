package com.manbitna.app.api

import org.json.JSONArray
import org.json.JSONObject

/** One sheet as a row names it; [chipKind] is waiting, missing, with_teacher or done; [day] the oldest day still to enter. */
data class PaperSheet(
    val id: String, val number: Int, val name: String, val teacher: String, val whenText: String,
    val state: String, val chipKind: String, val chipLabel: String, val day: String?, val kind: String = "attendance",
    val layout: Int = 1, val pages: Int = 1,
    val replacedBy: String? = null, val replacedByNumber: Int? = null, val replacedOn: String? = null,
)

data class PaperForm(val kind: String, val staffId: String?, val teacher: String?)

data class PaperTeacher(val staffId: String, val name: String, val onPaper: Boolean)

data class PaperList(val sheets: List<PaperSheet>, val counts: Map<String, Int>, val teachers: List<PaperTeacher>)

data class PaperResolved(
    val sheet: PaperSheet?, val warnings: List<String> = emptyList(),
    val page: Int? = null, val sessionId: String? = null, val entry: PaperEntry? = null, val form: PaperForm? = null,
    val memo: PaperMemo? = null,
)

/** What a scan or a typed number answered: the sheet, the pile and what to say first. */
data class PaperCheckedIn(val sheet: PaperSheet, val returned: Int, val expected: Int, val warnings: List<String>)

data class PaperPupil(val id: String, val name: String)

/** A column of the sheet; [state] is open, sent, upcoming or cancelled. */
data class PaperSession(val id: String, val day: String, val state: String, val alerts: Boolean, val landing: Boolean, val students: List<String>)

data class PaperEntry(
    val sheet: PaperSheet, val students: List<PaperPupil>, val sessions: List<PaperSession>,
    val pageSize: Int = 20, val printedStudents: List<String> = emptyList(),
)

data class PaperReview(
    val present: Int, val exceptions: Int, val alerts: Boolean, val sent: Boolean,
    val fromPhoto: Boolean = false, val sourceLabel: String = "",
)

data class PaperChoice(val value: String, val label: String)

/** A pupil of a recitation or start sheet, with what the sheet printed for them; [unit] and [size] are the start sheet's current choice. */
data class PaperMemoPupil(
    val id: String, val name: String, val open: Boolean, val note: String?,
    val new: String?, val review: String?, val owed: Int?, val unit: String?, val size: Int?,
)

data class PaperMemo(
    val sheet: PaperSheet, val pupils: List<PaperMemoPupil>, val note: String?,
    val words: List<PaperChoice>, val units: List<PaperChoice>, val surahs: List<PaperChoice>,
    val pageSize: Int = 12, val printedStudents: List<String> = emptyList(),
)

/** What was typed for one pupil; empty fields are not sent. */
data class PaperMemoRow(
    val done: String = "", val new: String = "", val review: String = "", val repeat: String = "",
    val unit: String = "", val size: String = "", val surah: String = "", val verse: String = "",
)

/** Teachers on paper (061 contracts/openapi.yaml), director and administrator only. */
interface PaperApi {
    /** [view] is waiting, not_returned, unprinted or entered. */
    suspend fun list(view: String = "waiting"): PaperList
    /** The sheet or form a code names, without checking it in. */
    suspend fun resolve(code: String, includeEntry: Boolean = false): PaperResolved
    /** How many pages [print] would make. */
    suspend fun pages(week: String, staffIds: List<String>, memorise: Boolean = false): Int
    suspend fun setWork(staffId: String, onPaper: Boolean)
    suspend fun print(week: String, staffIds: List<String>, memorise: Boolean = false): ByteArray
    /** [code] is what a camera read; a typed [number] stands for every page. */
    suspend fun checkIn(code: String? = null, number: Int? = null): PaperCheckedIn
    suspend fun undoReturn(sheetId: String)
    suspend fun entry(sheetId: String): PaperEntry
    suspend fun attendance(sheetId: String, batchId: String, sessionId: String, taken: Boolean, preview: Boolean, marks: Map<String, String>, fromPhoto: Boolean = false): PaperReview
    suspend fun memo(sheetId: String): PaperMemo
    /** Saved whole or not at all; a refusal names the pupil. */
    suspend fun saveMemo(sheetId: String, batchId: String, keepOpen: Boolean, start: Boolean, rows: Map<String, PaperMemoRow>, fromPhoto: Boolean = false)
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

    override suspend fun resolve(code: String, includeEntry: Boolean): PaperResolved {
        val body = JSONObject().put("code", code).apply { if (includeEntry) put("include_entry", true) }
        val o = JSONObject(http.request("POST", "/paper/sheets/resolve", body))
        val sheet = o.optJSONObject("sheet")?.let(::parseSheet)
        val rawEntry = o.optJSONObject("entry")
        val isMemo = sheet?.kind == "recitation" || sheet?.kind == "start"
        val entry = if (!isMemo) rawEntry?.let(::parseEntry) else null
        val memo = if (isMemo) rawEntry?.let(::parseMemo) else null
        val form = o.optJSONObject("form")?.let { PaperForm(it.getString("kind"), it.str("staff_id"), it.str("teacher")) }
        val page = o.takeIf { it.has("page") && !it.isNull("page") }?.getInt("page")
        return PaperResolved(sheet, o.list("warnings").strings(), page, o.str("session_id"), entry, form, memo)
    }

    override suspend fun pages(week: String, staffIds: List<String>, memorise: Boolean): Int =
        JSONObject(http.request("POST", "/paper/print/preview", printBody(week, staffIds, memorise))).getInt("pages")

    private fun printBody(week: String, staffIds: List<String>, memorise: Boolean) =
        JSONObject().put("week", week).put("parts", JSONArray().put("attendance").apply { if (memorise) put("recitation") }).put("staff_ids", JSONArray(staffIds))

    override suspend fun setWork(staffId: String, onPaper: Boolean) {
        http.request("PUT", "/staff/$staffId/work", JSONObject().put("on_paper", onPaper))
    }

    override suspend fun print(week: String, staffIds: List<String>, memorise: Boolean): ByteArray =
        http.request("POST", "/paper/print", printBody(week, staffIds, memorise), pdf = true).toByteArray(Charsets.ISO_8859_1)

    override suspend fun checkIn(code: String?, number: Int?): PaperCheckedIn {
        val body = JSONObject()
        if (code != null) body.put("code", code) else body.put("number", number)
        val o = JSONObject(http.request("POST", "/paper/check-in", body))
        return PaperCheckedIn(parseSheet(o.getJSONObject("sheet")), o.getInt("returned"), o.getInt("expected"), o.list("warnings").strings())
    }

    override suspend fun undoReturn(sheetId: String) {
        http.request("POST", "/paper/sheets/$sheetId/undo-return")
    }

    override suspend fun entry(sheetId: String): PaperEntry = parseEntry(http.get("/paper/sheets/$sheetId"))

    override suspend fun attendance(
        sheetId: String, batchId: String, sessionId: String, taken: Boolean, preview: Boolean, marks: Map<String, String>, fromPhoto: Boolean,
    ): PaperReview {
        val exceptions = JSONArray()
        marks.forEach { (student, mark) -> exceptions.put(JSONObject().put("student_id", student).put("mark", mark)) }
        val body = JSONObject().put("batch_id", batchId).put("session_id", sessionId).put("taken", taken).put("preview", preview)
            .put("from_photo", fromPhoto).put("exceptions", exceptions)
        val o = JSONObject(http.request("POST", "/paper/sheets/$sheetId/attendance", body))
        return PaperReview(o.getInt("present"), o.getInt("exceptions"), o.getBoolean("alerts"), o.getBoolean("sent"), o.optBoolean("from_photo"), o.optString("source_label"))
    }

    override suspend fun memo(sheetId: String): PaperMemo = parseMemo(http.get("/paper/sheets/$sheetId"))

    override suspend fun saveMemo(sheetId: String, batchId: String, keepOpen: Boolean, start: Boolean, rows: Map<String, PaperMemoRow>, fromPhoto: Boolean) {
        val typed = JSONArray()
        rows.filterValues { it != PaperMemoRow() }.forEach { (student, row) -> typed.put(memoRowJson(student, row, start)) }
        http.request("PUT", "/paper/sheets/$sheetId", JSONObject().put("batch_id", batchId).put("keep_open", keepOpen).put("from_photo", fromPhoto).put("rows", typed))
    }
}

/** A typed number in either digits; a value that is no number is sent as -1, so the school refuses it. */
private fun typedNumber(typed: String): Int? = typed.trim().takeIf(String::isNotEmpty)
    ?.map { c -> Character.digit(c, 10).takeIf { it >= 0 }?.let { '0' + it } ?: c }?.joinToString("")?.let { it.toIntOrNull() ?: -1 }

private fun memoRowJson(student: String, row: PaperMemoRow, start: Boolean): JSONObject {
    val o = JSONObject().put("student_id", student)
    if (start) {
        if (row.unit.isNotEmpty()) o.put("unit", JSONObject().put("unit", row.unit).putOpt("size", typedNumber(row.size)))
        typedNumber(row.surah)?.let { o.put("start", JSONObject().put("surah", it).putOpt("verse", typedNumber(row.verse))) }
    } else {
        o.putOpt("done", typedNumber(row.done)).putOpt("repeat", typedNumber(row.repeat))
        if (row.new.isNotEmpty()) o.put("new", JSONObject().put("word", row.new))
        if (row.review.isNotEmpty()) o.put("review", JSONObject().put("word", row.review))
    }
    return o
}

private fun parseMemo(o: JSONObject): PaperMemo {
    fun choices(key: String) = o.list(key).mapJson { PaperChoice(it.getString("value"), it.getString("label")) }
    return PaperMemo(
        parseSheet(o.getJSONObject("sheet")),
        o.list("students").mapJson {
            val shown = it.optJSONObject("suggested")
            val unit = it.optJSONObject("row")?.optJSONObject("unit")
            PaperMemoPupil(
                it.getString("id"), it.getString("name"), it.getBoolean("open"), it.str("note"),
                shown?.str("new"), shown?.str("review"), shown?.takeIf { s -> s.has("owed") }?.getInt("owed"),
                unit?.str("unit"), unit?.takeIf { u -> u.optString("unit") == "verses" }?.getInt("size"),
            )
        },
        o.str("note"), choices("words"), choices("units"), choices("surahs"),
        o.optInt("page_size", 12),
        o.list("printed_students").strings(),
    )
}

private fun parseEntry(o: JSONObject): PaperEntry = PaperEntry(
    parseSheet(o.getJSONObject("sheet")),
    o.list("students").mapJson { PaperPupil(it.getString("id"), it.getString("name")) },
    o.list("sessions").mapJson {
        PaperSession(it.getString("id"), it.getString("day"), it.getString("state"), it.optBoolean("alerts"), it.optBoolean("landing"), it.list("students").strings())
    },
    o.optInt("page_size", 20),
    o.list("printed_students").strings(),
)

private fun parseSheet(o: JSONObject): PaperSheet {
    val chip = o.getJSONObject("chip")
    return PaperSheet(
        o.getString("id"), o.getInt("number"), o.optString("name"), o.optString("teacher"), o.optString("when"),
        o.optString("state"), chip.getString("kind"), chip.getString("label"), o.str("day"), o.optString("kind"),
        o.optInt("layout", 1), o.optInt("pages", 1),
        o.str("replaced_by"), o.takeIf { it.has("replaced_by_number") && !it.isNull("replaced_by_number") }?.getInt("replaced_by_number"),
        o.str("replaced_on"),
    )
}
