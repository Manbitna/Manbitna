package com.manbitna.app.staff

import com.manbitna.app.api.AvailabilityWindow
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.StaffContact
import com.manbitna.app.api.StaffDetail
import com.manbitna.app.api.StaffSummary
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** T039 (US2): phone block shown only when returned by API; availability editor sends full weekly set; /my/staff. */
class StaffViewModelTest {

    @Test
    fun phoneBlockShownOnlyWhenApiReturnsContact() = runBlocking {
        val api = FakeSchedulingApi()
        val noContact = StaffDetail(
            id = "st-1",
            personId = "p-1",
            name = "أمينة بوزيد",
            kind = "regular",
            title = "معلّمة",
            startsOn = "2026-09-01",
            endsOn = null,
            endedReason = null,
            hasAccount = true,
            roles = listOf("teacher"),
            assignments = emptyList(),
            availability = emptyList(),
            contact = null,
        )
        val withContact = noContact.copy(
            id = "st-2",
            contact = StaffContact("+213555010001", "0555 01 00 01", phoneVerified = true),
        )
        api.staffDetails["st-1"] = noContact
        api.staffDetails["st-2"] = withContact

        val vm = StaffViewModel(api)
        vm.loadDetail("st-1")
        assertFalse("phone block must stay hidden when API omits contact", vm.showPhoneBlock)

        vm.loadDetail("st-2")
        assertTrue("phone block must show when API returns contact", vm.showPhoneBlock)
        assertEquals("0555 01 00 01", vm.detail?.contact?.phoneDisplay)
    }

    @Test
    fun availabilityEditorSendsFullWeeklySet() = runBlocking {
        val api = FakeSchedulingApi()
        val existing = AvailabilityWindow(weekday = 7, startTime = "08:00", endTime = "12:00")
        api.staffDetails["st-1"] = StaffDetail(
            id = "st-1",
            personId = "p-1",
            name = "خالد",
            kind = "regular",
            title = null,
            startsOn = "2026-09-01",
            endsOn = null,
            endedReason = null,
            hasAccount = true,
            roles = emptyList(),
            assignments = emptyList(),
            availability = listOf(existing),
            contact = null,
        )
        val vm = StaffViewModel(api)
        vm.loadDetail("st-1")

        val added = AvailabilityWindow(weekday = 1, startTime = "08:00", endTime = "12:00")
        vm.setAvailability(listOf(existing, added))
        assertTrue(vm.saveAvailability())
        assertEquals(listOf(existing, added), api.lastAvailabilitySent)
    }

    @Test
    fun searchAndTeacherOwnRecordAndEndStint() = runBlocking {
        val api = FakeSchedulingApi()
        api.staffList.add(StaffSummary("st-1", "p-1", "أمينة بوزيد", "regular", null, "2026-09-01", null, true))
        api.staffList.add(StaffSummary("st-2", "p-2", "سعيد", "occasional", null, "2026-09-01", "2027-01-31", false))
        api.myStaff = StaffDetail(
            id = "st-1",
            personId = "p-1",
            name = "أمينة بوزيد",
            kind = "regular",
            title = null,
            startsOn = "2026-09-01",
            endsOn = null,
            endedReason = null,
            hasAccount = true,
            roles = listOf("teacher"),
            assignments = emptyList(),
            availability = emptyList(),
            contact = StaffContact("+213555010001", "0555 01 00 01", true),
        )
        api.staffDetails["st-1"] = api.myStaff!!

        val vm = StaffViewModel(api)
        vm.search(q = "أمينة")
        assertEquals(1, vm.directory.size)

        vm.loadMyRecord()
        assertEquals("أمينة بوزيد", vm.detail?.name)
        assertTrue(vm.showPhoneBlock)

        assertTrue(vm.endStint("2027-01-31", "انتقال"))
        assertEquals("2027-01-31", vm.detail?.endsOn)
        assertEquals(2, vm.lastEndResult?.futureSessionsNeedingTeacher)
    }
}
