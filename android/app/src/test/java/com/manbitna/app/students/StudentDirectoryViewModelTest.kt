package com.manbitna.app.students

import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.Attention
import com.manbitna.api.students.StudentPage
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentSummary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Unit tests for [StudentDirectoryViewModel] (002 T054): search, filters, pagination, teacher restrictions. */
class StudentDirectoryViewModelTest {

    @Test
    fun anOlderResponseCannotReplaceTheLatestTypedQuery() {
        lateinit var vm: StudentDirectoryViewModel
        val api = object : FakeStudentsApi() {
            override fun listStudents(
                membershipId: String,
                q: String?,
                statuses: List<StudentStatus>,
                attention: Attention?,
                cursor: String?,
                limit: Int?,
            ): ApiResult<StudentPage> {
                vm.setQueryInput("جديد")
                return ApiResult.Ok(StudentPage(listOf(StudentSummary("s-1", "p-1", "S1", nameAr = "قديم", status = StudentStatus.Enrolled))))
            }
        }
        vm = StudentDirectoryViewModel(api, "m-desk")
        vm.setQuery("قديم")
        assertEquals("جديد", vm.uiState.query)
        assertEquals(emptyList<StudentSummary>(), vm.uiState.items)
    }

    @Test
    fun searchFilterAndCursorPaginationWorkTogether() {
        val queries = mutableListOf<Triple<String?, List<StudentStatus>, String?>>()
        val api = object : FakeStudentsApi() {
            override fun listStudents(
                membershipId: String,
                q: String?,
                statuses: List<StudentStatus>,
                attention: Attention?,
                cursor: String?,
                limit: Int?,
            ): ApiResult<StudentPage> {
                queries.add(Triple(q, statuses, cursor))
                return if (cursor == null) {
                    ApiResult.Ok(
                        StudentPage(
                            items = listOf(
                                StudentSummary("s-1", "p-1", "S26-001", nameAr = "إِيمَان", status = StudentStatus.Enrolled),
                            ),
                            nextCursor = "cur-2",
                        ),
                    )
                } else {
                    ApiResult.Ok(
                        StudentPage(
                            items = listOf(
                                StudentSummary("s-2", "p-2", "S26-002", nameAr = "مُحَمَّد أَمِين", status = StudentStatus.Enrolled),
                            ),
                            nextCursor = null,
                        ),
                    )
                }
            }
        }

        val vm = StudentDirectoryViewModel(api, "m-desk", isOffice = true, hasContactVisibility = true)
        vm.setQuery("ايمان")
        assertEquals(1, vm.uiState.items.size)
        assertEquals("cur-2", vm.uiState.nextCursor)

        vm.loadMore()
        assertEquals(2, vm.uiState.items.size)
        assertNull(vm.uiState.nextCursor)
        assertEquals("cur-2", queries.last().third)

        vm.setStatusFilter("archived")
        assertEquals(listOf(StudentStatus.Withdrawn, StudentStatus.Graduated), queries.last().second)
    }

    @Test
    fun teacherCannotSetOfficeAttentionFilter() {
        var seenAttention: Attention? = Attention.NoGuardian
        val api = object : FakeStudentsApi() {
            override fun listStudents(
                membershipId: String,
                q: String?,
                statuses: List<StudentStatus>,
                attention: Attention?,
                cursor: String?,
                limit: Int?,
            ): ApiResult<StudentPage> {
                seenAttention = attention
                return ApiResult.Ok(StudentPage(emptyList()))
            }
        }
        val vm = StudentDirectoryViewModel(api, "m-teacher", isOffice = false, hasContactVisibility = false)
        vm.setAttention(Attention.NoPhone)
        vm.refresh()
        assertNull(vm.uiState.attention)
        assertNull(seenAttention)
    }
}
