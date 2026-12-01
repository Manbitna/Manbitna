package com.manbitna.app.attendance

import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.MarkLabelsDto
import com.manbitna.app.api.RegisterCanDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.api.TeacherOfRecordDto
import com.manbitna.app.attendance.sync.SyncIndicatorState
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Feature 004 US3 T090: RegisterViewModel indicator states, mark-remaining-present and undo. */
class RegisterViewModelTest {

    @Test
    fun markRemainingTouchesOnlyUnmarkedAndUndoRevertsOnlyThose() = runBlocking {
        val api = FakeAttendanceApi()
        api.registers["s-1"] = RegisterViewDto(
            session = AttendanceSessionRef("s-1", GroupRef("g-1", "الأولى أ"), "2026-11-01", "08:00", "09:00"),
            scope = "day",
            status = "untouched",
            revision = 0,
            dueAt = "2026-11-01T09:00:00Z",
            overdue = false,
            teacherOfRecord = TeacherOfRecordDto("st-a", "أمينة", "regular"),
            labels = MarkLabelsDto("حاضر", "غائب", "متأخر", "بعذر"),
            roster = listOf(
                RosterEntryDto("p-1", "أمين", null),
                RosterEntryDto("p-2", "سلمى", null),
                RosterEntryDto("p-3", "ياسين", null),
            ),
            correctionWindowEndsAt = "2026-11-02T23:00:00Z",
            can = RegisterCanDto(write = true, submit = true, correct = false, release = false, submitLate = false),
            serverTime = "2026-11-01T08:05:00Z",
        )
        val vm = RegisterViewModel(api)
        assertTrue(vm.open("s-1"))
        vm.setMark("p-1", "absent")
        assertEquals(SyncIndicatorState.SAVED_LOCAL, vm.syncState)

        val marked = vm.markRemainingPresent()
        assertEquals(listOf("p-2", "p-3"), marked)
        assertEquals("absent", vm.marks["p-1"])
        assertEquals("present", vm.marks["p-2"])
        assertEquals("present", vm.marks["p-3"])

        vm.undoMarkRemaining()
        assertEquals("absent", vm.marks["p-1"])
        assertNull(vm.marks["p-2"])
        assertNull(vm.marks["p-3"])
    }
}
