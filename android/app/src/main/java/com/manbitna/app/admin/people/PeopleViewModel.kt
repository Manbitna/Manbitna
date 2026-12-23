package com.manbitna.app.admin.people

import com.manbitna.app.home.DataList
import com.manbitna.app.home.DataPage
import com.manbitna.api.Invitation
import com.manbitna.api.InvitationCreate
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.Person
import com.manbitna.api.PersonCreate
import com.manbitna.api.ProblemException
import com.manbitna.app.ui.FailureKind
import com.manbitna.app.ui.classifyFailure
import com.manbitna.app.ui.failureTitle
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class PeopleUiState(
    val recentInvitations: List<Invitation> = emptyList(),
    val noticeCode: String? = null,
    /** The school's own localized sentence for a refusal the person can fix; never exception text. */
    val errorTitle: String? = null,
    /** Why a request failed when the school sent no sentence of its own (015 FR-039). */
    val failure: FailureKind? = null,
    val fieldErrors: Map<String, String> = emptyMap(),
)

/** The `show` of a list's query: staff, unless a role or another audience is asked for. */
internal fun Map<String, String>.withAudience(): Map<String, String> =
    if ("show" in this || "role" in this) this else this + ("show" to "staff")

/**
 * View-model for people and invitation administration (feature 001 T050, T062; FR-006, FR-007, FR-025).
 */
class PeopleViewModel(
    private val api: ManbitnaApi,
    private val membershipId: String,
    private val scope: CoroutineScope,
) {
    private val _state = MutableStateFlow(PeopleUiState())
    val state: StateFlow<PeopleUiState> = _state.asStateFlow()

    /** The list on the data view (046). The staff is the unfiltered audience; a role looks across all. */
    val data = DataList<Person> { query, cursor ->
        val asked = query.withAudience().let { if (cursor == null) it else it + ("cursor" to cursor) }
        val page = api.peopleList(membershipId, asked)
        DataPage(page.items, page.nextCursor, page.views.map { it.key to it.count }, page.total ?: page.items.size)
    }

    fun load() {
        scope.launch { data.load() }
    }

    fun createPerson(nameAr: String, nameLatin: String, email: String) {
        scope.launch {
            _state.update { it.copy(errorTitle = null, failure = null, noticeCode = null, fieldErrors = emptyMap()) }
            runCatching {
                api.createPerson(
                    membershipId,
                    PersonCreate(
                        nameAr = nameAr.trim().takeIf { it.isNotEmpty() },
                        nameLatin = nameLatin.trim().takeIf { it.isNotEmpty() },
                        email = email.trim().takeIf { it.isNotEmpty() },
                    ),
                )
            }
                .onSuccess {
                    _state.update { it.copy(noticeCode = "person_created") }
                    load()
                }
                .onFailure(::handleError)
        }
    }

    fun updateEmail(personId: String, email: String) {
        scope.launch {
            _state.update { it.copy(errorTitle = null, failure = null, noticeCode = null, fieldErrors = emptyMap()) }
            runCatching { api.updatePersonEmail(membershipId, personId, email.trim().takeIf { it.isNotEmpty() }) }
                .onSuccess {
                    _state.update { it.copy(noticeCode = "saved") }
                    load()
                }
                .onFailure(::handleError)
        }
    }

    fun invite(personId: String, role: String, grants: List<String>, startsOn: String?, endsOn: String?, photo: String? = null) {
        scope.launch {
            _state.update { it.copy(errorTitle = null, failure = null, noticeCode = null, fieldErrors = emptyMap()) }
            runCatching {
                api.createInvitation(
                    membershipId,
                    InvitationCreate(
                        personId = personId,
                        role = role,
                        grants = grants,
                        startsOn = startsOn?.trim()?.takeIf { it.isNotEmpty() },
                        endsOn = endsOn?.trim()?.takeIf { it.isNotEmpty() },
                        photo = photo,
                    ),
                )
            }
                .onSuccess { inv ->
                    val notice = if (inv.status == "queued") "invite_queued" else "invite_sent"
                    _state.update {
                        it.copy(
                            noticeCode = notice,
                            recentInvitations = listOf(inv) + it.recentInvitations.filterNot { r -> r.invitationId == inv.invitationId },
                        )
                    }
                    load()
                }
                .onFailure(::handleError)
        }
    }

    fun revokeInvitation(invitationId: String, reason: String) {
        scope.launch {
            _state.update { it.copy(errorTitle = null, failure = null, noticeCode = null) }
            runCatching { api.revokeInvitation(membershipId, invitationId, reason.trim()) }
                .onSuccess { updated ->
                    _state.update {
                        it.copy(
                            noticeCode = "invite_revoked",
                            recentInvitations = it.recentInvitations.map { r ->
                                if (r.invitationId == updated.invitationId) updated else r
                            },
                        )
                    }
                    load()
                }
                .onFailure(::handleError)
        }
    }

    fun resendInvitation(invitationId: String) {
        scope.launch {
            _state.update { it.copy(errorTitle = null, failure = null, noticeCode = null) }
            runCatching { api.resendInvitation(membershipId, invitationId) }
                .onSuccess { replacement ->
                    _state.update {
                        it.copy(
                            noticeCode = "invite_resent",
                            recentInvitations = listOf(replacement) +
                                it.recentInvitations.filterNot { r -> r.invitationId == invitationId },
                        )
                    }
                    load()
                }
                .onFailure(::handleError)
        }
    }

    private fun handleError(err: Throwable) {
        val problem = (err as? ProblemException)?.problem
        val sentence = failureTitle(err)
        _state.update {
            it.copy(
                errorTitle = sentence,
                failure = if (sentence == null) classifyFailure(err) else null,
                fieldErrors = problem?.errors ?: emptyMap(),
            )
        }
    }
}
