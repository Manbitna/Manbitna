package com.manbitna.app.attendance

import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.MarkLabelsDto
import com.manbitna.app.api.MyRegisterItemDto
import com.manbitna.app.api.RegisterCanDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.TeacherOfRecordDto
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDateTime

/** Feature 004 US7 T146: daily vs per-session scope labels and list rows. */
class RegisterScopeTest {
    @Test
    fun distinguishesDailyAndPerSessionRegisterScopes() = runBlocking {
        val api = FakeAttendanceApi()
        val sDay = AttendanceSessionRef("s-day", GroupRef("g-1", "الأولى أ"), "2026-11-01", "08:00", "09:00")
        val sSess = AttendanceSessionRef("s-sess", GroupRef("g-2", "الفوج الأول"), "2026-11-02", "09:00", "10:00")
        api.myRegisters.add(MyRegisterItemDto(sDay, "day", "untouched", "2026-11-01T09:00:00Z", false, 25, true))
        api.myRegisters.add(MyRegisterItemDto(sSess, "session", "untouched", "2026-11-02T09:15:00Z", true, 8, true))
        api.registers["s-day"] = RegisterViewDto(sDay, "day", "untouched", 0, "2026-11-01T09:00:00Z", false, TeacherOfRecordDto("st-1", "أمينة", "regular"), MarkLabelsDto("حاضر", "غائب", "متأخر", "بعذر"), emptyList(), correctionWindowEndsAt = "2026-11-02T23:00:00Z", can = RegisterCanDto(true, true, false, false, false), serverTime = "2026-11-01T08:00:00Z")
        api.registers["s-sess"] = RegisterViewDto(sSess, "session", "untouched", 0, "2026-11-02T09:15:00Z", false, TeacherOfRecordDto("st-2", "يوسف", "regular"), MarkLabelsDto("حاضر", "غائب", "متأخر", "بعذر"), emptyList(), correctionWindowEndsAt = "2026-11-02T23:00:00Z", can = RegisterCanDto(true, true, false, false, false), serverTime = "2026-11-02T09:00:00Z")

        val vm = RegisterViewModel(api)
        assertTrue(vm.loadMine(LocalDateTime.parse("2026-11-01T10:00")))
        assertEquals(listOf("day", "session"), vm.myRegisters.map { it.scope })

        assertTrue(vm.open("s-day"))
        assertEquals("register_scope_daily", vm.scopeHeaderKey())
        assertTrue(vm.open("s-sess"))
        assertEquals("register_scope_session", vm.scopeHeaderKey())
    }
}
