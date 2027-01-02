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
    val extras: PaperExtrasEntry? = null,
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

data class PaperExercise(val id: String, val title: String, val subject: String, val due: String)

data class PaperAvailWindow(val weekday: Int, val start: String, val end: String)

data class PaperAvailDay(val weekday: Int, val label: String)

data class PaperAvailHour(val hour: Int, val label: String)

data class PaperExtrasPupil(val id: String, val name: String, val handedIn: List<String> = emptyList())

data class PaperExtrasEntry(
    val sheet: PaperSheet,
    val pupils: List<PaperExtrasPupil> = emptyList(),
    val exercises: List<PaperExercise> = emptyList(),
    val labels: List<String> = emptyList(),
    val groupPrefixes: List<String> = emptyList(),
    val windows: List<PaperAvailWindow> = emptyList(),
    val days: List<PaperAvailDay> = emptyList(),
    val hours: List<PaperAvailHour> = emptyList(),
)

data class PaperNewExercise(val title: String, val subject: String, val due: String)

data class PaperTermRowInput(
    val choices: Set<Int> = emptySet(),
    val feedback: String = "",
    val homeActivity: String = "",
    val goalNew: String = "",
    val goalReview: String = "",
)

/** What a print would make, and the dates of its week (068 FR-010). */
data class PrintCount(val pages: Int, val range: String)

/** Teachers on paper (061 contracts/openapi.yaml), director and administrator only. */
interface PaperApi {
    /** [view] is waiting, not_returned, unprinted or entered. */
    suspend fun list(view: String = "waiting"): PaperList
    /** The sheet or form a code names, without checking it in. */
    suspend fun resolve(code: String, includeEntry: Boolean = false): PaperResolved
    /** How many pages [print] would make. */
    suspend fun pages(
        week: String, staffIds: List<String>, memorise: Boolean = false,
        exercises: Boolean = false, term: Boolean = false, availability: Boolean = false,
    ): PrintCount
    suspend fun setWork(staffId: String, onPaper: Boolean)
    suspend fun print(
        week: String, staffIds: List<String>, memorise: Boolean = false,
        exercises: Boolean = false, term: Boolean = false, availability: Boolean = false,
    ): ByteArray
    /** [code] is what a camera read; a typed [number] stands for every page. */
    suspend fun checkIn(code: String? = null, number: Int? = null): PaperCheckedIn
    suspend fun undoReturn(sheetId: String)
    suspend fun entry(sheetId: String): PaperEntry
    suspend fun attendance(sheetId: String, batchId: String, sessionId: String, taken: Boolean, preview: Boolean, marks: Map<String, String>, fromPhoto: Boolean = false): PaperReview
    suspend fun memo(sheetId: String): PaperMemo
    /** Saved whole or not at all; a refusal names the pupil. */
    suspend fun saveMemo(sheetId: String, batchId: String, keepOpen: Boolean, start: Boolean, rows: Map<String, PaperMemoRow>, fromPhoto: Boolean = false)
    suspend fun extras(sheetId: String): PaperExtrasEntry
    suspend fun saveExercises(sheetId: String, batchId: String, keepOpen: Boolean, handedIn: Map<String, Set<String>>, newExercises: List<PaperNewExercise>, fromPhoto: Boolean = false)
    suspend fun saveTerm(sheetId: String, batchId: String, keepOpen: Boolean, rows: Map<String, PaperTermRowInput>, fromPhoto: Boolean = false)
    suspend fun saveAvailability(sheetId: String, batchId: String, keepOpen: Boolean, windows: List<PaperAvailWindow>, fromPhoto: Boolean = false)
    suspend fun choices(): List<String>
    suspend fun setChoices(labels: List<String>)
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
        val isExtras = sheet?.kind == "exercises" || sheet?.kind == "term" || sheet?.kind == "availability"
        val entry = if (!isMemo && !isExtras) rawEntry?.let(::parseEntry) else null
        val memo = if (isMemo) rawEntry?.let(::parseMemo) else null
        val extras = if (isExtras) rawEntry?.let(::parseExtras) else null
        val form = o.optJSONObject("form")?.let { PaperForm(it.getString("kind"), it.str("staff_id"), it.str("teacher")) }
        val page = o.takeIf { it.has("page") && !it.isNull("page") }?.getInt("page")
        return PaperResolved(sheet, o.list("warnings").strings(), page, o.str("session_id"), entry, form, memo, extras)
    }

    override suspend fun pages(
        week: String, staffIds: List<String>, memorise: Boolean,
        exercises: Boolean, term: Boolean, availability: Boolean,
    ): PrintCount =
        JSONObject(http.request("POST", "/paper/print/preview", printBody(week, staffIds, memorise, exercises, term, availability)))
            .let { PrintCount(it.getInt("pages"), it.optString("range")) }

    private fun printBody(
        week: String, staffIds: List<String>, memorise: Boolean,
        exercises: Boolean, term: Boolean, availability: Boolean,
    ) = JSONObject().put("week", week).put(
        "parts",
        JSONArray().put("attendance").apply {
            if (memorise) put("recitation")
            if (exercises) put("exercises")
            if (term) put("term")
            if (availability) put("availability")
        },
    ).put("staff_ids", JSONArray(staffIds))

    override suspend fun setWork(staffId: String, onPaper: Boolean) {
        http.request("PUT", "/staff/$staffId/work", JSONObject().put("on_paper", onPaper))
    }

    override suspend fun print(
        week: String, staffIds: List<String>, memorise: Boolean,
        exercises: Boolean, term: Boolean, availability: Boolean,
    ): ByteArray =
        http.request("POST", "/paper/print", printBody(week, staffIds, memorise, exercises, term, availability), pdf = true).toByteArray(Charsets.ISO_8859_1)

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

    override suspend fun extras(sheetId: String): PaperExtrasEntry = parseExtras(http.get("/paper/sheets/$sheetId"))

    override suspend fun saveExercises(
        sheetId: String, batchId: String, keepOpen: Boolean,
        handedIn: Map<String, Set<String>>, newExercises: List<PaperNewExercise>, fromPhoto: Boolean,
    ) {
        val rows = JSONArray()
        handedIn.filterValues { it.isNotEmpty() }.forEach { (student, exIds) ->
            rows.put(JSONObject().put("student_id", student).put("handed_in", JSONArray(exIds.toList())))
        }
        val created = JSONArray()
        newExercises.filter { it.title.isNotBlank() || it.subject.isNotBlank() }.forEach {
            created.put(JSONObject().put("title", it.title.trim()).put("subject", it.subject.trim()).put("due", it.due.trim()))
        }
        val body = JSONObject().put("batch_id", batchId).put("keep_open", keepOpen).put("from_photo", fromPhoto)
            .put("rows", rows).put("new_exercises", created)
        http.request("PUT", "/paper/sheets/$sheetId", body)
    }

    override suspend fun saveTerm(
        sheetId: String, batchId: String, keepOpen: Boolean,
        rows: Map<String, PaperTermRowInput>, fromPhoto: Boolean,
    ) {
        val typed = JSONArray()
        rows.forEach { (student, row) ->
            if (row.choices.isEmpty() && row.feedback.isBlank() && row.homeActivity.isBlank() && row.goalNew.isBlank() && row.goalReview.isBlank()) return@forEach
            val o = JSONObject().put("student_id", student)
                .put("choices", JSONArray(row.choices.sorted()))
                .put("feedback", row.feedback.trim())
                .put("home_activity", row.homeActivity.trim())
            typedNumber(row.goalNew)?.let { o.put("goal_new", it) }
            typedNumber(row.goalReview)?.let { o.put("goal_review", it) }
            typed.put(o)
        }
        http.request("PUT", "/paper/sheets/$sheetId", JSONObject().put("batch_id", batchId).put("keep_open", keepOpen).put("from_photo", fromPhoto).put("rows", typed))
    }

    override suspend fun saveAvailability(
        sheetId: String, batchId: String, keepOpen: Boolean,
        windows: List<PaperAvailWindow>, fromPhoto: Boolean,
    ) {
        val arr = JSONArray()
        windows.forEach { arr.put(JSONObject().put("weekday", it.weekday).put("start", it.start).put("end", it.end)) }
        http.request("PUT", "/paper/sheets/$sheetId", JSONObject().put("batch_id", batchId).put("keep_open", keepOpen).put("from_photo", fromPhoto).put("windows", arr))
    }

    override suspend fun choices(): List<String> = http.get("/paper/choices").list("labels").strings()

    override suspend fun setChoices(labels: List<String>) {
        http.request("PUT", "/paper/choices", JSONObject().put("labels", JSONArray(labels)))
    }
}

private fun parseExtras(o: JSONObject): PaperExtrasEntry = PaperExtrasEntry(
    sheet = parseSheet(o.getJSONObject("sheet")),
    pupils = o.list("students").mapJson {
        PaperExtrasPupil(
            it.getString("id"),
            it.getString("name"),
            it.optJSONObject("row")?.list("handed_in")?.strings().orEmpty(),
        )
    },
    exercises = o.list("exercises").mapJson {
        PaperExercise(it.getString("id"), it.getString("title"), it.optString("subject"), it.getString("due"))
    },
    labels = o.list("labels").strings(),
    groupPrefixes = o.list("group_prefixes").strings(),
    windows = o.list("windows").mapJson {
        PaperAvailWindow(it.getInt("weekday"), it.getString("start"), it.getString("end"))
    },
    days = o.list("days").mapJson { PaperAvailDay(it.getInt("weekday"), it.getString("label")) },
    hours = o.list("hours").mapJson { PaperAvailHour(it.getInt("hour"), it.getString("label")) },
)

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
