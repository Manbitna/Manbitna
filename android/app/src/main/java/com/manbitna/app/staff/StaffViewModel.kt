package com.manbitna.app.staff

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AvailabilityWindow
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.StaffDirectory
import com.manbitna.app.api.StaffDetail
import com.manbitna.app.api.StaffEndResult
import com.manbitna.app.api.StaffSummary

/**
 * Thin state holder for US2 staff directory, detail, availability editor and teacher's own record.
 * The phone block is shown ONLY when [detail]?.contact is non-null (returned by the API).
 */
class StaffViewModel(
    private val api: SchedulingApi,
    val directoryFilter: StaffDirectory? = null,
    val canInvite: Boolean = false,
    val canCreate: Boolean = true,
) {
    suspend fun findPeople(query: String) = api.findStaffPersonCandidates(query)

    /** The directory on the data view (046). */
    val data = com.manbitna.app.home.DataList<com.manbitna.app.api.StaffSummary> { query, cursor ->
        val asked = buildMap {
            put("view", "current")
            putAll(query)
            directoryFilter?.let { put("directory", it.value) }
            cursor?.let { put("cursor", it) }
        }
        api.staffPage(asked)
    }

    var loading by mutableStateOf(false)
        private set
    var query by mutableStateOf("")
        private set
    var kindFilter by mutableStateOf<String?>(null)
        private set
    var directory by mutableStateOf<List<StaffSummary>>(emptyList())
        private set
    /** The employees who do not teach, kept apart when the list is of everyone (003 FR-026). */
    var others by mutableStateOf<List<StaffSummary>>(emptyList())
        private set
    var detail by mutableStateOf<StaffDetail?>(null)
        private set
    var draftAvailability by mutableStateOf<List<AvailabilityWindow>>(emptyList())
        private set
    var lastEndResult by mutableStateOf<StaffEndResult?>(null)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    val showPhoneBlock: Boolean get() = detail?.contact != null

    fun clearProblem() {
        problem = null
    }

    suspend fun search(q: String = query, kind: String? = kindFilter) = runCatchingProblem {
        query = q
        kindFilter = kind
        directory = api.listStaff(q = q.ifBlank { null }, kind = kind, directory = directoryFilter ?: StaffDirectory.Teachers)
        others = if (directoryFilter != null) emptyList() else api.listStaff(q = q.ifBlank { null }, kind = kind, directory = StaffDirectory.Employees)
    }

    suspend fun loadDetail(id: String) = runCatchingProblem {
        val loaded = api.getStaff(id)
        detail = loaded
        draftAvailability = loaded.availability
    }

    suspend fun loadMyRecord() = runCatchingProblem {
        val loaded = api.getMyStaff()
        detail = loaded
        draftAvailability = loaded.availability
    }

    suspend fun updatePhoto(id: String, photo: String?): Boolean = runCatchingProblem {
        api.updateStaffPhoto(id, photo)
        detail = api.getStaff(id)
    }

    suspend fun createStaff(
        nameAr: String,
        kind: String,
        title: String?,
        startsOn: String,
        endsOn: String?,
        photo: String? = null,
        options: com.manbitna.app.api.StaffCreationOptions = com.manbitna.app.api.StaffCreationOptions(),
    ): StaffDetail? {
        var created: StaffDetail? = null
        runCatchingProblem {
            created = api.createStaff(nameAr, kind, title, startsOn, endsOn, teaching = directoryFilter == StaffDirectory.Teachers, photo = photo, options = options)
            detail = created
            draftAvailability = created!!.availability
            directory = api.listStaff(q = query.ifBlank { null }, kind = kindFilter, directory = directoryFilter)
        }
        return created
    }

    /** The week as edited on the page; nothing is sent until [saveAvailability] (048 FR-012). */
    fun setAvailability(windows: List<AvailabilityWindow>) {
        draftAvailability = windows
    }

    fun discardAvailability() {
        draftAvailability = detail?.availability.orEmpty()
    }

    /** Type, title and start date, then the number when [phone] is one to replace (048 FR-006, FR-007). */
    suspend fun updateRecord(kind: String, title: String, startsOn: String?, phone: String?, reason: String): Boolean {
        val before = detail ?: return false
        return runCatchingProblem {
            val saved = api.updateStaff(before.id, kind, title, startsOn)
            // The update answers with the photo's revision only, not its bytes.
            detail = saved.copy(contact = saved.contact ?: before.contact, availability = before.availability, photo = saved.photo ?: before.photo)
            if (phone != null) {
                val contact = api.setStaffContact(before.id, phone, reason)
                detail = detail?.copy(contact = contact)
            }
        }
    }

    /** Sends the full weekly availability set to `PUT /staff/{id}/availability`. */
    suspend fun saveAvailability(): Boolean {
        val id = detail?.id ?: return false
        return runCatchingProblem {
            val saved = api.replaceAvailability(id, draftAvailability)
            draftAvailability = saved
            detail = detail?.copy(availability = saved)
        }
    }

    suspend fun endStint(effectiveOn: String, reason: String): Boolean {
        val id = detail?.id ?: return false
        return runCatchingProblem {
            val res = api.endStaff(id, effectiveOn, reason)
            lastEndResult = res
            detail = res.staff
            directory = api.listStaff(q = query.ifBlank { null }, kind = kindFilter, directory = directoryFilter)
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
