package com.manbitna.app.context

import com.manbitna.api.Problem
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.api.transportFailureOf

/** Why the school could not be reached (015 FR-030). Never a reason to ask for sign-in. */
enum class ConnectionIssue {
    /** No network, or the connection dropped. */
    Offline,

    /** The school did not answer in time. */
    Timeout,

    /** The school's service answered with a server failure (5xx), rate limit or timeout status. */
    Server,

    /** Something answered that is not the school's API (a Wi-Fi sign-in page, a cut-off body). */
    Unrecognized,
}

/** Unsent marks for one register, summarised without pupil names. */
data class UnsentWork(
    val membershipId: String,
    val sessionId: String,
    val groupLabel: String,
    val sessionDate: String,
    val marks: Int,
)

/** A null count means that storage could not confirm whether work would be lost. */
data class PendingSignOut(
    val allDevices: Boolean,
    val unsentMarks: Int?,
    /** Of those, how many differ from a register already sent and can no longer be sent (004 FR-030). */
    val differingMarks: Int = 0,
)

/**
 * The offline register store as the account lifecycle sees it (015 FR-031): what happens to the
 * phone's cached rosters and unsent marks when the school verifies who is signed in, when they
 * sign out, and when a role ends. [None] keeps everything off (JVM tests, previews).
 */
interface OfflineWork {
    /**
     * The school verified [accountKey] holding [membershipIds] in the current session: hides other
     * accounts' cached rosters, drops cached rosters of ended roles, re-queues marks held back by
     * an expired sign-in, and schedules sending. Returns the unsent marks of roles that ended.
     */
    suspend fun onVerified(accountKey: String, membershipIds: Set<String>): List<UnsentWork>

    /** The app is in the foreground with a verified session: send what is queued (004 R4). */
    suspend fun onForeground(accountKey: String, membershipIds: Set<String>)

    /** Marks of the account that have not reached the school (any role). */
    suspend fun unsentMarks(accountKey: String): Int

    /** Of those, marks that differ from a register already sent: nothing can send them any more (004 FR-030). */
    suspend fun differingMarks(accountKey: String): Int = 0

    /** Tries once to send the account's queued marks with [token] (before signing out). */
    suspend fun trySend(accountKey: String, membershipIds: Set<String>, token: String)

    /** Explicit sign-out: deletes everything the account kept on this phone. */
    suspend fun onSignedOut(accountKey: String)

    /** The person confirmed deleting the unsent marks of an ended role. */
    suspend fun discardMembership(accountKey: String, membershipId: String)

    /** Demo start-over: the demo school was reset, so no owned work on the phone is valid any more. */
    suspend fun purgeAll()

    /**
     * Whether register data from the app's previous storage version is quarantined on the phone
     * (015 FR-031): it has no verified owner, so it is never shown or sent; only its existence is told.
     */
    suspend fun legacyRegisterData(): Boolean = false

    object None : OfflineWork {
        override suspend fun onVerified(accountKey: String, membershipIds: Set<String>) = emptyList<UnsentWork>()
        override suspend fun onForeground(accountKey: String, membershipIds: Set<String>) = Unit
        override suspend fun unsentMarks(accountKey: String) = 0
        override suspend fun trySend(accountKey: String, membershipIds: Set<String>, token: String) = Unit
        override suspend fun onSignedOut(accountKey: String) = Unit
        override suspend fun discardMembership(accountKey: String, membershipId: String) = Unit
        override suspend fun purgeAll() = Unit
    }
}

/** How a failed `/me` or context request reads for the account lifecycle. */
internal sealed interface RequestFailure {
    /** 401: the sign-in ended; ask the person to sign in again. */
    data object SignInExpired : RequestFailure

    /** 403: the role or school refused; another role may still work. */
    data object Refused : RequestFailure

    /** The school could not be reached or answered with a temporary failure. */
    data class Unreachable(val issue: ConnectionIssue) : RequestFailure

    /** Any other answer from the school, with its localised title. */
    data class Other(val problem: Problem) : RequestFailure
}

internal fun requestFailureOf(error: Throwable): RequestFailure {
    val problem = (error as? com.manbitna.api.ProblemException)?.problem
    if (problem != null) {
        return when {
            problem.status == 401 -> RequestFailure.SignInExpired
            problem.status == 403 -> RequestFailure.Refused
            problem.status == 408 || problem.status == 429 || problem.status >= 500 ->
                RequestFailure.Unreachable(ConnectionIssue.Server)
            else -> RequestFailure.Other(problem)
        }
    }
    return when (transportFailureOf(error)) {
        TransportFailure.Offline -> RequestFailure.Unreachable(ConnectionIssue.Offline)
        TransportFailure.Timeout -> RequestFailure.Unreachable(ConnectionIssue.Timeout)
        // Not a server answer and not a known transport failure: still not a reason to sign in.
        TransportFailure.Unrecognized, null -> RequestFailure.Unreachable(ConnectionIssue.Unrecognized)
    }
}
