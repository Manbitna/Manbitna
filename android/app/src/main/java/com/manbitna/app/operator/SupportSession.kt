package com.manbitna.app.operator

import com.manbitna.app.auth.SessionStore
import com.manbitna.app.context.OfflineWork
import com.manbitna.app.context.UnsentWork
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.map

private data class Bound(val token: String, val membershipId: String)

/** In the process, not the activity: a language change recreates the activity, not the session. */
private val bound = MutableStateFlow<Bound?>(null)
private var boundIdentity: String? = null

/**
 * The session store of the app (053 T029). An operator's session inside a school lives in memory
 * only: it takes the place of the operator's own while it lasts, nothing of the school is written
 * to the phone, and closing the app drops it.
 */
class SupportSessionStore(private val device: SessionStore) : SessionStore by device {
    override val inSupport: Boolean get() = bound.value != null
    val active: Flow<Boolean> = bound.map { it != null }

    override val tokenFlow: Flow<String?> = combine(device.tokenFlow, bound) { own, support -> support?.token ?: own }
    override val activeMembershipIdFlow: Flow<String?> =
        combine(device.activeMembershipIdFlow, bound) { own, support -> support?.membershipId ?: own }

    override suspend fun readToken(): String? = bound.value?.token ?: device.readToken()
    override suspend fun readActiveMembershipId(): String? = bound.value?.membershipId ?: device.readActiveMembershipId()

    override suspend fun saveActiveMembershipId(membershipId: String?) {
        if (!inSupport) device.saveActiveMembershipId(membershipId)
    }

    override suspend fun readVerifiedIdentity(): String? = if (inSupport) boundIdentity else device.readVerifiedIdentity()

    override suspend fun saveVerifiedIdentity(json: String?) {
        if (inSupport) boundIdentity = json else device.saveVerifiedIdentity(json)
    }

    fun enter(token: String, membershipId: String) {
        boundIdentity = null
        bound.value = Bound(token, membershipId)
    }

    /** Back to the operator's own session; false when there was no support session. */
    fun leave(): Boolean {
        if (!inSupport) return false
        boundIdentity = null
        bound.value = null
        return true
    }

    /** A sign-out or a 401 under support ends that session alone. */
    override suspend fun clear() {
        if (!leave()) device.clear()
    }
}

/** Under a support session the phone caches no register and queues no mark. */
class SupportOfflineWork(private val device: OfflineWork, private val store: SessionStore) : OfflineWork by device {
    override suspend fun onVerified(accountKey: String, membershipIds: Set<String>): List<UnsentWork> =
        if (store.inSupport) emptyList() else device.onVerified(accountKey, membershipIds)

    override suspend fun onForeground(accountKey: String, membershipIds: Set<String>) {
        if (!store.inSupport) device.onForeground(accountKey, membershipIds)
    }

    override suspend fun unsentMarks(accountKey: String): Int = if (store.inSupport) 0 else device.unsentMarks(accountKey)
    override suspend fun differingMarks(accountKey: String): Int = if (store.inSupport) 0 else device.differingMarks(accountKey)

    override suspend fun trySend(accountKey: String, membershipIds: Set<String>, token: String) {
        if (!store.inSupport) device.trySend(accountKey, membershipIds, token)
    }

    override suspend fun onSignedOut(accountKey: String) {
        if (!store.inSupport) device.onSignedOut(accountKey)
    }

    override suspend fun legacyRegisterData(): Boolean = !store.inSupport && device.legacyRegisterData()
}
