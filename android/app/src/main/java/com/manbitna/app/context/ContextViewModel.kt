package com.manbitna.app.context

import com.manbitna.api.ManbitnaApi
import com.manbitna.app.obs.Obs
import com.manbitna.api.Me
import com.manbitna.api.MembershipContext
import com.manbitna.api.MembershipSummary
import com.manbitna.api.PreferencesUpdate
import com.manbitna.app.auth.OfflineScope
import com.manbitna.app.auth.SessionStore
import com.manbitna.app.auth.VerifiedIdentity
import com.manbitna.app.auth.offlineAccountKey
import com.manbitna.app.auth.tokenFingerprint
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeoutOrNull

data class AppContextState(
    val loading: Boolean = true,
    val authenticated: Boolean = false,
    val me: Me? = null,
    val activeContext: MembershipContext? = null,
    val showChooser: Boolean = false,
    /** A localised title from the school; never an exception message (015 FR-039). */
    val errorTitle: String? = null,
    /**
     * The school cannot be reached: [me] and [activeContext] are the copy it last verified for this
     * session, no older than 72 h (015 FR-030). Only work already allowed then is available.
     */
    val offline: Boolean = false,
    /** Why the last check could not reach the school. Without [authenticated], show a retry, not sign-in. */
    val connectionIssue: ConnectionIssue? = null,
    /** The sign-in ended (401). This account's unsent marks stay on the phone until it signs in again. */
    val sessionExpired: Boolean = false,
    /** Owner of the active context's offline work (015 FR-031); null without a verified context. */
    val offlineScope: OfflineScope? = null,
    /** Unsent marks of roles this account no longer has; deleted only after the person confirms. */
    val unsentForEndedRoles: List<UnsentWork> = emptyList(),
    /** Sign-out waits for the person to confirm deleting marks the school has not received. */
    val signOutPending: PendingSignOut? = null,
    val signOutAllUnconfirmed: Boolean = false,
    /** [tokenFingerprint] of the session that produced [me] and [activeContext]; null when signed out. */
    val sessionKey: String? = null,
    /**
     * Register data from the app's previous storage version is quarantined on this phone: no
     * verified owner, never shown or sent. Only this fact is told (015 FR-031).
     */
    val legacyRegisterData: Boolean = false,
) {
    val memberships: List<MembershipSummary> get() = me?.memberships.orEmpty()
    val effectiveLanguage: String
        get() = me?.preferredLanguage ?: activeContext?.settings?.language ?: "ar"
    val appearance: String get() = me?.appearance ?: "system"
}

/**
 * Manages the signed-in account and explicit context switching across roles and schools
 * (feature 001 T068; US4, US5, FR-013, FR-014, FR-018), offline-aware since 015 (FR-030, FR-031):
 *
 * - The school cannot be reached: the last verified account and context of the same session
 *   (≤ 72 h) stay usable, flagged [AppContextState.offline]; with nothing usable cached the state
 *   asks for a retry. A network failure never signs anyone out.
 * - The sign-in expired (401): back to sign-in; unsent marks stay for the same account.
 * - A role is refused (403): fall back to a remaining role; the ended role's rosters leave the
 *   phone and its unsent marks wait for an explicit discard.
 * - Signing out with unsent marks first tries to send them, then asks before deleting them.
 */
class ContextViewModel(
    private val api: ManbitnaApi,
    private val store: SessionStore,
    private val scope: CoroutineScope,
    private val offline: OfflineWork = OfflineWork.None,
    private val nowMs: () -> Long = { System.currentTimeMillis() },
) {
    private val _state = MutableStateFlow(AppContextState())
    val state: StateFlow<AppContextState> = _state.asStateFlow()

    /** One account check at a time: a sign-in, a retry and a switch never interleave. */
    private val serial = Mutex()

    /** Memberships the school refused in this session, so a refused role is not chosen again. */
    private val refused = mutableSetOf<String>()

    private fun launchSerial(block: suspend () -> Unit) {
        scope.launch { serial.withLock { block() } }
    }

    fun bootstrap() = launchSerial { verify(showLoading = true) }

    fun onSignedIn() = launchSerial {
        refused.clear()
        verify(showLoading = true)
    }

    /** Tries the school again (the retry screen, the offline banner). */
    fun retry() = launchSerial { verify(showLoading = !_state.value.authenticated) }

    /** The app came to the foreground: re-checks when offline, and resumes sending queued marks. */
    fun onAppResumed() = launchSerial {
        val current = _state.value
        if (current.authenticated && (current.offline || current.connectionIssue != null)) {
            verify(showLoading = false)
        } else if (current.authenticated && !current.offline) {
            val me = current.me ?: return@launchSerial
            val sessionKey = current.sessionKey ?: return@launchSerial
            safely(Unit) { offline.onForeground(me.offlineAccountKey(sessionKey), me.memberships.ids()) }
        }
    }

    fun openChooser() {
        _state.update { it.copy(showChooser = true) }
    }

    fun switchContext(membershipId: String) = launchSerial {
        _state.update { it.copy(loading = true, errorTitle = null, showChooser = false) }
        store.saveActiveMembershipId(membershipId)
        val token = store.readToken()
        if (token.isNullOrBlank()) {
            _state.value = AppContextState(loading = false)
            return@launchSerial
        }
        loadContext(token, membershipId)
    }

    fun refreshActiveContext() {
        val currentId = _state.value.activeContext?.membershipId ?: return
        launchSerial {
            val token = store.readToken() ?: return@launchSerial
            loadContext(token, currentId)
        }
    }

    fun updatePreferences(language: String?, appearance: String?) = launchSerial {
        try {
            val updated = api.updatePreferences(PreferencesUpdate(language, appearance))
            _state.update { it.copy(me = updated, errorTitle = null) }
            store.readToken()?.let { token -> rememberIdentity(token) { it.copy(me = updated) } }
            refreshActiveContextLocked()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            when (val failure = requestFailureOf(e)) {
                RequestFailure.SignInExpired -> expire()
                is RequestFailure.Unreachable -> _state.update { it.copy(offline = true, connectionIssue = failure.issue) }
                is RequestFailure.Other -> _state.update { it.copy(errorTitle = failure.problem.title) }
                RequestFailure.Refused -> _state.update { it.copy(errorTitle = (e as? com.manbitna.api.ProblemException)?.problem?.title) }
            }
        }
    }

    /**
     * Signs out after sending what can be sent. If marks would still be lost, sets
     * [AppContextState.signOutPending] and waits for [confirmSignOut] or [cancelSignOut].
     */
    fun signOut(allDevices: Boolean) = launchSerial {
        _state.update { it.copy(signOutAllUnconfirmed = false) }
        val accountKey = currentAccountKey()
        if (accountKey != null) {
            val token = store.readToken()
            if (token != null && safely<Int?>(null) { offline.unsentMarks(accountKey) } != 0) {
                _state.update { it.copy(loading = true) }
                withTimeoutOrNull(SIGN_OUT_SEND_LIMIT_MS) {
                    safely(Unit) { offline.trySend(accountKey, _state.value.memberships.ids(), token) }
                }
                _state.update { it.copy(loading = false) }
            }
            val unsent = safely<Int?>(null) { offline.unsentMarks(accountKey) }
            if (unsent != 0) {
                _state.update { it.copy(signOutPending = PendingSignOut(allDevices, unsent, safely(0) { offline.differingMarks(accountKey) })) }
                return@launchSerial
            }
        }
        performSignOut(allDevices, accountKey)
    }

    /** The person accepted deleting the unsent marks: signs out and clears this account's offline work. */
    fun confirmSignOut() = launchSerial {
        val pending = _state.value.signOutPending ?: return@launchSerial
        _state.update { it.copy(signOutPending = null) }
        performSignOut(pending.allDevices, currentAccountKey())
    }

    fun cancelSignOut() {
        _state.update { it.copy(signOutPending = null) }
    }

    /** The person confirmed deleting the unsent marks of a role that ended. */
    fun discardUnsentForEndedRole(membershipId: String) = launchSerial {
        val accountKey = currentAccountKey() ?: return@launchSerial
        safely(Unit) { offline.discardMembership(accountKey, membershipId) }
        _state.update { s -> s.copy(unsentForEndedRoles = s.unsentForEndedRoles.filterNot { it.membershipId == membershipId }) }
    }

    /** Demo start-over or an ended demo copy: nothing cached on the phone is valid any more. */
    fun onDemoReset() = launchSerial {
        safely(Unit) { offline.purgeAll() }
        Obs.telemetry.clearScope()
        store.saveVerifiedIdentity(null)
        refused.clear()
        _state.update { it.copy(activeContext = null, offlineScope = null, sessionKey = null, unsentForEndedRoles = emptyList()) }
        verify(showLoading = true)
    }

    /** The signed-in account, also while offline or before `/me` answered (its verified copy). */
    private suspend fun currentAccountKey(): String? {
        val session = store.readToken()?.let(::tokenFingerprint) ?: return null
        val state = _state.value
        return state.me?.takeIf { state.sessionKey == session }?.offlineAccountKey(session)
            ?: VerifiedIdentity.decode(store.readVerifiedIdentity())?.takeIf { it.tokenFingerprint == session }?.accountKey
    }

    private suspend fun performSignOut(allDevices: Boolean, accountKey: String?) {
        try {
            if (allDevices) api.signOutAll() else api.signOut()
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            if (allDevices) {
                _state.update { it.copy(signOutAllUnconfirmed = true) }
                return
            }
            // This device can still forget its own credentials while offline.
        }
        if (accountKey != null) safely(Unit) { offline.onSignedOut(accountKey) }
        store.clear()
        refused.clear()
        Obs.telemetry.clearScope()
        _state.value = AppContextState(loading = false, authenticated = false)
    }

    private suspend fun verify(showLoading: Boolean) {
        if (showLoading) _state.update { it.copy(loading = true, errorTitle = null) }
        val token = store.readToken()
        if (token.isNullOrBlank()) {
            _state.value = AppContextState(loading = false, authenticated = false)
            return
        }
        val me = try {
            api.me()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            when (val failure = requestFailureOf(e)) {
                RequestFailure.SignInExpired -> expire()
                is RequestFailure.Unreachable -> goOffline(token, failure.issue)
                is RequestFailure.Other -> goOffline(token, ConnectionIssue.Server, failure.problem.title)
                RequestFailure.Refused -> {
                    store.saveVerifiedIdentity(null)
                    _state.value = AppContextState(
                        loading = false, authenticated = true, showChooser = true,
                        sessionKey = tokenFingerprint(token), errorTitle = (e as? com.manbitna.api.ProblemException)?.problem?.title,
                    )
                }
            }
            return
        }
        acceptMe(token, me)
    }

    private suspend fun acceptMe(token: String, me: Me) {
        val fingerprint = tokenFingerprint(token)
        val accountKey = me.offlineAccountKey(fingerprint)
        val held = me.memberships.ids()
        val ended = safely(emptyList()) { offline.onVerified(accountKey, held) }
        val legacy = safely(false) { offline.legacyRegisterData() }
        val previous = VerifiedIdentity.decode(store.readVerifiedIdentity())
        val keptContexts = previous?.takeIf { it.accountKey == accountKey }?.contexts.orEmpty().filterKeys { it in held }
        store.saveVerifiedIdentity(VerifiedIdentity(fingerprint, accountKey, me, keptContexts, nowMs()).encode())

        val savedId = store.readActiveMembershipId()
        val candidates = me.memberships.filterNot { it.membershipId in refused }
        val chosen = savedId?.takeIf { id -> candidates.any { it.membershipId == id } }
            ?: candidates.singleOrNull()?.membershipId
        val sameSession = _state.value.sessionKey == fingerprint
        _state.update {
            it.copy(
                authenticated = true,
                me = me,
                showChooser = chosen == null,
                offline = false,
                connectionIssue = null,
                sessionExpired = false,
                errorTitle = null,
                unsentForEndedRoles = ended,
                sessionKey = fingerprint,
                legacyRegisterData = legacy,
                // Never show another session's context under this one while the new one loads.
                activeContext = if (sameSession) it.activeContext?.takeIf { c -> c.membershipId in held } else null,
                offlineScope = if (sameSession) it.offlineScope?.takeIf { s -> s.membershipId in held && s.accountKey == accountKey } else null,
            )
        }
        if (chosen != null) {
            store.saveActiveMembershipId(chosen)
            loadContext(token, chosen)
        } else {
            store.saveActiveMembershipId(null)
            _state.update { it.copy(loading = false, activeContext = null, offlineScope = null) }
        }
    }

    private suspend fun loadContext(token: String, membershipId: String) {
        val context = try {
            api.context(membershipId)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            when (val failure = requestFailureOf(e)) {
                RequestFailure.SignInExpired -> expire()
                RequestFailure.Refused -> {
                    // Role ended or suspended: drop it and land on a remaining role (or the chooser,
                    // with the school's reason). A refusal is never a reason to retry the network.
                    refused += membershipId
                    store.saveActiveMembershipId(null)
                    _state.update { it.copy(activeContext = null, offlineScope = null) }
                    verify(showLoading = false)
                    val reason = (e as? com.manbitna.api.ProblemException)?.problem?.title
                    if (_state.value.activeContext == null) _state.update { it.copy(loading = false, errorTitle = reason) }
                }
                is RequestFailure.Unreachable -> goOffline(token, failure.issue, preferred = membershipId)
                is RequestFailure.Other -> _state.update { it.copy(loading = false, errorTitle = failure.problem.title) }
            }
            return
        }
        acceptContext(token, context)
    }

    private suspend fun acceptContext(token: String, context: MembershipContext) {
        val me = _state.value.me
        val identity = rememberIdentity(token) { it.copy(contexts = it.contexts + (context.membershipId to context)) }
        val accountKey = identity?.accountKey ?: me?.offlineAccountKey(tokenFingerprint(token))
        nameInReports(context, me)
        _state.update {
            it.copy(
                loading = false,
                activeContext = context,
                showChooser = false,
                errorTitle = null,
                offline = false,
                connectionIssue = null,
                sessionKey = tokenFingerprint(token),
                offlineScope = accountKey?.takeUnless { store.inSupport }?.let { key -> OfflineScope(key, context.school.schoolId, context.membershipId, context.role) },
            )
        }
    }

    private suspend fun refreshActiveContextLocked() {
        val currentId = _state.value.activeContext?.membershipId ?: return
        val token = store.readToken() ?: return
        loadContext(token, currentId)
    }

    /**
     * The school is unreachable. Keeps the current verified state, or restores the last verified
     * copy of this session; with neither, asks for a retry (never for sign-in).
     */
    private suspend fun goOffline(token: String, issue: ConnectionIssue, title: String? = null, preferred: String? = null) {
        val fingerprint = tokenFingerprint(token)
        val identity = VerifiedIdentity.decode(store.readVerifiedIdentity())?.takeIf { it.usableFor(token, nowMs()) }
        if (identity == null) {
            _state.value = AppContextState(loading = false, authenticated = false, connectionIssue = issue, errorTitle = title)
            return
        }
        val current = _state.value
        if (current.authenticated && current.sessionKey == fingerprint && current.me != null) {
            val cached = preferred?.let(identity.contexts::get)
            cached?.let { nameInReports(it, identity.me) }
            val cachedScope = cached?.takeUnless { store.inSupport }?.let(identity::scopeFor)
            _state.update {
                it.copy(
                    loading = false,
                    offline = true,
                    connectionIssue = issue,
                    errorTitle = title,
                    activeContext = cached ?: it.activeContext,
                    offlineScope = cachedScope ?: it.offlineScope,
                    showChooser = if (cached != null) false else it.showChooser,
                )
            }
            return
        }
        val savedId = preferred ?: store.readActiveMembershipId()
        val context = savedId?.let { identity.contexts[it] }
            ?: identity.contexts.values.singleOrNull()?.takeIf { identity.me.memberships.size == 1 }
        context?.let { nameInReports(it, identity.me) }
        _state.value = AppContextState(
            loading = false,
            authenticated = true,
            me = identity.me,
            activeContext = context,
            showChooser = context == null,
            errorTitle = title,
            offline = true,
            connectionIssue = issue,
            offlineScope = context?.takeUnless { store.inSupport }?.let(identity::scopeFor),
            sessionKey = fingerprint,
            legacyRegisterData = safely(false) { offline.legacyRegisterData() },
        )
    }

    /** 401: the sign-in ended. Unsent marks stay on the phone for the same account (004 R3). */
    private suspend fun expire() {
        store.clear()
        refused.clear()
        Obs.telemetry.clearScope()
        _state.value = AppContextState(loading = false, authenticated = false, sessionExpired = true)
    }

    private fun nameInReports(context: MembershipContext, me: Me?) {
        // Under a support session the account may be the member's: crash reports never carry it (053).
        val who = me?.takeUnless { store.inSupport }
        Obs.telemetry.setScope(context.school.schoolId, context.role, context.membershipId, who?.accountId, who?.email)
    }

    /** Updates the verified copy of this session; null when the stored copy is another session's. */
    private suspend fun rememberIdentity(token: String, change: (VerifiedIdentity) -> VerifiedIdentity): VerifiedIdentity? {
        val identity = VerifiedIdentity.decode(store.readVerifiedIdentity())
            ?.takeIf { it.tokenFingerprint == tokenFingerprint(token) }
            ?: return null
        val updated = change(identity).copy(verifiedAtMs = nowMs())
        store.saveVerifiedIdentity(updated.encode())
        return updated
    }

    /** The offline store is a helper: its failure must never break signing in or out. */
    private suspend fun <T> safely(fallback: T, block: suspend () -> T): T = try {
        block()
    } catch (e: CancellationException) {
        throw e
    } catch (_: Exception) {
        fallback
    }

    private companion object {
        /** Sign-out waits at most this long for queued marks to reach the school. */
        const val SIGN_OUT_SEND_LIMIT_MS = 15_000L
    }
}

private fun List<MembershipSummary>.ids(): Set<String> = mapTo(mutableSetOf()) { it.membershipId }
