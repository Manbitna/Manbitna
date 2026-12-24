package com.manbitna.app.groups

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.GroupEnrolment
import com.manbitna.app.api.GroupRoster
import com.manbitna.app.api.GroupSummary
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.TeachingAssignment
import com.manbitna.app.home.DataList
import com.manbitna.app.api.NamedRef
import kotlinx.coroutines.CancellationException

/**
 * Thin state holder for US3 groups, teachers, rosters by date, enrolments, capacity override and transfers.
 */
class GroupsViewModel(internal val api: SchedulingApi) {
    var loading by mutableStateOf(false)
        private set
    var groups by mutableStateOf<List<GroupSummary>>(emptyList())
        private set
    /** The list on the data view (046). */
    val data = DataList(api::groupsList)
    var programmes by mutableStateOf<List<NamedRef>>(emptyList())
        private set
    var years by mutableStateOf<List<NamedRef>>(emptyList())
        private set

    /** The filter choices; a role that may not read the calendar simply has no filter. */
    suspend fun loadFilters() {
        programmes = quiet { api.listProgrammes(includeDisabled = false).map { NamedRef(it.id, it.name) } }
        years = quiet { api.listAcademicYears().map { NamedRef(it.id, it.label) } }
    }

    private suspend fun quiet(read: suspend () -> List<NamedRef>): List<NamedRef> = try {
        read()
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (_: Exception) {
        emptyList()
    }

    var currentGroup by mutableStateOf<GroupSummary?>(null)
        private set
    var assignments by mutableStateOf<List<TeachingAssignment>>(emptyList())
        private set
    /** The office's roster list (046), kept with the group. */
    fun rosterList(groupId: String) = com.manbitna.app.home.DataList<com.manbitna.app.api.RosterEntry> { query, _ -> api.browseRoster(groupId, query) }

    var roster by mutableStateOf<GroupRoster?>(null)
        private set
    var rosterDate by mutableStateOf<String?>(null)
        private set
    var enrolments by mutableStateOf<List<GroupEnrolment>>(emptyList())
        private set
    var capacityWarning by mutableStateOf<ApiProblem?>(null)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    fun clearProblem() {
        problem = null
        capacityWarning = null
    }

    suspend fun loadGroups(q: String? = null, includeArchived: Boolean = false) = runCatchingProblem {
        groups = api.listGroups(q = q, includeArchived = includeArchived)
    }

    suspend fun loadGroup(groupId: String, onDate: String? = null, office: Boolean = true) = runCatchingProblem {
        currentGroup = api.getGroup(groupId)
        rosterDate = onDate
        roster = api.getGroupRoster(groupId, on = onDate)
        if (office) {
            assignments = api.listGroupTeachers(groupId)
            enrolments = api.listGroupEnrolments(groupId, includeEnded = true)
        }
    }

    suspend fun loadRoster(groupId: String, onDate: String?) = runCatchingProblem {
        rosterDate = onDate
        roster = api.getGroupRoster(groupId, on = onDate)
    }

    suspend fun createGroup(programmeId: String, termId: String, label: String, capacity: Int?): Boolean = runCatchingProblem {
        api.createGroup(programmeId, termId, label, capacity)
        groups = api.listGroups()
    }

    suspend fun assignTeacher(groupId: String, staffId: String, startsOn: String): Boolean = runCatchingProblem {
        api.assignTeacher(groupId, staffId, startsOn)
        assignments = api.listGroupTeachers(groupId)
    }

    suspend fun endAssignment(groupId: String, assignmentId: String, effectiveOn: String, reason: String): Boolean = runCatchingProblem {
        api.endAssignment(assignmentId, effectiveOn, reason)
        assignments = api.listGroupTeachers(groupId)
    }

    /**
     * Adds a student to [groupId]. If the server refuses with `capacity_exceeded` + `canOverride`,
     * [capacityWarning] is set so the UI shows the warning and asks for an override reason.
     */
    suspend fun addStudent(
        groupId: String,
        studentId: String,
        startsOn: String,
        capacityOverrideReason: String? = null,
    ): Boolean {
        loading = true
        problem = null
        capacityWarning = null
        return try {
            api.addStudentToGroup(groupId, studentId, startsOn, capacityOverrideReason)
            enrolments = api.listGroupEnrolments(groupId, includeEnded = true)
            roster = api.getGroupRoster(groupId, on = rosterDate)
            true
        } catch (e: ProblemException) {
            if (e.problem.code == "capacity_exceeded" && e.problem.canOverride) {
                capacityWarning = e.problem
            } else {
                problem = e.problem
            }
            false
        } finally {
            loading = false
        }
    }

    suspend fun endMembership(groupId: String, enrolmentId: String, effectiveOn: String, reason: String): Boolean = runCatchingProblem {
        api.endEnrolment(enrolmentId, effectiveOn, reason)
        enrolments = api.listGroupEnrolments(groupId, includeEnded = true)
        roster = api.getGroupRoster(groupId, on = rosterDate)
    }

    suspend fun transferStudent(
        studentId: String,
        fromGroupId: String,
        toGroupId: String,
        effectiveOn: String,
        reason: String,
        capacityOverrideReason: String? = null,
    ): Boolean {
        loading = true
        problem = null
        capacityWarning = null
        return try {
            api.transferStudent(studentId, fromGroupId, toGroupId, effectiveOn, reason, capacityOverrideReason)
            enrolments = api.listGroupEnrolments(fromGroupId, includeEnded = true)
            roster = api.getGroupRoster(fromGroupId, on = rosterDate)
            true
        } catch (e: ProblemException) {
            if (e.problem.code == "capacity_exceeded" && e.problem.canOverride) {
                capacityWarning = e.problem
            } else {
                problem = e.problem
            }
            false
        } finally {
            loading = false
        }
    }

    private suspend fun runCatchingProblem(block: suspend () -> Unit): Boolean {
        loading = true
        problem = null
        return try {
            block()
            true
        } catch (e: ProblemException) {
            problem = e.problem
            false
        } finally {
            loading = false
        }
    }
}
