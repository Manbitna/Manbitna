package com.manbitna.app.students

import com.manbitna.app.home.query
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.ApiProblem
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.StudentSummary
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.home.DataList
import com.manbitna.app.home.DataPage
import com.manbitna.app.home.studentRequest

/** The students list of the data view (046; 002 T054): the rows, and the group filter's choices. */
class StudentDirectoryList(
    private val api: StudentsApi,
    private val membershipId: String,
    /** What the page that opened the list asked for: a view, an import (FR-029, FR-031). */
    start: Map<String, String> = emptyMap(),
) {
    var groups: List<Pair<String, String>> = emptyList()
        private set

    val data = DataList<StudentSummary> { query, cursor ->
        // Without `view` the API keeps its old default, applicants included, which no tab says.
        val viewed = mapOf("view" to "enrolled") + query
        val asked = if (cursor == null) viewed else viewed + ("cursor" to cursor)
        when (val res = studentRequest { api.listDirectory(membershipId, asked) }) {
            is ApiResult.Ok -> {
                if (res.value.groupChoices.isNotEmpty()) groups = res.value.groupChoices
                DataPage(res.value.items, res.value.nextCursor, res.value.views, res.value.total)
            }
            is ApiResult.Err -> throw IllegalStateException(res.problem.title)
        }
    }

    init {
        // 005 FR-037: a notice's review leads to the pupils with an unverified guardian.
        data.state = data.state.copy(view = start["view"] ?: "attention".takeIf { it in start }, filters = start.filterKeys { it == "import" || it == "attention" })
    }

    /** The pupils of the selection. The bulk add takes ids, so «every result» is read page by page. */
    suspend fun selectedIds(): List<String> {
        if (!data.state.all) return data.state.ids.toList()
        val query = mapOf("view" to "enrolled") + data.state.query() + ("limit" to "100")
        val ids = mutableListOf<String>()
        var cursor: String? = null
        do {
            val page = when (val r = studentRequest { api.listDirectory(membershipId, if (cursor == null) query else query + ("cursor" to cursor!!)) }) {
                is ApiResult.Ok -> r.value
                // Never a part of the selection in silence.
                is ApiResult.Err -> throw ProblemException(ApiProblem(r.problem.status, r.problem.code, r.problem.title))
            }
            ids += page.items.map { it.studentId }
            cursor = page.nextCursor
        } while (cursor != null)
        return ids
    }
}
