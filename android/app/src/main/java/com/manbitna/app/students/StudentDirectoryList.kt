package com.manbitna.app.students

import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.StudentSummary
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.home.DataList
import com.manbitna.app.home.DataPage
import com.manbitna.app.home.studentRequest

/** The students list of the data view (046; 002 T054): the rows, and the group filter's choices. */
class StudentDirectoryList(private val api: StudentsApi, private val membershipId: String) {
    var groups: List<Pair<String, String>> = emptyList()
        private set

    val data = DataList<StudentSummary> { query, cursor ->
        val asked = if (cursor == null) query else query + ("cursor" to cursor)
        when (val res = studentRequest { api.listDirectory(membershipId, asked) }) {
            is ApiResult.Ok -> {
                if (res.value.groupChoices.isNotEmpty()) groups = res.value.groupChoices
                DataPage(res.value.items, res.value.nextCursor, res.value.views, res.value.total)
            }
            is ApiResult.Err -> throw IllegalStateException(res.problem.title)
        }
    }
}
