package com.manbitna.app.followup

import com.manbitna.app.api.ContactAttemptDto
import com.manbitna.app.api.ContactOptionsDto
import com.manbitna.app.api.CorrectionItemDto
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.StudentAttendanceDto
import com.manbitna.app.api.StudentAttendanceEntryDto
import com.manbitna.app.api.StudentRef
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Feature 004 US4 T113 + US6 T143: pupil attendance history + separate contact attempts. */
class PupilAttendanceViewModelTest {
    @Test
    fun loadsMarksWithCorrectionsAndSeparateContactAttempts() = runBlocking {
        val api = FakeAttendanceApi()
        val st = StudentRef("p-1", "أمين")
        api.studentAttendance = StudentAttendanceDto(
            student = st,
            entries = listOf(
                StudentAttendanceEntryDto(
                    registerDate = "2026-11-01",
                    scope = "day",
                    group = GroupRef("g-1", "الأولى أ"),
                    mark = "excused",
                    submittedMark = "absent",
                    corrected = true,
                    corrections = listOf(CorrectionItemDto("c-1", st, "absent", "absent", "excused", "مكالمة ولي الأمر", "الإدارة", "2026-11-01T10:00:00Z")),
                )
            ),
        )
        api.contactOptions = ContactOptionsDto(
            guardians = emptyList(),
            attempts = listOf(ContactAttemptDto("att-1", "p-1", "gd-1", null, "absence_follow_up", "الإدارة", "2026-11-01T09:30:00Z", "reached")),
        )
        val vm = PupilAttendanceViewModel(api)
        assertTrue(vm.load("p-1"))
        assertEquals(1, vm.attendance?.entries?.size)
        assertEquals(1, vm.contactAttempts.size)
    }
}
