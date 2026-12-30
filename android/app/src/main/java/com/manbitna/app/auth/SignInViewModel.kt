package com.manbitna.app.auth

import android.net.Uri
import android.os.Build
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.MembershipSummary
import com.manbitna.api.ProblemException
import com.manbitna.app.ui.FailureKind
import com.manbitna.app.ui.classifyFailure
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

enum class SignInStep { Email, Code, Invitation }

data class SignInUiState(
    val step: SignInStep = SignInStep.Email,
    val email: String = "",
    val code: String = "",
    val invitationToken: String? = null,
    val resendAfterSeconds: Int? = null,
    val loading: Boolean = false,
    /** The school's own localized sentence for a refusal; never exception text. */
    val errorTitle: String? = null,
    /** Why a request failed when the school sent no sentence (no connection, no answer, an unreadable answer). 015 FR-039. */
    val failure: FailureKind? = null,
    val errorCode: String? = null,
    val attemptsLeft: Int? = null,
    val fieldErrors: Map<String, String> = emptyMap(),
    /** The address cannot be one: said under the field, and nothing was sent (001 FR-028). */
    val emailInvalid: Boolean = false,
    /** A code was asked for again: the neutral sentence about the newest code shows. */
    val resent: Boolean = false,
    val signedInMemberships: List<MembershipSummary>? = null,
)

/** The shape of an address in Latin letters: one `@`, something before it, a dot inside the domain (001 FR-028). */
internal fun plausibleEmail(email: String): Boolean {
    val domain = email.substringAfter('@', "")
    return email.length <= 254 && email.all { it in '!'..'~' } && email.count { it == '@' } == 1 &&
        !email.startsWith('@') && '.' in domain && !domain.startsWith('.') && !domain.endsWith('.')
}

/** Converts Arabic-Indic (٠-٩) and Eastern Arabic (۰-۹) digits to ASCII 0-9 (contracts/openapi.yaml CodeVerify). */
fun normaliseDigits(input: String): String = buildString(input.length) {
    for (ch in input) {
        when (ch) {
            in '\u0660'..'\u0669' -> append('0' + (ch - '\u0660'))
            in '\u06F0'..'\u06F9' -> append('0' + (ch - '\u06F0'))
            else -> if (ch.isDigit()) append(ch)
        }
    }
}

/** Extracts the raw invitation token from an App Link (`https://manbitna.com/i/{token}`). */
fun extractInvitationToken(uriString: String?): String? {
    if (uriString.isNullOrBlank()) return null
    val marker = "/i/"
    val idx = uriString.indexOf(marker)
    if (idx < 0) return null
    val tail = uriString.substring(idx + marker.length)
        .substringBefore('?')
        .substringBefore('#')
        .trimEnd('/')
    return tail.takeIf { it.isNotEmpty() && '/' !in it }
}

fun extractInvitationToken(uri: Uri?): String? = extractInvitationToken(uri?.toString())

/**
 * View-model for email-code sign-in and invitation App Links (feature 001 T039, T049).
 * All validation and rate-limiting rules live on the server; errors come straight from RFC 9457 Problem.
 */
class SignInViewModel(
    private val api: ManbitnaApi,
    private val store: SessionStore,
    private val scope: CoroutineScope,
    private val deviceLabel: String = defaultDeviceLabel(),
) {
    private val _state = MutableStateFlow(SignInUiState())
    val state: StateFlow<SignInUiState> = _state.asStateFlow()

    fun setEmail(value: String) {
        _state.update { it.copy(email = value, errorTitle = null, failure = null, fieldErrors = emptyMap(), emailInvalid = false) }
    }

    fun setCode(value: String) {
        _state.update { it.copy(code = value, errorTitle = null, failure = null, fieldErrors = emptyMap()) }
    }

    fun openInvitationLink(token: String) {
        _state.update {
            it.copy(
                step = SignInStep.Invitation,
                invitationToken = token,
                signedInMemberships = null,
                errorTitle = null,
                failure = null,
                errorCode = null,
                fieldErrors = emptyMap(),
            )
        }
    }

    fun backToEmail() {
        _state.update {
            it.copy(
                step = SignInStep.Email,
                code = "",
                invitationToken = null,
                errorTitle = null,
                failure = null,
                errorCode = null,
                attemptsLeft = null,
                fieldErrors = emptyMap(),
            )
        }
    }

    fun requestCode() {
        val email = _state.value.email.trim()
        if (!plausibleEmail(email)) {
            _state.update { it.copy(emailInvalid = true, errorTitle = null, failure = null, fieldErrors = emptyMap()) }
            return
        }
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null, failure = null, errorCode = null, fieldErrors = emptyMap()) }
            runCatching { api.requestCode(email) }
                .onSuccess { reply ->
                    _state.update {
                        it.copy(
                            loading = false,
                            resent = it.step == SignInStep.Code,
                            step = SignInStep.Code,
                            resendAfterSeconds = reply.resendAfterSeconds,
                        )
                    }
                }
                .onFailure(::handleError)
        }
    }

    fun verifyCode() {
        val email = _state.value.email.trim()
        val normalised = normaliseDigits(_state.value.code)
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null, failure = null, errorCode = null, fieldErrors = emptyMap()) }
            runCatching { api.verifyCode(email, normalised, deviceLabel) }
                .onSuccess { session ->
                    store.saveToken(session.token)
                    if (session.memberships.size == 1) {
                        store.saveActiveMembershipId(session.memberships.first().membershipId)
                    } else {
                        store.saveActiveMembershipId(null)
                    }
                    _state.update {
                        it.copy(loading = false, signedInMemberships = session.memberships)
                    }
                }
                .onFailure(::handleError)
        }
    }

    fun acceptInvitation() {
        val token = _state.value.invitationToken ?: return
        scope.launch {
            _state.update { it.copy(loading = true, errorTitle = null, failure = null, errorCode = null, fieldErrors = emptyMap()) }
            runCatching { api.acceptInvitation(token, deviceLabel) }
                .onSuccess { session ->
                    store.saveToken(session.token)
                    store.saveActiveMembershipId(session.invitedMembershipId ?: session.memberships.singleOrNull()?.membershipId)
                    _state.update {
                        it.copy(loading = false, invitationToken = null, signedInMemberships = session.memberships)
                    }
                }
                .onFailure(::handleError)
        }
    }

    private fun handleError(err: Throwable) {
        val problem = (err as? ProblemException)?.problem
        _state.update {
            it.copy(
                loading = false,
                // Only the school's own sentence is shown as written; exception text never reaches the screen.
                errorTitle = problem?.title?.takeIf { title -> title.isNotBlank() },
                failure = if (problem?.title.isNullOrBlank()) classifyFailure(err) else null,
                errorCode = problem?.code,
                attemptsLeft = problem?.attemptsLeft,
                fieldErrors = problem?.errors ?: emptyMap(),
            )
        }
    }

    companion object {
        fun defaultDeviceLabel(): String {
            val label = runCatching { "${Build.MANUFACTURER} ${Build.MODEL}".trim() }.getOrDefault("")
            return label.ifBlank { "Android" }.take(80)
        }
    }
}
