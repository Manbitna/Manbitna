package com.manbitna.app.context

import com.manbitna.api.ManbitnaApi
import com.manbitna.api.Me
import com.manbitna.api.MembershipContext
import com.manbitna.api.MembershipSummary
import com.manbitna.api.PreferencesUpdate
import com.manbitna.api.ProblemException
import com.manbitna.app.auth.SessionStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class AppContextState(
    val loading: Boolean = true,
    val authenticated: Boolean = false,
    val me: Me? = null,
    val activeContext: MembershipContext? = null,
    val showChooser: Boolean = false,
    val errorTitle: String? = null,
) {
    val memberships: List<MembershipSummary> get() = me?.memberships.orEmpty()
    val effectiveLanguage: String
        get() = me?.preferredLanguage ?: activeContext?.settings?.language ?: "ar"
    val appearance: String get() = me?.appearance ?: "system"
}

/**
 * Manages the signed-in account and explicit context switching across roles and schools
 * (feature 001 T068; US4, US5, FR-013, FR-014, FR-018).
 *
 * Persists the active membership id in [SessionStore]. If the active membership is revoked
 * (403/401 on the next request), reloads `/me` so the person lands on a remaining role or sign-in.
 */
class ContextViewModel(
    private val api: ManbitnaApi,
    private val store: SessionStore,
    private val scope: CoroutineScope,
) {
    private val _state = MutableStateFlow(AppContextState())
    val state: StateFlow<AppContextState> = _state.asStateFlow()

    fun bootstrap() {
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null) }
            val token = store.readToken()
            if (token.isNullOrBlank()) {
                _state.value = AppContextState(loading = false, authenticated = false)
                return@launch
            }
            loadMeAndActive()
        }
    }

    fun onSignedIn() {
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null) }
            loadMeAndActive()
        }
    }

    fun openChooser() {
        _state.update { it.copy(showChooser = true) }
    }

    fun switchContext(membershipId: String) {
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null, showChooser = false) }
            store.saveActiveMembershipId(membershipId)
            loadContext(membershipId)
        }
    }

    fun refreshActiveContext() {
        val currentId = _state.value.activeContext?.membershipId ?: return
        scope.launch { loadContext(currentId) }
    }

    fun updatePreferences(language: String?, appearance: String?) {
        scope.launch {
            runCatching { api.updatePreferences(PreferencesUpdate(language, appearance)) }
                .onSuccess { updated ->
                    _state.update { it.copy(me = updated, errorTitle = null) }
                    refreshActiveContext()
                }
                .onFailure { err ->
                    _state.update { it.copy(errorTitle = (err as? ProblemException)?.problem?.title ?: err.message) }
                }
        }
    }

    fun signOut(allDevices: Boolean) {
        scope.launch {
            runCatching { if (allDevices) api.signOutAll() else api.signOut() }
            store.clear()
            _state.value = AppContextState(loading = false, authenticated = false)
        }
    }

    private suspend fun loadMeAndActive() {
        runCatching { api.me() }
            .onSuccess { me ->
                val savedId = store.readActiveMembershipId()
                val validSaved = savedId?.takeIf { id -> me.memberships.any { it.membershipId == id } }
                val chosen = validSaved ?: me.memberships.singleOrNull()?.membershipId
                _state.update {
                    it.copy(
                        authenticated = true,
                        me = me,
                        showChooser = chosen == null,
                    )
                }
                if (chosen != null) {
                    store.saveActiveMembershipId(chosen)
                    loadContext(chosen)
                } else {
                    store.saveActiveMembershipId(null)
                    _state.update { it.copy(loading = false, activeContext = null) }
                }
            }
            .onFailure { err ->
                val status = (err as? ProblemException)?.problem?.status
                if (status == 401) {
                    store.clear()
                    _state.value = AppContextState(loading = false, authenticated = false)
                } else {
                    _state.update {
                        it.copy(
                            loading = false,
                            errorTitle = (err as? ProblemException)?.problem?.title ?: err.message,
                        )
                    }
                }
            }
    }

    private suspend fun loadContext(membershipId: String) {
        runCatching { api.context(membershipId) }
            .onSuccess { ctx ->
                _state.update { it.copy(loading = false, activeContext = ctx, showChooser = false, errorTitle = null) }
            }
            .onFailure { err ->
                val status = (err as? ProblemException)?.problem?.status
                when (status) {
                    401 -> {
                        store.clear()
                        _state.value = AppContextState(loading = false, authenticated = false)
                    }
                    403 -> {
                        // Role ended or suspended: drop stale active membership and refresh `/me`.
                        store.saveActiveMembershipId(null)
                        _state.update { it.copy(activeContext = null) }
                        loadMeAndActive()
                    }
                    else -> {
                        _state.update {
                            it.copy(
                                loading = false,
                                errorTitle = (err as? ProblemException)?.problem?.title ?: err.message,
                            )
                        }
                    }
                }
            }
    }
}
