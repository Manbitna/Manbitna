package com.manbitna.app.students

import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.DuplicatePage
import com.manbitna.api.students.DuplicatePair
import com.manbitna.api.students.DuplicateResolve
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentSummary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Unit tests for [DuplicatesViewModel] (002 T109): list pairs, require reason, remove resolved pair. */
class DuplicatesViewModelTest {

    @Test
    fun loadsAndResolvesPairWithReason() {
        val pair = DuplicatePair(
            studentA = StudentSummary("s-a", "p-a", "S26-01", nameAr = "نور الدين", status = StudentStatus.Enrolled),
            studentB = StudentSummary("s-b", "p-b", "S26-02", nameAr = "نور الدين", status = StudentStatus.Enrolled),
            basis = "name_dob",
        )
        var resolved: DuplicateResolve? = null
        val api = object : FakeStudentsApi() {
            override fun listDuplicates(membershipId: String, cursor: String?, limit: Int?): ApiResult<DuplicatePage> =
                ApiResult.Ok(DuplicatePage(listOf(pair), total = 3))

            override fun resolveDuplicate(membershipId: String, request: DuplicateResolve): ApiResult<Unit> {
                resolved = request
                return ApiResult.Ok(Unit)
            }
        }

        val vm = DuplicatesViewModel(api, "m-1")
        vm.load()
        assertEquals(1, vm.uiState.pairs.size)

        vm.resolve(pair, "distinct", "لا")
        assertTrue(vm.uiState.fieldErrors.containsKey("reason"))
        assertEquals(1, vm.uiState.pairs.size)

        vm.resolve(pair, "distinct", "توأمان مختلفان")
        assertEquals("distinct", resolved?.resolution)
        assertEquals("توأمان مختلفان", resolved?.reason)
        assertTrue(vm.uiState.pairs.isEmpty())
        assertEquals(2, vm.uiState.total)
    }
}
