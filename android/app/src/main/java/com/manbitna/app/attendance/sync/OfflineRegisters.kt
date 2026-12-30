package com.manbitna.app.attendance.sync

import android.content.Context
import com.manbitna.app.BuildConfig
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.HttpBehaviourNotesApi
import com.manbitna.app.api.HttpAttendanceApi
import com.manbitna.app.api.MyRegisterItemDto
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.isRetryable
import com.manbitna.app.api.schoolApiRoot
import com.manbitna.app.attendance.RegisterViewModel
import com.manbitna.app.attendance.local.RegisterStorage
import com.manbitna.app.auth.AndroidSessionStore
import com.manbitna.app.auth.OfflineScope
import com.manbitna.app.auth.SessionStore
import com.manbitna.app.auth.VerifiedIdentity
import com.manbitna.app.auth.tokenFingerprint
import com.manbitna.app.context.OfflineWork
import com.manbitna.app.context.UnsentWork
import kotlinx.coroutines.CoroutineScope

/** Schedules sending a register's queued batches in the background (004 R4). */
interface SyncScheduler {
    fun enqueue(scope: OfflineScope, sessionId: String, expedited: Boolean = false)
    fun schedulePrefetch() = Unit
    fun cancelAccount(accountKey: String) = Unit
    fun cancelAll() = Unit

    object None : SyncScheduler {
        override fun enqueue(scope: OfflineScope, sessionId: String, expedited: Boolean) = Unit
    }
}

/** What a background send may use: the current session and the school's verified answer for it. */
data class SyncEnvironment(val token: String, val identity: VerifiedIdentity)

/** One register's queued batches to send, as the background job receives it. */
data class SyncTarget(val scope: OfflineScope, val sessionId: String)

/** Whether the background job should run again later. */
enum class SyncDecision { Done, Retry }

/**
 * Sends a register's queued marks from the background, only as their owner (015 FR-031): the
 * session signed in now must be the one the school verified, for the same account, still holding
 * the membership. Otherwise nothing is sent: another person's session never carries these marks,
 * and an ended role's marks wait for their owner's decision.
 */
suspend fun sendQueuedAsOwner(
    environment: SyncEnvironment?,
    target: SyncTarget,
    engineFor: (OfflineScope, String) -> SyncEngine,
): SyncDecision {
    val env = environment ?: return SyncDecision.Done
    if (env.identity.tokenFingerprint != tokenFingerprint(env.token)) return SyncDecision.Done
    if (env.identity.accountKey != target.scope.accountKey) return SyncDecision.Done
    if (target.scope.membershipId !in env.identity.membershipIds) return SyncDecision.Done
    val outcome = engineFor(target.scope, env.token).flush(target.sessionId)
    return if (outcome.retryable) SyncDecision.Retry else SyncDecision.Done
}

/** Reads the current session and its verified identity; null when signed out or unverified. */
suspend fun syncEnvironment(store: SessionStore): SyncEnvironment? {
    val token = store.readToken()?.takeIf { it.isNotBlank() } ?: return null
    val identity = VerifiedIdentity.decode(store.readVerifiedIdentity()) ?: return null
    if (identity.tokenFingerprint != tokenFingerprint(token)) return null
    return SyncEnvironment(token, identity)
}

/**
 * Wiring of the offline register store for the app (015 T003): the Room store, the WorkManager
 * scheduler, the account lifecycle hooks for [com.manbitna.app.context.ContextViewModel] and the
 * register view model.
 */
object OfflineRegisters {
    fun store(context: Context): LocalRegisterStore = RoomRegisterStore(RegisterStorage.database(context.applicationContext))

    fun scheduler(context: Context): SyncScheduler = WorkManagerSyncScheduler(context.applicationContext)

    /** The lifecycle hooks: pass to `ContextViewModel(api, store, scope, offline = …)`. */
    fun work(context: Context): OfflineWork = RoomOfflineWork(context.applicationContext)

    /** A register view model whose marks live in the store under [scope]; without a scope, online only. */
    fun registerViewModel(
        context: Context,
        api: AttendanceApi,
        scope: OfflineScope?,
        deliveryScope: CoroutineScope? = null,
        onSignInExpired: () -> Unit = {},
        // 040 behaviour notes: the client that sends the register's queued notes.
        behaviour: BehaviourNotesApi? = null,
    ): RegisterViewModel =
        RegisterViewModel(
            api = api,
            syncEngine = scope?.let { SyncEngine(store(context), api, it, notesApi = behaviour) },
            scheduler = scope?.let { scheduler(context) } ?: SyncScheduler.None,
            onSignInExpired = onSignInExpired,
            deliveryScope = deliveryScope,
        )

    /** The 004 client of [membershipId] with [token], as the background job builds it. */
    internal fun attendanceApi(membershipId: String, token: String): AttendanceApi =
        HttpAttendanceApi(schoolApiRoot(BuildConfig.API_BASE_URL), membershipId, token)

    // 040 behaviour notes: the 040 client of [membershipId] with [token], as the background job builds it.
    internal fun behaviourApi(membershipId: String, token: String): BehaviourNotesApi =
        HttpBehaviourNotesApi(BuildConfig.API_BASE_URL, membershipId, token)

    /** Background send of one register (the WorkManager job). */
    internal suspend fun sendFromBackground(context: Context, target: SyncTarget): SyncDecision {
        val app = context.applicationContext
        val store = store(app)
        return sendQueuedAsOwner(syncEnvironment(AndroidSessionStore(app)), target) { scope, token ->
            SyncEngine(store, attendanceApi(scope.membershipId, token), scope, notesApi = behaviourApi(scope.membershipId, token)) // 040 behaviour notes
        }
    }
}

/** [OfflineWork] over the Room store and WorkManager. */
internal class RoomOfflineWork(private val context: Context) : OfflineWork {
    private val store by lazy { OfflineRegisters.store(context) }
    private val housekeeping by lazy { OfflineHousekeeping(store) }
    private val scheduler by lazy { OfflineRegisters.scheduler(context) }

    override suspend fun onVerified(accountKey: String, membershipIds: Set<String>): List<UnsentWork> {
        val verified = housekeeping.onVerified(accountKey, membershipIds)
        schedule(accountKey, verified.toSend)
        scheduler.schedulePrefetch()
        return verified.endedRoles
    }

    override suspend fun onForeground(accountKey: String, membershipIds: Set<String>) {
        schedule(accountKey, housekeeping.queued(accountKey, membershipIds))
    }

    override suspend fun unsentMarks(accountKey: String): Int = housekeeping.unsentMarks(accountKey)

    override suspend fun differingMarks(accountKey: String): Int = housekeeping.differingMarks(accountKey)

    override suspend fun trySend(accountKey: String, membershipIds: Set<String>, token: String) {
        for ((membershipId, sessionId) in housekeeping.queued(accountKey, membershipIds)) {
            val scope = scopeOf(accountKey, membershipId, sessionId) ?: continue
            SyncEngine(
                store, OfflineRegisters.attendanceApi(membershipId, token), scope,
                notesApi = OfflineRegisters.behaviourApi(membershipId, token), // 040 behaviour notes
            ).flush(sessionId)
        }
    }

    override suspend fun onSignedOut(accountKey: String) {
        scheduler.cancelAccount(accountKey)
        housekeeping.deleteAccount(accountKey)
    }

    override suspend fun discardMembership(accountKey: String, membershipId: String) =
        housekeeping.deleteMembership(accountKey, membershipId)

    override suspend fun purgeAll() {
        scheduler.cancelAll()
        store.deleteAll()
    }

    override suspend fun legacyRegisterData(): Boolean = housekeeping.hasLegacyUnsent()

    /**
     * The app is in the foreground with a verified owner: send now (004 R4), replacing any send
     * that is waiting out a long back-off.
     */
    private suspend fun schedule(accountKey: String, sessions: List<Pair<String, String>>) {
        for ((membershipId, sessionId) in sessions) {
            scopeOf(accountKey, membershipId, sessionId)?.let { scheduler.enqueue(it, sessionId, expedited = true) }
        }
    }

    /** The owner scope of a register's waiting work (its school comes from the stored rows). */
    private suspend fun scopeOf(accountKey: String, membershipId: String, sessionId: String): OfflineScope? {
        fun matches(a: String, m: String, s: String) = a == accountKey && m == membershipId && s == sessionId
        val schoolId = store.allBatches().firstOrNull { matches(it.accountKey, it.membershipId, it.sessionId) }?.schoolId
            ?: store.allMarks().firstOrNull { matches(it.accountKey, it.membershipId, it.sessionId) }?.schoolId
            ?: store.allNotes().firstOrNull { matches(it.accountKey, it.membershipId, it.sessionId) }?.schoolId // 040 behaviour notes
            ?: return null
        return OfflineScope(accountKey, schoolId, membershipId, role = "")
    }
}

/** A prefetched roster younger than this is not fetched again. */
private const val PREFETCH_FRESH_MS = 15L * 60L * 1000L

/** At most this many rosters are fetched per prefetch (each is one request). */
private const val PREFETCH_LIMIT = 8

/**
 * Lists the owner's registers in `[from, to)` and caches each open one's roster (004 R4), so it
 * can be opened later without a connection. Returns the list.
 */
suspend fun prefetchRegisters(
    engine: SyncEngine,
    api: AttendanceApi,
    from: String,
    to: String,
    nowMs: Long = System.currentTimeMillis(),
): List<MyRegisterItemDto> {
    val items = api.listMyRegisters(from, to)
    engine.cacheList(items)
    prefetchRosters(engine, api, items, nowMs)
    return items
}

/**
 * Caches the rosters of the open registers among [items] that were not fetched in the last
 * minutes. Stops at the first failure to reach the school; a refused roster is forgotten.
 */
suspend fun prefetchRosters(engine: SyncEngine, api: AttendanceApi, items: List<MyRegisterItemDto>, nowMs: Long) {
    // A substitute's roster is never kept for offline use (cover can end at any time).
    for (item in items.filter { it.canWrite && !it.cover && it.status != "submitted" }.take(PREFETCH_LIMIT)) {
        val cachedAt = engine.cachedAtMs(item.session.id)
        if (cachedAt != null && nowMs - cachedAt < PREFETCH_FRESH_MS) continue
        try {
            engine.cacheView(api.getRegister(item.session.id))
        } catch (e: ProblemException) {
            if (e.problem.isRetryable) return
            if (e.problem.status in setOf(403, 404, 410)) engine.refused(item.session.id, e.problem.code)
        }
    }
}
