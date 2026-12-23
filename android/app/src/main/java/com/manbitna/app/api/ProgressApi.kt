package com.manbitna.app.api

import org.json.JSONObject

// 029 contracts/openapi.yaml. Every value is worded by the server in the school's language and digits:
// the app shows each string as sent and never reformats it.

data class ProgressPeriod(val kind: String, val on: String, val label: String?, val earlierOn: String?, val laterOn: String?)

data class ProgressResult(val key: String, val label: String, val value: String, val previous: String?)
data class ProgressLesson(
    val passage: String,
    val corrected: Boolean,
    val date: String,
    val kind: String,
    val mark: String,
    val slips: String,
    val repetition: String,
)
data class ProgressGoal(val label: String, val done: Int, val target: Int)
data class ProgressNote(val feedback: String, val homeActivity: String)

data class ProgressReport(
    val studentName: String,
    val attendance: Boolean,
    val unit: String,
    val period: ProgressPeriod,
    val previousLabel: String?,
    val results: List<ProgressResult>,
    val goals: List<ProgressGoal>,
    val awards: List<String>,
    val note: ProgressNote?,
    val subjects: List<String>,
    val outstanding: List<String>,
    val lessons: List<ProgressLesson>,
)

data class ProgressCount(val label: String, val value: String)
data class ProgressDay(val date: String, val label: String, val excused: Boolean)
data class ProgressAbsences(val studentName: String, val period: ProgressPeriod, val counts: List<ProgressCount>, val days: List<ProgressDay>)

data class ProgressMark(val state: String, val glyph: String, val label: String)
data class ProgressJuz(
    val number: Int,
    val label: String,
    val name: String,
    val selected: Boolean,
    val active: Boolean,
    val ticks: List<String>,
)
data class ProgressPassage(val title: String, val label: String, val hizb: Int, val at: Int)
data class ProgressMeter(val done: Int, val target: Int)
data class ProgressUnit(
    val at: Int,
    val badge: String,
    val division: String,
    val title: String,
    val range: String,
    val detail: String,
    val mark: ProgressMark,
    val meter: ProgressMeter?,
)
data class ProgressStrip(val title: String, val state: String)
data class ProgressHalf(val hizb: Int, val label: String, val selected: Boolean)
data class ProgressLogged(val title: String, val line: String, val facts: List<String>)
data class ProgressCenter(val title: String, val value: String, val detail: String)

data class ProgressMap(
    val studentName: String,
    val attendance: Boolean,
    val memorization: Boolean,
    val period: ProgressPeriod,
    val unit: String,
    val hizb: Int,
    val juz: List<ProgressJuz>,
    val ring: Int,
    val center: ProgressCenter,
    val legend: List<ProgressMark>,
    val hizbTitle: String,
    val halves: List<ProgressHalf>,
    val subtotal: String,
    val total: String?,
    val due: String,
    val units: List<ProgressUnit>,
    val next: ProgressPassage?,
    val revise: List<ProgressPassage>,
    val plan: List<ProgressPassage>,
    val log: List<ProgressLogged>,
    val licence: String,
    /** The web's night-sky medallion as a small HTML page; the app shows it as is. */
    val artHtml: String = "",
    val strip: List<ProgressStrip> = emptyList(),
)

/** The read-only student progress endpoints (029 FR-031). [period] is month, term or year; [on] a date inside it. */
interface ProgressApi {
    suspend fun report(studentId: String, period: String, on: String?): ProgressReport
    /** Refused with 403 when the reader's link receives no attendance. */
    suspend fun absences(studentId: String, period: String, on: String?): ProgressAbsences
    suspend fun map(studentId: String, memorization: Boolean, hizb: Int?, period: String, on: String?): ProgressMap
    /** The one-pupil A4 document the web prints. */
    suspend fun printable(studentId: String, period: String, on: String?): ByteArray
}

class HttpProgressApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : ProgressApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun report(studentId: String, period: String, on: String?) =
        parseProgressReport(http.get("/students/$studentId/progress", "period" to period, "on" to on))

    override suspend fun absences(studentId: String, period: String, on: String?) =
        parseProgressAbsences(http.get("/students/$studentId/progress/absences", "period" to period, "on" to on))

    override suspend fun map(studentId: String, memorization: Boolean, hizb: Int?, period: String, on: String?) =
        parseProgressMap(
            http.get(
                "/students/$studentId/progress/${if (memorization) "memorization" else "repetition"}",
                "hizb" to hizb?.toString(), "period" to period, "on" to on,
            ),
        )

    override suspend fun printable(studentId: String, period: String, on: String?) =
        http.getPdf("/students/$studentId/progress/print", "period" to period, "on" to on)
}

private fun parsePeriod(o: JSONObject) =
    ProgressPeriod(o.optString("kind"), o.optString("on"), o.str("label"), o.str("earlierOn"), o.str("laterOn"))

private fun parseMark(o: JSONObject) = ProgressMark(o.optString("state"), o.optString("glyph"), o.optString("label"))

private fun parsePassage(o: JSONObject) = ProgressPassage(o.optString("title"), o.optString("label"), o.optInt("hizb"), o.optInt("at"))

internal fun parseProgressReport(o: JSONObject) = ProgressReport(
    studentName = o.obj("student")?.optString("name").orEmpty(),
    attendance = o.optBoolean("attendance", true),
    unit = o.optString("unit"),
    period = parsePeriod(o.obj("period") ?: JSONObject()),
    previousLabel = o.str("previousLabel"),
    results = o.list("results").mapJson { ProgressResult(it.optString("key"), it.optString("label"), it.optString("value"), it.str("previous")) },
    goals = o.list("goals").mapJson { ProgressGoal(it.optString("label"), it.optInt("done"), it.optInt("target")) },
    awards = o.list("awards").strings(),
    note = o.obj("note")?.let { ProgressNote(it.optString("feedback"), it.optString("homeActivity")) },
    subjects = o.list("subjects").strings(),
    outstanding = o.list("outstanding").strings(),
    lessons = o.list("lessons").mapJson {
        ProgressLesson(
            it.optString("passage"), it.optBoolean("corrected"), it.optString("date"), it.optString("kind"),
            it.optString("mark"), it.optString("slips"), it.optString("repetition"),
        )
    },
)

internal fun parseProgressAbsences(o: JSONObject) = ProgressAbsences(
    studentName = o.obj("student")?.optString("name").orEmpty(),
    period = parsePeriod(o.obj("period") ?: JSONObject()),
    counts = o.list("counts").mapJson { ProgressCount(it.optString("label"), it.optString("value")) },
    days = o.list("days").mapJson { ProgressDay(it.optString("date"), it.optString("label"), it.optBoolean("excused")) },
)

internal fun parseProgressMap(o: JSONObject) = ProgressMap(
    studentName = o.obj("student")?.optString("name").orEmpty(),
    attendance = o.optBoolean("attendance", true),
    memorization = o.optString("map") != "repetition",
    period = parsePeriod(o.obj("period") ?: JSONObject()),
    unit = o.optString("unit"),
    hizb = o.optInt("hizb"),
    juz = o.list("juz").mapJson {
        ProgressJuz(
            it.optInt("number"), it.optString("label"), it.optString("name"), it.optBoolean("selected"),
            it.optBoolean("active"), it.list("ticks").strings(),
        )
    },
    ring = o.optInt("ring"),
    center = o.obj("center")?.let { ProgressCenter(it.optString("title"), it.optString("value"), it.optString("detail")) }
        ?: ProgressCenter("", "", ""),
    legend = o.list("legend").mapJson(::parseMark),
    hizbTitle = o.optString("hizbTitle"),
    halves = o.list("halves").mapJson { ProgressHalf(it.optInt("hizb"), it.optString("label"), it.optBoolean("selected")) },
    subtotal = o.optString("subtotal"),
    total = o.str("total"),
    due = o.optString("due"),
    units = o.list("units").mapJson {
        ProgressUnit(
            it.optInt("at"), it.optString("badge"), it.optString("division"), it.optString("title"), it.optString("range"),
            it.optString("detail"), parseMark(it.obj("mark") ?: JSONObject()),
            it.obj("meter")?.let { m -> ProgressMeter(m.optInt("done"), m.optInt("target")) },
        )
    },
    next = o.obj("next")?.let(::parsePassage),
    revise = o.list("revise").mapJson(::parsePassage),
    plan = o.list("plan").mapJson(::parsePassage),
    log = o.list("log").mapJson { ProgressLogged(it.optString("title"), it.optString("line"), it.list("facts").strings()) },
    licence = o.optString("licence"),
    artHtml = o.optString("artHtml"),
    strip = o.list("strip").mapJson { ProgressStrip(it.optString("title"), it.optString("state")) },
)
