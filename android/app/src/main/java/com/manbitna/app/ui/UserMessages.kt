package com.manbitna.app.ui

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.api.transportFailure
import com.manbitna.app.api.transportFailureOf

/** Why a request failed, in the terms a school user can act on (015 FR-039). */
enum class FailureKind {
    /** The phone has no connection to the school. Worth retrying. */
    Offline,

    /** The school did not answer in time. Worth retrying. */
    Timeout,

    /** Something other than the school's API answered, for example a Wi-Fi sign-in page. */
    Unrecognized,

    /** The sign-in itself ended. Signing in again is the recovery. */
    SessionEnded,

    /** The role may not open this. Retrying will not help. */
    Denied,

    /** The service failed. Retrying later may help. */
    Server,

    /** Anything else. */
    Other,
}

/** The HTTP status a failure carries, from either API client's problem type; null for transport errors. */
fun statusOf(error: Throwable): Int? = when (error) {
    is com.manbitna.api.ProblemException -> error.problem.status
    is com.manbitna.app.api.ProblemException -> error.problem.status
    else -> null
}

fun classifyFailure(error: Throwable): FailureKind {
    val status = statusOf(error)
    val transport = (error as? com.manbitna.app.api.ProblemException)?.problem?.transportFailure ?: transportFailureOf(error)
    return when {
        transport == TransportFailure.Offline -> FailureKind.Offline
        transport == TransportFailure.Timeout -> FailureKind.Timeout
        transport == TransportFailure.Unrecognized -> FailureKind.Unrecognized
        status == 401 -> FailureKind.SessionEnded
        status == 403 -> FailureKind.Denied
        status != null && status >= 500 -> FailureKind.Server
        else -> FailureKind.Other
    }
}

/**
 * The server's own localized sentence, only for a request it refused for a reason the person
 * can fix (4xx other than 401/403). Status codes, exception text and raw bodies are never shown.
 */
fun failureTitle(error: Throwable): String? {
    val status = statusOf(error) ?: return null
    if (status !in 400..499 || status == 401 || status == 403) return null
    val title = when (error) {
        is com.manbitna.api.ProblemException -> error.problem.title
        is com.manbitna.app.api.ProblemException -> error.problem.title
        else -> null
    }
    return title?.trim()?.takeIf { it.isNotEmpty() }
}

/** A message in the app language for any failure: the server's sentence or a translated one. */
@Composable
fun failureText(error: Throwable): String = failureTitle(error) ?: stringResource(failureRes(classifyFailure(error)))

/**
 * The words for an [ApiProblem] a view model kept: a no-answer transport failure reads as its own
 * translated sentence, the server's localized title is shown as sent, and a problem with neither
 * (a local check) falls back to a plain translated line. The technical code is never shown.
 */
@Composable
fun problemText(problem: com.manbitna.app.api.ApiProblem): String =
    com.manbitna.app.context.transportProblemText(problem)
        ?: problem.title.trim().ifEmpty { stringResource(R.string.android_school_work_unavailable) }

@StringRes
fun failureRes(kind: FailureKind): Int = when (kind) {
    FailureKind.Offline -> R.string.offline_issue_offline
    FailureKind.Timeout -> R.string.offline_issue_timeout
    FailureKind.Unrecognized -> R.string.offline_issue_unrecognized
    FailureKind.SessionEnded -> R.string.android_failure_session
    FailureKind.Denied -> R.string.android_failure_denied
    FailureKind.Server -> R.string.offline_issue_server
    FailureKind.Other -> R.string.android_school_work_unavailable
}
