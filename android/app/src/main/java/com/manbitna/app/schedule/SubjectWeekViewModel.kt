package com.manbitna.app.schedule

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.CalendarDay
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.ProjectedSlot
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.SubjectKind
import com.manbitna.app.api.TimetableSummary
import com.manbitna.app.api.WeekSubject
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope

/**
 * One subject's week (019): a group, a teacher, a room or a student. The server decides who may
 * read it (a refusal reads as unavailable, never as an empty week); the office may also read an
 * open draft as the timetable of the week shown.
 */
class SubjectWeekViewModel(private val api: SchedulingApi) {
    var sessions by mutableStateOf<List<SessionView>>(emptyList())
        private set
    var days by mutableStateOf<List<CalendarDay>>(emptyList())
        private set
    /** The office's open drafts, for the version switch; empty for everyone else or when unread. */
    var drafts by mutableStateOf<List<TimetableSummary>>(emptyList())
        private set
    /** The groups a teacher teaches, the only groups a teacher's week may link to. Null means every group (the office). */
    var linkableGroups by mutableStateOf<Set<String>?>(null)
        private set
    var answer by mutableStateOf(Answer.Pending)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    /** Reads what the links and the switch need once: the office's drafts, or a teacher's own groups. */
    suspend fun loadContext(office: Boolean) {
        try {
            if (office) {
                drafts = api.listTimetables().filter { it.status == "draft" }.sortedBy { it.effectiveFrom }
            } else {
                linkableGroups = api.listGroups().mapTo(mutableSetOf()) { it.id }
            }
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            // Without them the week still shows; there is just no switch and no group link.
            linkableGroups = linkableGroups ?: emptySet()
        }
    }

    /** Loads the week `[from, to)`: the published sessions, or the draft [draftId] read as that week, and its days. */
    suspend fun load(subject: WeekSubject, from: String, to: String, draftId: String? = null): Boolean {
        answer = Answer.Pending
        problem = null
        return try {
            coroutineScope {
                val rows = async {
                    if (draftId == null) api.listSubjectSessions(subject, from, to)
                    else api.getTimetableProjection(draftId, subject, from, to).map(::asSession)
                }
                val calendar = async { api.getCalendarWeek(subject, from, to) }
                sessions = rows.await().sortedWith(compareBy<SessionView> { it.sessionDate }.thenBy { it.startTime })
                days = calendar.await()
            }
            answer = Answer.Received
            true
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            sessions = emptyList()
            days = emptyList()
            problem = problemOf(e)
            answer = Answer.Unavailable
            false
        }
    }
}

/** What the header says of a subject: its name, and whether it is still active (an archived group, an ended teacher, a withdrawn pupil). */
data class SubjectHeading(val name: String, val active: Boolean)

/** A draft slot on one date, shown like a session: a draft has no changes, cancellations or cover. */
internal fun asSession(slot: ProjectedSlot) = SessionView(
    id = "draft:${slot.date}:${slot.start}:${slot.group.id}:${slot.teacher?.id}:${slot.room?.id}",
    group = slot.group,
    sessionDate = slot.date,
    startTime = slot.start,
    endTime = slot.end,
    status = "scheduled",
    room = slot.room,
    teacher = slot.teacher,
)

/** The other subjects a week links to (019 FR-004), in the order met: its groups, teachers and rooms. */
internal fun subjectLinks(sessions: List<SessionView>, groups: Set<String>?, office: Boolean): List<Pair<WeekSubject, String>> {
    val links = linkedMapOf<WeekSubject, String>()
    sessions.forEach { s ->
        if (groups == null || s.group.id in groups) links.putIfAbsent(WeekSubject(SubjectKind.Group, s.group.id), s.group.label)
    }
    if (office) {
        sessions.mapNotNull(SessionView::teacher).forEach { t: NamedRef -> links.putIfAbsent(WeekSubject(SubjectKind.Teacher, t.id), t.name) }
        sessions.mapNotNull(SessionView::room).forEach { r: NamedRef -> links.putIfAbsent(WeekSubject(SubjectKind.Room, r.id), r.name) }
    }
    return links.toList()
}
