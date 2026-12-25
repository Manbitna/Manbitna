package com.manbitna.app.students.progress

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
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
 * One pupil's progress (029 FR-031): the tab, period and juz on screen and what the server sent for them. Read only;
 * every change of tab, period or juz loads again, and the period and date carry across the tabs.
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
