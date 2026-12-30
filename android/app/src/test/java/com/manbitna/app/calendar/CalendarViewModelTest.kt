package com.manbitna.app.calendar

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.NamedRef
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** T025 (US1): years and terms, exception draft, programme teaching days, rooms, and localized server problems. */
class CalendarViewModelTest {

    @Test
    fun createsYearsTermsExceptionsProgrammesAndRooms() = runBlocking {
        val api = FakeSchedulingApi()
        val vm = CalendarViewModel(api)

        assertTrue(vm.createYear("2026/2027", "2026-09-01", "2027-07-01"))
        val yearId = vm.years.single().id
        assertTrue(vm.createTerm(yearId, "الفصل الأول", "2026-09-01", "2026-12-20"))
        assertEquals(1, vm.years.single().terms.size)

        assertTrue(vm.draftException("holiday", "عطلة الخريف", "2027-03-10", "2027-03-15"))
        assertEquals("draft", vm.exceptions.single().status)

        assertTrue(vm.createProgramme("العربية", listOf(6, 1)))
        assertEquals(listOf(6, 1), vm.programmes.single().teachingDays)

        assertTrue(vm.createRoom("غرفة ١"))
        assertEquals("غرفة ١", vm.rooms.single().name)
        assertTrue(vm.archiveRoom(vm.rooms.single().id))
        assertTrue(vm.rooms.single().archived)
        assertNull(vm.problem)
    }

    @Test
    fun surfacesLocalizedServerProblemTitleAndFieldErrors() = runBlocking {
        val api = FakeSchedulingApi().apply {
            problems["createTerm"] = ApiProblem(
                status = 422,
                code = "term_overlap",
                title = "يتداخل هذا الفصل مع فصل آخر.",
                errors = mapOf("starts_on" to "تاريخ البداية متداخل"),
            )
        }
        val vm = CalendarViewModel(api)
        vm.createYear("2026/2027", "2026-09-01", "2027-07-01")

        val ok = vm.createTerm(vm.years.single().id, "الفصل الثاني", "2026-10-01", "2026-12-31")
        assertFalse(ok)
        assertEquals("يتداخل هذا الفصل مع فصل آخر.", vm.problem?.title)
        assertEquals("تاريخ البداية متداخل", vm.problem?.errors?.get("starts_on"))
    }

    /** 003 FR-027: a room belongs to one of the school's active campuses. */
    @Test
    fun aRoomIsAddedToTheChosenCampus() = runBlocking {
        val api = FakeSchedulingApi()
        val vm = CalendarViewModel(api) { listOf(NamedRef("c-1", "المقر الرئيسي")) }
        vm.loadAll()
        assertEquals("c-1", vm.campuses.single().id)
        assertTrue(vm.createRoom("غرفة 6", vm.campuses.single().id))
        assertEquals("c-1", api.rooms.single().campusId)
    }
}
