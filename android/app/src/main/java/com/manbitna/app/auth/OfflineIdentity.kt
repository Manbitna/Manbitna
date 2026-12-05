package com.manbitna.app.auth

import com.manbitna.api.Me
import com.manbitna.api.MembershipContext
import com.manbitna.api.manbitnaJson
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import java.security.MessageDigest

/** How long cached rosters and the last verified sign-in stay usable without the school (004 R4). */
const val OFFLINE_RETENTION_MS: Long = 72L * 3600L * 1000L

/**
 * The owner of offline work on this phone (015 FR-031): one account, in one school, through one
 * membership and its role. Cached rosters, unsent marks and restored screens are kept and read
 * only under the same scope. [key] holds no token and no personal data, and is the same after an
 * offline restart and after the same account signs in again.
 */
data class OfflineScope(
    val accountKey: String,
    val schoolId: String,
    val membershipId: String,
    val role: String,
) {
    val key: String get() = "$accountKey/$schoolId/$membershipId/$role"
}

/** Older servers cannot prove who owns work across sign-ins; never guess from an email address. */
fun Me.offlineAccountKey(sessionFingerprint: String): String =
    accountId?.takeIf { it.isNotBlank() }?.let { "account:$it" } ?: "session:$sessionFingerprint"

/** Ties a verified copy to the sign-in session that fetched it, without storing the token twice. */
fun tokenFingerprint(token: String): String = digest("manbitna-session:$token")

private fun digest(value: String): String = MessageDigest.getInstance("SHA-256")
    .digest(value.toByteArray(Charsets.UTF_8))
    .joinToString("") { "%02x".format(it) }
    .take(32)

/**
 * The school's last answer about this phone's session (015 FR-030): the account and the contexts
 * it opened. Read only while the school cannot be reached, only for the same session, and only
 * for [OFFLINE_RETENTION_MS] after [verifiedAtMs]. It never grants anything the school refused.
 */
@Serializable
data class VerifiedIdentity(
    @SerialName("token") val tokenFingerprint: String,
    @SerialName("account") val accountKey: String,
    @SerialName("me") val me: Me,
    @SerialName("contexts") val contexts: Map<String, MembershipContext> = emptyMap(),
    @SerialName("verified_at_ms") val verifiedAtMs: Long,
) {
    val membershipIds: Set<String> get() = me.memberships.mapTo(mutableSetOf()) { it.membershipId }

    fun scopeFor(context: MembershipContext) =
        OfflineScope(accountKey, context.school.schoolId, context.membershipId, context.role)

    /** Usable offline: fetched with [token], and recent enough. */
    fun usableFor(token: String, nowMs: Long): Boolean =
        tokenFingerprint == tokenFingerprint(token) && nowMs - verifiedAtMs in 0..OFFLINE_RETENTION_MS

    fun encode(): String = manbitnaJson.encodeToString(serializer(), this)

    companion object {
        fun decode(json: String?): VerifiedIdentity? =
            json?.let { runCatching { manbitnaJson.decodeFromString(serializer(), it) }.getOrNull() }
    }
}
