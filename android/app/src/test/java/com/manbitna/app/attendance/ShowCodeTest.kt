package com.manbitna.app.attendance

import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.CheckInDto
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.MarkLabelsDto
import com.manbitna.app.api.RegisterCanDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.api.TeacherOfRecordDto
import com.manbitna.app.attendance.local.decodeRegisterView
import com.manbitna.app.attendance.local.encodeRegisterView
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import java.time.Instant

class ShowCodeTest {
    private val key = CheckInDto(
        phoneKey = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
        teacherMembershipId = "00000000-0000-7000-8000-000000000002",
        windowOpensAt = "2026-12-10T07:45:00+00:00",
        windowClosesAt = "2026-12-10T09:00:00+00:00",
        serverTime = "2026-12-10T07:00:00+00:00",
    )
    private val session = "00000000-0000-7000-8000-000000000001"

    private fun at(time: String) = checkInCodeAt(key, session, Instant.parse(time).toEpochMilli())

    @Test
    fun theCodeShowsOnlyInsideTheScanWindow() {
        assertNull(at("2026-12-10T07:44:59Z"))
        assertNotNull(at("2026-12-10T07:45:00Z"))
        assertNull(at("2026-12-10T09:00:00Z"))
    }

    private fun view(checkIn: CheckInDto?, source: String?) = RegisterViewDto(
        session = AttendanceSessionRef(session, GroupRef("g-1", "الأولى أ"), "2026-12-10", "08:00", "09:00"),
        scope = "session",
        status = "in_progress",
        revision = 1,
        dueAt = "2026-12-10T09:00:00Z",
        overdue = false,
        teacherOfRecord = TeacherOfRecordDto("st-a", "أمينة", "regular"),
        labels = MarkLabelsDto("حاضر", "غائب", "متأخر", "بعذر"),
        roster = listOf(RosterEntryDto("p-1", "أمين", source?.let { "present" }, source = source)),
        correctionWindowEndsAt = "2026-12-11T23:00:00Z",
        can = RegisterCanDto(write = true, submit = true, correct = false, release = false, submitLate = false),
        serverTime = "2026-12-10T07:00:00Z",
        checkIn = checkIn,
    )

    @Test
    fun theKeyAndTheMarkSourceSurviveTheOfflineCopy() {
        val stored = view(key, "check_in_phone")
        assertEquals(stored, decodeRegisterView(encodeRegisterView(stored)))
        assertNull(decodeRegisterView(encodeRegisterView(view(null, null)))!!.checkIn)
    }

    @Test
    fun rereadingBringsScannedMarksAndDropsALostKey() = runBlocking {
        val api = FakeAttendanceApi()
        api.registers[session] = view(key, null)
        val serverNow = Instant.parse("2026-12-10T07:00:00Z").toEpochMilli()
        val vm = RegisterViewModel(api, nowMs = { serverNow - 90_000 })
        vm.open(session)
        assertEquals("a phone 90 s behind is corrected", 90_000L, vm.clockOffsetMs)

        api.registers[session] = view(key, "check_in_phone")
        vm.refreshCheckIns()
        assertEquals("check_in_phone", vm.register!!.roster.single().source)

        api.registers[session] = view(null, "check_in_phone")
        vm.refreshCheckIns()
        assertNull(vm.register!!.checkIn)
        assertEquals("the scanned mark is on the register again", "present", vm.marks["p-1"])
    }
}
