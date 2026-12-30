package com.manbitna.app.students.progress

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.PassageRef
import com.manbitna.app.api.ProgressAbsences
import com.manbitna.app.api.ProgressApi
import com.manbitna.app.api.ProgressMap
import com.manbitna.app.api.ProgressReport
import com.manbitna.app.ui.statusOf
import kotlinx.coroutines.CancellationException

internal enum class ProgressTab { Report, Absences, Memorization, Repetition }

internal sealed interface ProgressLoad {
    data object Loading : ProgressLoad
    data class Report(val value: ProgressReport) : ProgressLoad
    data class Absences(val value: ProgressAbsences) : ProgressLoad
    data class Map(val value: ProgressMap) : ProgressLoad
    data class Failed(val error: Throwable) : ProgressLoad
}

/**
 * One pupil's progress (029 FR-031): the tab, period and juz on screen and what the server sent for them. An assigned
 * teacher records through [task]. Every change of tab, period or juz loads again, and the period and date carry across
 * the tabs.
 */
internal class StudentProgressViewModel(private val api: ProgressApi, private val studentId: String) {
    var tab by mutableStateOf(ProgressTab.Report)
    var kind by mutableStateOf("month")
    var on by mutableStateOf<String?>(null)
    /** The half-juz asked for; null leaves the server to choose the latest recited or the next to repeat. */
    var hizb by mutableStateOf<Int?>(null)
    var content by mutableStateOf<ProgressLoad>(ProgressLoad.Loading)
        private set
    /** False once the server says this reader's link receives no attendance: the absence tab disappears. */
    var attendance by mutableStateOf(true)
        private set
    var studentName by mutableStateOf<String?>(null)
        private set
    /** The report of the period shown, whose results head every tab (029 FR-001). */
    var report by mutableStateOf<ProgressReport?>(null)
        private set
    private var reportOf: Pair<String, String?>? = null
    var retries by mutableIntStateOf(0)
    /** One artwork page per map, alive as long as the screen, so a new hizb or period redraws in place. */
    val artPages = mapOf(true to ArtPage(), false to ArtPage())

    fun select(next: ProgressTab) {
        tab = next
    }

    fun setPeriod(next: String) {
        kind = next
    }

    suspend fun load() {
        val memorization = tab == ProgressTab.Memorization
        val shown = (content as? ProgressLoad.Map)?.value?.takeIf { it.memorization == memorization }
        // A map stays on screen while the next hizb or period loads; a map seen before shows at once.
        content = when {
            tab != ProgressTab.Memorization && tab != ProgressTab.Repetition -> ProgressLoad.Loading
            shown != null -> ProgressLoad.Map(shown)
            else -> ProgressMapCache.get(studentId, memorization)?.let(ProgressLoad::Map) ?: ProgressLoad.Loading
        }
        try {
            val period = kind to on
            val shownReport = report?.takeIf { tab != ProgressTab.Report && reportOf == period }
                ?: api.report(studentId, kind, on).also {
                    report = it
                    reportOf = period
                    attendance = it.attendance
                    studentName = it.studentName
                }
            content = when (tab) {
                ProgressTab.Report -> ProgressLoad.Report(shownReport)
                ProgressTab.Absences -> ProgressLoad.Absences(api.absences(studentId, kind, on))
                ProgressTab.Memorization, ProgressTab.Repetition ->
                    api.map(studentId, tab == ProgressTab.Memorization, hizb, kind, on).also {
                        ProgressMapCache.put(studentId, it)
                        attendance = it.attendance
                        studentName = it.studentName
                    }.let(ProgressLoad::Map)
            }
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            if (tab == ProgressTab.Absences && statusOf(e) == 403) {
                attendance = false
                tab = ProgressTab.Report
            } else {
                content = ProgressLoad.Failed(e)
            }
        }
    }

    fun close() = artPages.values.forEach(ArtPage::destroy)

    /** The sheet the teacher records in; null when closed. */
    var task by mutableStateOf<RecordTask?>(null)
        private set

    /** A new recitation, at [passage] or at the one the school proposes. */
    suspend fun record(passage: String? = null) = start(RecordTask(RecordTask.Kind.Record, LessonDraft()), passage)

    /** A row of the report: the lesson as it was typed, to correct. */
    suspend fun correct(lessonId: String) {
        val lesson = report?.lessons?.firstOrNull { it.lessonId == lessonId } ?: return
        val values = lesson.values ?: return
        val draft = LessonDraft().apply { fill(values) }
        start(RecordTask(RecordTask.Kind.Correct, draft, lessonId, lesson.passage, assigned = values.target > 0), values.passage)
    }

    fun void(lessonId: String, about: String) {
        task = RecordTask(RecordTask.Kind.Void, LessonDraft(), lessonId, about)
    }

    fun practise(lessonId: String, about: String, today: String) {
        task = RecordTask(RecordTask.Kind.Practise, LessonDraft(date = today), lessonId, about)
    }

    private suspend fun start(next: RecordTask, passage: String?) {
        task = next
        prepare(next, passage)
    }

    private var askedPassage: String? = null

    /** Reads what the lesson fields offer; again after a failure. */
    suspend fun prepare(of: RecordTask, passage: String? = askedPassage) {
        askedPassage = passage
        of.failure = null
        try {
            val options = api.passages(studentId, passage)
            of.draft.choice = options.selected
            of.draft.choosing = options.selected == null
            if (of.draft.date.isEmpty()) of.draft.date = options.today
            of.options = options
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            of.failure = e
        }
    }

    suspend fun step(of: RecordTask, to: PassageRef) = of.draft.step(api, studentId, to)

    /** True once the school has it: the sheet closes and the page reads again. */
    suspend fun save(of: RecordTask): Boolean {
        val draft = of.draft
        val saved = draft.send { id ->
            when (of.kind) {
                RecordTask.Kind.Record -> api.record(studentId, id, draft.input())
                RecordTask.Kind.Correct -> api.correct(studentId, requireNotNull(of.lesson), id, draft.reason.trim(), draft.input())
                RecordTask.Kind.Void -> api.void(studentId, requireNotNull(of.lesson), id, draft.reason.trim())
                // Zero is refused, as a count that is not a number is.
                RecordTask.Kind.Practise -> api.practise(
                    studentId, requireNotNull(of.lesson), id, draft.count.trim().toIntOrNull() ?: 0, draft.date, draft.reason.trim(),
                )
            }
        }
        if (saved) {
            if (task === of) task = null
            reload()
        }
        return saved
    }

    fun closeTask() {
        // A save without an answer may have reached the school.
        if (task?.draft?.problem != null) reload()
        task = null
    }

    private fun reload() {
        reportOf = null
        retries++
    }

    suspend fun printable(): ByteArray = api.printable(studentId, kind, on)
}

/**
 * The last map of each pupil and kind, in memory only, so reopening a map shows it at once while it refreshes.
 * shortcut: unbounded for the process's life, a handful of pupils per reader; bound it if staff browse many pupils.
 */
internal object ProgressMapCache {
    private val maps = HashMap<String, ProgressMap>()

    @Synchronized fun get(studentId: String, memorization: Boolean): ProgressMap? = maps["$studentId/$memorization"]

    @Synchronized fun put(studentId: String, map: ProgressMap) {
        maps["$studentId/${map.memorization}"] = map
    }
}
