package com.manbitna.app.demo

import com.manbitna.api.ProblemException
import com.manbitna.api.demo.DemoApi
import com.manbitna.api.demo.DemoMailboxMessage
import com.manbitna.api.demo.DemoPersona
import com.manbitna.api.demo.DemoSession
import com.manbitna.app.auth.SessionStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class DemoState(
    val probed: Boolean = false,
    val isDemoServer: Boolean = false,
    val hasCopy: Boolean = false,
    val personas: List<DemoPersona> = emptyList(),
    val activePersona: String? = null,
    val busy: Boolean = false,
    val errorCode: String? = null,
    val errorTitle: String? = null,
    val mailboxMessages: List<DemoMailboxMessage> = emptyList(),
    val mailboxNextCursor: String? = null,
    val mailboxLoading: Boolean = false,
    val mailboxError: String? = null,
)

/**
 * Coordinates the Android demo flow when the configured server answers `GET /demo/personas`
 * (feature 010 T022; FR-004, FR-005, FR-006, FR-009, FR-012, research R13).
 *
 * Against a staging or production server (`GET /demo/personas` -> 404), [DemoState.isDemoServer]
 * stays false and the app runs its ordinary sign-in flow unchanged.
 */
class DemoViewModel(
    private val api: DemoApi,
    private val store: SessionStore,
    private val scope: CoroutineScope,
) {
    private val _state = MutableStateFlow(DemoState())
    val state: StateFlow<DemoState> = _state.asStateFlow()

    fun probe() {
        scope.launch {
            val savedVisit = store.readDemoVisitToken()
            val savedPersona = store.readDemoPersona()
            val response = runCatching { api.personas(savedVisit) }.getOrNull()
            if (response == null) {
                _state.update { it.copy(probed = true, isDemoServer = false) }
                return@launch
            }
            val ended = !savedVisit.isNullOrBlank() && !response.hasCopy
            if (ended) {
                store.saveDemoVisitToken(null)
            }
            _state.update {
                it.copy(
                    probed = true,
                    isDemoServer = true,
                    hasCopy = response.hasCopy,
                    personas = response.personas,
                    activePersona = savedPersona,
                    errorCode = if (ended) "demo_copy_ended" else null,
                    errorTitle = null,
                )
            }
        }
    }

    fun enter(personaKey: String, onEntered: () -> Unit) {
        scope.launch {
            _state.update { it.copy(busy = true, errorCode = null, errorTitle = null) }
            val visit = store.readDemoVisitToken().takeIf { _state.value.hasCopy }
            runCatching { api.enter(personaKey, visit) }
                .onSuccess { session ->
                    persistSession(session)
                    _state.update {
                        it.copy(
                            busy = false,
                            hasCopy = true,
                            activePersona = session.persona,
                            errorCode = null,
                            errorTitle = null,
                        )
                    }
                    onEntered()
                }
                .onFailure { err ->
                    handleDemoError(err, onCopyEnded = null)
                }
        }
    }

    fun switchRole(personaKey: String, onSwitched: () -> Unit, onCopyEnded: () -> Unit) {
        scope.launch {
            val visit = store.readDemoVisitToken()
            if (visit.isNullOrBlank()) {
                handleCopyEnded(onCopyEnded)
                return@launch
            }
            _state.update { it.copy(busy = true, errorCode = null, errorTitle = null) }
            runCatching { api.switchRole(personaKey, visit) }
                .onSuccess { session ->
                    persistSession(session)
                    _state.update {
                        it.copy(
                            busy = false,
                            hasCopy = true,
                            activePersona = session.persona,
                            errorCode = null,
                            errorTitle = null,
                        )
                    }
                    onSwitched()
                }
                .onFailure { err ->
                    handleDemoError(err, onCopyEnded = onCopyEnded)
                }
        }
    }

    fun startOver(onRestarted: () -> Unit, onCopyEnded: () -> Unit) {
        scope.launch {
            val visit = store.readDemoVisitToken()
            if (visit.isNullOrBlank()) {
                handleCopyEnded(onCopyEnded)
                return@launch
            }
            _state.update { it.copy(busy = true, errorCode = null, errorTitle = null) }
            runCatching { api.startOver(visit, _state.value.activePersona) }
                .onSuccess { session ->
                    persistSession(session)
                    _state.update {
                        it.copy(
                            busy = false,
                            hasCopy = true,
                            activePersona = session.persona,
                            mailboxMessages = emptyList(),
                            mailboxNextCursor = null,
                            errorCode = null,
                            errorTitle = null,
                        )
                    }
                    onRestarted()
                }
                .onFailure { err ->
                    handleDemoError(err, onCopyEnded = onCopyEnded)
                }
        }
    }

    fun loadMailbox(reset: Boolean = true) {
        scope.launch {
            val cursor = if (reset) null else _state.value.mailboxNextCursor
            if (!reset && cursor == null) return@launch
            _state.update { it.copy(mailboxLoading = true, mailboxError = null) }
            runCatching { api.mailbox(cursor) }
                .onSuccess { page ->
                    _state.update { current ->
                        current.copy(
                            mailboxLoading = false,
                            mailboxMessages = if (reset) page.messages else current.mailboxMessages + page.messages,
                            mailboxNextCursor = page.nextCursor,
                            mailboxError = null,
                        )
                    }
                }
                .onFailure { err ->
                    val title = (err as? ProblemException)?.problem?.title ?: err.message
                    _state.update { it.copy(mailboxLoading = false, mailboxError = title) }
                }
        }
    }

    fun clearError() {
        _state.update { it.copy(errorCode = null, errorTitle = null) }
    }

    private suspend fun persistSession(session: DemoSession) {
        store.saveToken(session.sessionToken)
        store.saveActiveMembershipId(session.membershipId)
        store.saveDemoVisitToken(session.visitToken)
        store.saveDemoPersona(session.persona)
    }

    private suspend fun handleDemoError(err: Throwable, onCopyEnded: (() -> Unit)?) {
        val problem = (err as? ProblemException)?.problem
        if (problem?.code == "demo_copy_ended") {
            handleCopyEnded(onCopyEnded)
            return
        }
        _state.update {
            it.copy(
                busy = false,
                errorCode = problem?.code,
                errorTitle = problem?.title ?: err.message,
            )
        }
    }

    private suspend fun handleCopyEnded(onCopyEnded: (() -> Unit)?) {
        store.saveDemoVisitToken(null)
        store.clear()
        _state.update {
            it.copy(
                busy = false,
                hasCopy = false,
                activePersona = null,
                errorCode = "demo_copy_ended",
                errorTitle = null,
            )
        }
        onCopyEnded?.invoke()
    }
}
