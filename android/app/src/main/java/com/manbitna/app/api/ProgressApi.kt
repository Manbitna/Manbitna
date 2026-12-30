package com.manbitna.app.api

import org.json.JSONObject

// 029 contracts/openapi.yaml. Every value is worded by the server in the school's language and digits:
// the app shows each string as sent and never reformats it.

data class ProgressPeriod(val kind: String, val on: String, val label: String?, val earlierOn: String?, val laterOn: String?)

data class ProgressResult(
    val key: String,
    val label: String,
    val value: String,
    val previous: String?,
    /** The figure of the header tile and its second line (FR-010). */
    val short: String = value,
    val detail: String? = null,
)
data class ProgressLesson(
    val passage: String,
    val corrected: Boolean,
    val date: String,
    val kind: String,
    val mark: String,
    val slips: String,
    val repetition: String,
    /** Only for a reader who records, with [values]. */
    val lessonId: String? = null,
    val values: LessonValues? = null,
)
/** A lesson as it was typed, for the correction form. */
data class LessonValues(
    val date: String,
    val kind: String,
    val passage: String,
    val mark: Int?,
    val errors: Int,
    val prompts: Int,
    val target: Int,
    val done: Int,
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
    /** The reader is an assigned teacher (FR-031). */
    val canRecord: Boolean = false,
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
/** [passage]: its positions `from-to`, to record it. */
data class ProgressPassage(val title: String, val label: String, val hizb: Int, val at: Int, val passage: String? = null)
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
    val passage: String? = null,
    /** The assignments that begin in the unit, on the repetition map. */
    val assignments: List<ProgressAssignment> = emptyList(),
)
data class ProgressAssignment(val lessonId: String, val line: String, val label: String, val done: Int, val target: Int)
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
    val canRecord: Boolean = false,
)

data class PassageRef(val passage: String, val label: String)

/** A passage with the units before and after it, where the server named them. */
data class PassageChoice(val passage: String, val label: String, val previous: PassageRef? = null, val next: PassageRef? = null)
data class RecitationKind(val key: String, val label: String)
data class RecitationSurah(val number: Int, val name: String, val verses: Int)

/** What the form of one pupil offers. */
data class PassageOptions(val today: String, val kinds: List<RecitationKind>, val surahs: List<RecitationSurah>, val selected: PassageChoice?)

data class RecordedLesson(val lessonId: String, val label: String, val mark: String?)
data class RecitationPupil(
    val studentId: String,
    val name: String,
    val unitLabel: String,
    val absent: Boolean,
    val suggested: PassageChoice?,
    val recorded: List<RecordedLesson>,
)

/** The class sheet of one date (029 FR-032). */
data class RecitationSheet(
    val date: String,
    val today: String,
    val groupLabel: String,
    val absentLabel: String,
    val kinds: List<RecitationKind>,
    val surahs: List<RecitationSurah>,
    val pupils: List<RecitationPupil>,
    /** The pupils with no learning unit, as a sentence; empty when all have one (061 FR-031). */
    val missing: String = "",
    val unitChoices: List<UnitChoice> = emptyList(),
)

data class UnitChoice(val value: String, val label: String)

/** A lesson as the teacher typed it: a missing number stays out, and the server words every refusal. */
data class LessonInput(
    val date: String,
    val kind: String,
    val passage: String? = null,
    val page: Int? = null,
    val surah: Int? = null,
    val from: Int? = null,
    val to: Int? = null,
    val mark: Int? = null,
    val errors: Int? = null,
    val prompts: Int? = null,
    val target: Int? = null,
)

/** The student progress endpoints (029 FR-031 to FR-036). [period] is month, term or year; [on] a date inside it. */
interface ProgressApi {
    suspend fun report(studentId: String, period: String, on: String?): ProgressReport
    /** Refused with 403 when the reader's link receives no attendance. */
    suspend fun absences(studentId: String, period: String, on: String?): ProgressAbsences
    suspend fun map(studentId: String, memorization: Boolean, hizb: Int?, period: String, on: String?): ProgressMap
    /** The one-pupil A4 document the web prints. */
    suspend fun printable(studentId: String, period: String, on: String?): ByteArray

    /** One unit for the group's pupils who have none (061 FR-032). [size] counts verses only. */
    suspend fun setGroupUnit(groupId: String, unit: String, size: Int?)

    // An assigned teacher records. Every id is made here: sending it again answers as the first time (FR-035).
    suspend fun recitation(groupId: String, date: String?): RecitationSheet
    /** Around [passage], or around the one to propose. */
    suspend fun passages(studentId: String, passage: String?): PassageOptions
    suspend fun record(studentId: String, lessonId: String, lesson: LessonInput)
    suspend fun correct(studentId: String, lessonId: String, id: String, reason: String, lesson: LessonInput)
    suspend fun void(studentId: String, lessonId: String, id: String, reason: String)
    suspend fun practise(studentId: String, lessonId: String, id: String, count: Int, date: String, reason: String)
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

    override suspend fun recitation(groupId: String, date: String?) =
        parseRecitationSheet(http.get("/groups/$groupId/recitation", "date" to date))

    override suspend fun setGroupUnit(groupId: String, unit: String, size: Int?) {
        http.request("POST", "/groups/$groupId/learning-unit", JSONObject().put("unit", unit).put("size", size))
    }

    override suspend fun passages(studentId: String, passage: String?) =
        parsePassageOptions(http.get("/students/$studentId/progress/passages", "passage" to passage))

    override suspend fun record(studentId: String, lessonId: String, lesson: LessonInput) {
        http.request("PUT", "/students/$studentId/progress/lessons/$lessonId", lesson.json())
    }

    override suspend fun correct(studentId: String, lessonId: String, id: String, reason: String, lesson: LessonInput) =
        change(studentId, lessonId, "corrections", lesson.json().put("id", id).put("reason", reason))

    override suspend fun void(studentId: String, lessonId: String, id: String, reason: String) =
        change(studentId, lessonId, "void", JSONObject().put("id", id).put("reason", reason))

    override suspend fun practise(studentId: String, lessonId: String, id: String, count: Int, date: String, reason: String) =
        change(studentId, lessonId, "practice", JSONObject().put("id", id).put("count", count).put("date", date).put("reason", reason))

    private suspend fun change(studentId: String, lessonId: String, action: String, body: JSONObject) {
        http.request("POST", "/students/$studentId/progress/lessons/$lessonId/$action", body)
    }
}

/** `put` leaves out a null, as the contract's missing property. */
internal fun LessonInput.json(): JSONObject = JSONObject()
    .put("date", date).put("kind", kind).put("passage", passage).put("page", page).put("surah", surah).put("from", from).put("to", to)
    .put("mark", mark).put("errors", errors).put("prompts", prompts).put("target", target)

private fun parsePeriod(o: JSONObject) =
    ProgressPeriod(o.optString("kind"), o.optString("on"), o.str("label"), o.str("earlierOn"), o.str("laterOn"))

private fun parseMark(o: JSONObject) = ProgressMark(o.optString("state"), o.optString("glyph"), o.optString("label"))

private fun parsePassage(o: JSONObject) =
    ProgressPassage(o.optString("title"), o.optString("label"), o.optInt("hizb"), o.optInt("at"), o.str("passage"))

internal fun parseProgressReport(o: JSONObject) = ProgressReport(
    studentName = o.obj("student")?.optString("name").orEmpty(),
    attendance = o.optBoolean("attendance", true),
    unit = o.optString("unit"),
    period = parsePeriod(o.obj("period") ?: JSONObject()),
    previousLabel = o.str("previousLabel"),
    results = o.list("results").mapJson {
        val value = it.optString("value")
        ProgressResult(it.optString("key"), it.optString("label"), value, it.str("previous"), it.str("short") ?: value, it.str("detail"))
    },
    goals = o.list("goals").mapJson { ProgressGoal(it.optString("label"), it.optInt("done"), it.optInt("target")) },
    awards = o.list("awards").strings(),
    note = o.obj("note")?.let { ProgressNote(it.optString("feedback"), it.optString("homeActivity")) },
    subjects = o.list("subjects").strings(),
    outstanding = o.list("outstanding").strings(),
    lessons = o.list("lessons").mapJson {
        ProgressLesson(
            it.optString("passage"), it.optBoolean("corrected"), it.optString("date"), it.optString("kind"),
            it.optString("mark"), it.optString("slips"), it.optString("repetition"),
            it.str("lessonId"),
            it.obj("values")?.let { v ->
                LessonValues(
                    v.optString("date"), v.optString("kind"), v.optString("passage"), v.int("mark"),
                    v.optInt("errors"), v.optInt("prompts"), v.optInt("target"), v.optInt("done"),
                )
            },
        )
    },
    canRecord = o.optBoolean("canRecord"),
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
            it.str("passage"),
            it.list("assignments").mapJson { a ->
                ProgressAssignment(a.optString("lessonId"), a.optString("line"), a.optString("label"), a.optInt("done"), a.optInt("target"))
            },
        )
    },
    next = o.obj("next")?.let(::parsePassage),
    revise = o.list("revise").mapJson(::parsePassage),
    plan = o.list("plan").mapJson(::parsePassage),
    log = o.list("log").mapJson { ProgressLogged(it.optString("title"), it.optString("line"), it.list("facts").strings()) },
    licence = o.optString("licence"),
    artHtml = o.optString("artHtml"),
    strip = o.list("strip").mapJson { ProgressStrip(it.optString("title"), it.optString("state")) },
    canRecord = o.optBoolean("canRecord"),
)

private fun parseRef(o: JSONObject) = PassageRef(o.optString("passage"), o.optString("label"))

private fun parseChoice(o: JSONObject) =
    PassageChoice(o.optString("passage"), o.optString("label"), o.obj("previous")?.let(::parseRef), o.obj("next")?.let(::parseRef))

private fun parseKinds(o: JSONObject) = o.list("kinds").mapJson { RecitationKind(it.optString("key"), it.optString("label")) }

private fun parseSurahs(o: JSONObject) =
    o.list("surahs").mapJson { RecitationSurah(it.optInt("number"), it.optString("name"), it.optInt("verses")) }

internal fun parsePassageOptions(o: JSONObject) =
    PassageOptions(o.optString("today"), parseKinds(o), parseSurahs(o), o.obj("selected")?.let(::parseChoice))

internal fun parseRecitationSheet(o: JSONObject) = RecitationSheet(
    date = o.optString("date"),
    today = o.optString("today"),
    groupLabel = o.optString("groupLabel"),
    absentLabel = o.optString("absentLabel"),
    kinds = parseKinds(o),
    surahs = parseSurahs(o),
    missing = o.optString("missing"),
    unitChoices = o.list("unitChoices").mapJson { UnitChoice(it.optString("value"), it.optString("label")) },
    pupils = o.list("pupils").mapJson {
        RecitationPupil(
            it.getString("studentId"), it.optString("name"), it.optString("unitLabel"), it.optBoolean("absent"),
            it.obj("suggested")?.let(::parseChoice),
            it.list("recorded").mapJson { l -> RecordedLesson(l.optString("lessonId"), l.optString("label"), l.str("mark")) },
        )
    },
)
