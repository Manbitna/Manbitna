package com.manbitna.app.followup

import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.AwaitingReleaseItemDto
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Feature 004 US5 T125: release queue loads awaiting registers and removes released ones. */
class ReleaseQueueViewModelTest {
    @Test
    fun releasesRegisterAndUpdatesQueue() = runBlocking {
        val api = FakeAttendanceApi()
        val s1 = AttendanceSessionRef("s-1", GroupRef("g-1", "الفوج الأول"), "2026-11-01", "09:00", "10:00")
        api.awaitingRelease.add(AwaitingReleaseItemDto(s1, "session", "2026-11-01T10:05:00Z", 9, 1, 0, 0))
        val vm = ReleaseQueueViewModel(api)
        assertTrue(vm.load())
        assertEquals(1, vm.items.size)
        assertTrue(vm.release("s-1"))
        assertTrue(vm.items.isEmpty())
        assertEquals(listOf("s-1"), api.releasedSessions)
    }
}
