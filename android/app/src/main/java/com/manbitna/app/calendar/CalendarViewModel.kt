package com.manbitna.app.calendar

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.AcademicYear
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.CalendarException
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.Programme
import com.manbitna.app.api.Room
import com.manbitna.app.api.SchedulingApi

/** Thin state holder for US1 calendar screens (years/terms, exceptions, programmes, rooms). */
class CalendarViewModel(
    private val api: SchedulingApi,
    /** The active campuses; a role that may not read them gets none, and the school then says what is missing. */
    private val listCampuses: suspend () -> List<NamedRef> = { emptyList() },
) {
    var campuses by mutableStateOf<List<NamedRef>>(emptyList())
        private set
    var loading by mutableStateOf(false)
        private set
    var years by mutableStateOf<List<AcademicYear>>(emptyList())
        private set
    var exceptions by mutableStateOf<List<CalendarException>>(emptyList())
        private set
    var programmes by mutableStateOf<List<Programme>>(emptyList())
        private set
    var rooms by mutableStateOf<List<Room>>(emptyList())
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    fun clearProblem() {
        problem = null
    }

    suspend fun loadAll() = runCatchingProblem {
        years = api.listAcademicYears()
        exceptions = api.listCalendarExceptions()
        programmes = api.listProgrammes(includeDisabled = true)
        rooms = api.listRooms(includeArchived = true)
        campuses = listCampuses()
    }

    suspend fun createYear(label: String, startsOn: String, endsOn: String): Boolean = runCatchingProblem {
        api.createAcademicYear(label, startsOn, endsOn)
        years = api.listAcademicYears()
    }

    suspend fun createTerm(yearId: String, label: String, startsOn: String, endsOn: String): Boolean = runCatchingProblem {
        api.createTerm(yearId, label, startsOn, endsOn)
        years = api.listAcademicYears()
    }

    suspend fun draftException(
        kind: String,
        label: String,
        startsOn: String,
        endsOn: String,
        programmeId: String? = null,
    ): Boolean = runCatchingProblem {
        api.draftCalendarException(kind, label, startsOn, endsOn, programmeId)
        exceptions = api.listCalendarExceptions()
    }

    suspend fun createProgramme(name: String, teachingDays: List<Int>?): Boolean = runCatchingProblem {
        api.createProgramme(name, teachingDays)
        programmes = api.listProgrammes(includeDisabled = true)
    }

    suspend fun updateProgrammeDays(id: String, teachingDays: List<Int>?): Boolean = runCatchingProblem {
        api.updateProgramme(id, name = null, teachingDays = teachingDays, enabled = null)
        programmes = api.listProgrammes(includeDisabled = true)
    }

    suspend fun createRoom(name: String, campusId: String? = null): Boolean = runCatchingProblem {
        api.createRoom(name, campusId)
        rooms = api.listRooms(includeArchived = true)
    }

    suspend fun archiveRoom(id: String): Boolean = runCatchingProblem {
        api.archiveRoom(id)
        rooms = api.listRooms(includeArchived = true)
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
