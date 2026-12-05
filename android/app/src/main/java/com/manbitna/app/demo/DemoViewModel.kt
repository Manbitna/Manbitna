package com.manbitna.app.demo

import com.manbitna.api.ProblemException
import com.manbitna.api.demo.DemoApi
import com.manbitna.api.demo.DemoMailboxMessage
import com.manbitna.api.demo.DemoPersona
import com.manbitna.api.demo.DemoSession
import com.manbitna.app.auth.SessionStore
import com.manbitna.app.ui.FailureKind
import com.manbitna.app.ui.classifyFailure
import com.manbitna.app.ui.failureTitle
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.TimeoutCancellationException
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
    /** The demo school's own localized sentence for a refusal; never exception text (015 FR-039). */
    val errorTitle: String? = null,
    /** Why the last request failed when the school sent no sentence of its own; shown in the app's language. */
    val failure: FailureKind? = null,
    val mailboxMessages: List<DemoMailboxMessage> = emptyList(),
    val mailboxNextCursor: String? = null,
    val mailboxLoading: Boolean = false,
    /** The school's own sentence for a refused mailbox request; never exception text. */
    val mailboxError: String? = null,
    /** Why the mailbox could not be read when the school sent no sentence of its own. */
    val mailboxFailure: FailureKind? = null,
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
                    failure = null,
                )
            }
        }
    }

    fun enter(personaKey: String, onEntered: () -> Unit) {
        scope.launch {
            _state.update { it.copy(busy = true, errorCode = null, errorTitle = null, failure = null) }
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
                            failure = null,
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
            _state.update { it.copy(busy = true, errorCode = null, errorTitle = null, failure = null) }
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
                            failure = null,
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
            _state.update { it.copy(busy = true, errorCode = null, errorTitle = null, failure = null) }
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
                            failure = null,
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
            _state.update { it.copy(mailboxLoading = true, mailboxError = null, mailboxFailure = null) }
            runCatching { api.mailbox(cursor) }
                .onSuccess { page ->
                    _state.update { current ->
                        current.copy(
                            mailboxLoading = false,
                            mailboxMessages = if (reset) page.messages else current.mailboxMessages + page.messages,
                            mailboxNextCursor = page.nextCursor,
                            mailboxError = null,
                            mailboxFailure = null,
                        )
                    }
                }
                .onFailure { err ->
                    if (isCancellation(err)) {
                        _state.update { it.copy(mailboxLoading = false) }
                        throw err
                    }
                    // The school's own sentence when it sent one; otherwise a kind that the screen words in
                    // the app's language. Exception text (it can carry a network address) never reaches the screen.
                    val (sentence, kind) = explain(err)
                    _state.update { it.copy(mailboxLoading = false, mailboxError = sentence, mailboxFailure = kind) }
                }
        }
    }

    fun clearError() {
        _state.update { it.copy(errorCode = null, errorTitle = null, failure = null) }
    }

    private suspend fun persistSession(session: DemoSession) {
        store.saveToken(session.sessionToken)
        store.saveActiveMembershipId(session.membershipId)
        store.saveDemoVisitToken(session.visitToken)
        store.saveDemoPersona(session.persona)
    }

    private suspend fun handleDemoError(err: Throwable, onCopyEnded: (() -> Unit)?) {
        if (isCancellation(err)) {
            _state.update { it.copy(busy = false) }
            throw err
        }
        val problem = (err as? ProblemException)?.problem
        if (problem?.code == "demo_copy_ended") {
            handleCopyEnded(onCopyEnded)
            return
        }
        val (sentence, kind) = explain(err)
        _state.update {
            it.copy(
                busy = false,
                errorCode = problem?.code,
                errorTitle = sentence,
                failure = kind,
            )
        }
    }

    /**
     * What the screen may say about a failed request (015 FR-039): the demo school's own localized
     * sentence when it sent one, otherwise only the kind of failure, which the screen words in the
     * app's language. Exception text is never used: it carries network addresses. The demo client
     * turns an answer that is not a problem document (a Wi-Fi sign-in page, a proxy error) into a
     * problem whose title is the raw body (`http_*` code); that is not the school's sentence either.
     */
    private fun explain(err: Throwable): Pair<String?, FailureKind?> {
        val problem = (err as? ProblemException)?.problem
        if (problem != null && problem.code.startsWith("http_")) return null to FailureKind.Unrecognized
        val sentence = failureTitle(err)
        return sentence to if (sentence == null) classifyFailure(err) else null
    }

    /** A cancelled request is not a failure the person should be told about. */
    private fun isCancellation(err: Throwable): Boolean =
        err is CancellationException && err !is TimeoutCancellationException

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
