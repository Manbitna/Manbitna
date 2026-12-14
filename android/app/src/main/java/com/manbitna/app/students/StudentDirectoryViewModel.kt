package com.manbitna.app.students

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.Attention
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentSummary
import com.manbitna.api.students.StudentsApi

data class StudentDirectoryUiState(
    val query: String = "",
    val statusFilter: String = "current",
    val attention: Attention? = null,
    val items: List<StudentSummary> = emptyList(),
    val nextCursor: String? = null,
    val loading: Boolean = false,
    val error: String? = null,
    val isOffice: Boolean = true,
    val hasContactVisibility: Boolean = false,
)

/**
 * State holder for the student directory (002 T054, T065; FR-009, FR-010):
 * Arabic/Latin/ID/guardian/phone search, status & office attention filters, cursor pagination.
 */
class StudentDirectoryViewModel(
    private val api: StudentsApi,
    private val membershipId: String,
    isOffice: Boolean = true,
    hasContactVisibility: Boolean = false,
) {
    var uiState by mutableStateOf(
        StudentDirectoryUiState(isOffice = isOffice, hasContactVisibility = hasContactVisibility),
    )
        private set

    fun setQuery(q: String) {
        setQueryInput(q)
        refresh()
    }

    fun setQueryInput(q: String) {
        if (q != uiState.query) uiState = uiState.copy(query = q, items = emptyList(), nextCursor = null, loading = true)
    }

    fun setStatusFilter(filter: String) {
        uiState = uiState.copy(statusFilter = filter)
        refresh()
    }

    fun setAttention(attention: Attention?) {
        if (!uiState.isOffice) return
        uiState = uiState.copy(attention = attention)
        refresh()
    }

    fun refresh() {
        fetch(cursor = null, append = false)
    }

    fun loadMore() {
        val next = uiState.nextCursor ?: return
        fetch(cursor = next, append = true)
    }

    private fun fetch(cursor: String?, append: Boolean) {
        val requestedQuery = uiState.query
        val statuses = when (uiState.statusFilter) {
            "archived" -> listOf(StudentStatus.Withdrawn, StudentStatus.Graduated)
            "all" -> StudentStatus.entries
            else -> emptyList()
        }
        val attention = if (uiState.isOffice) uiState.attention else null
        uiState = uiState.copy(loading = true, error = null)
        when (
            val res = api.listStudents(
                membershipId = membershipId,
                q = uiState.query.trim().ifEmpty { null },
                statuses = statuses,
                attention = attention,
                cursor = cursor,
                limit = 25,
            )
        ) {
            is ApiResult.Ok -> {
                if (requestedQuery != uiState.query) return
                val merged = if (append) uiState.items + res.value.items else res.value.items
                uiState = uiState.copy(
                    items = merged,
                    nextCursor = res.value.nextCursor,
                    loading = false,
                )
            }
            is ApiResult.Err -> {
                if (requestedQuery != uiState.query) return
                uiState = uiState.copy(loading = false, error = res.problem.title)
            }
        }
    }
}
