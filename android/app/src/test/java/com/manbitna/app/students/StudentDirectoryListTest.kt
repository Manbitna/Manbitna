package com.manbitna.app.students

import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.StudentPage
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentSummary
import com.manbitna.app.ui.components.MbDataPhase
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Test

/** The students list of the data view (046; 002 T054): state to address, cursor pages, late answers. */
class StudentDirectoryListTest {
    private fun pupil(id: String) = StudentSummary(id, "p-$id", id, nameAr = "إيمان", status = StudentStatus.Enrolled)

    @Test
    fun theStateIsTheAddressAndPagesAppend() = runBlocking {
        val asked = mutableListOf<Map<String, String>>()
        val api = object : FakeStudentsApi() {
            override fun listDirectory(membershipId: String, query: Map<String, String>): ApiResult<StudentPage> {
                asked.add(query)
                val first = query["cursor"] == null
                return ApiResult.Ok(StudentPage(listOf(pupil(if (first) "s-1" else "s-2")), if (first) "c-2" else null, total = 2))
            }
        }
        val list = StudentDirectoryList(api, "m").data
        list.state = list.state.withView("archived").withQuery("ايمان")
        list.load()
        list.more()
        assertEquals(listOf("s-1", "s-2"), list.page.items.map { it.studentId })
        assertEquals(mapOf("view" to "archived", "q" to "ايمان", "cursor" to "c-2"), asked.last())
    }

    @Test
    fun anAnswerForAnOlderStateIsDropped() = runBlocking {
        lateinit var list: com.manbitna.app.home.DataList<StudentSummary>
        val api = object : FakeStudentsApi() {
            override fun listDirectory(membershipId: String, query: Map<String, String>): ApiResult<StudentPage> {
                list.state = list.state.withQuery("جديد")
                return ApiResult.Ok(StudentPage(listOf(pupil("s-1"))))
            }
        }
        list = StudentDirectoryList(api, "m").data
        list.load()
        assertEquals(emptyList<StudentSummary>(), list.page.items)
        assertEquals(MbDataPhase.Loading, list.phase)
    }

    /** 003 FR-010a: «every result» is every page of the state, not the loaded rows. 002 FR-029, FR-031: the list opens where it was sent. */
    @Test
    fun theWholeSelectionIsReadPageByPage() = kotlinx.coroutines.runBlocking {
        val asked = mutableListOf<Map<String, String>>()
        val api = object : FakeStudentsApi() {
            override fun listDirectory(membershipId: String, query: Map<String, String>): ApiResult<StudentPage> {
                asked += query
                val second = query["cursor"] == "2"
                val item = StudentSummary(if (second) "s-2" else "s-1", "p", "1", status = StudentStatus.Enrolled)
                return ApiResult.Ok(StudentPage(listOf(item), nextCursor = if (second) null else "2"))
            }
        }
        val list = StudentDirectoryList(api, "m-1", mapOf("view" to "applicant", "import" to "b-1"))
        assertEquals("applicant", list.data.state.view)
        assertEquals(mapOf("import" to "b-1"), list.data.state.filters)
        list.data.state = list.data.state.copy(ids = setOf("s-9"))
        assertEquals(listOf("s-9"), list.selectedIds())
        list.data.state = list.data.state.selectAll()
        assertEquals(listOf("s-1", "s-2"), list.selectedIds())
        assertEquals("b-1", asked.last()["import"])
        assertEquals("applicant", asked.last()["view"])
    }
}
