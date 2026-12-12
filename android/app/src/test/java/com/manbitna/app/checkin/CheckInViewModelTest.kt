package com.manbitna.app.checkin

import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.TransportFailure
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CheckInViewModelTest {
    @Test
    fun sendsTheCardForTheSelectedRegister() = runBlocking {
        val api = FakeAttendanceApi()
        val vm = CheckInViewModel(api, "register-session")
        vm.scanned("mbc1:fictional")
        assertEquals(CheckInState.Answered("accepted", "عمر"), vm.state)
        assertEquals("register-session", api.scans.single().second)
        assertEquals("mbc1:fictional", api.scans.single().third)
    }

    @Test
    fun offlineScanShowsFailure() = runBlocking {
        val api = FakeAttendanceApi()
        api.nextProblem = TransportFailure.Offline.problem()
        val vm = CheckInViewModel(api, "register-session")
        vm.scanned("mbc1:fictional")
        assertTrue(vm.state is CheckInState.Failed)
        assertTrue(api.scans.isEmpty())
    }
}
