package com.manbitna.app.attendance.sync

import android.content.Context
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.Data
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.OutOfQuotaPolicy
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import com.manbitna.app.api.ProblemException
import com.manbitna.app.auth.AndroidSessionStore
import com.manbitna.app.auth.OfflineScope
import kotlinx.coroutines.CancellationException
import java.time.LocalDate
import java.time.ZoneId
import java.util.concurrent.TimeUnit

/**
 * WorkManager background sync for queued register batches (004 US3 T108; R4): unique work per
 * owner and register, `CONNECTED` constraint, exponential back-off from 30 s (WorkManager caps it
 * at 5 h, not the 1 h of R4), expedited on submit.
 * It survives restarts; each run re-checks that the signed-in session is the marks' owner.
 */
class RegisterSyncWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        val target = targetOf(inputData) ?: return Result.failure()
        return when (OfflineRegisters.sendFromBackground(applicationContext, target)) {
            SyncDecision.Retry -> Result.retry()
            SyncDecision.Done -> Result.success()
        }
    }

    companion object {
        const val KEY_SESSION_ID = "session_id"
        const val KEY_ACCOUNT = "account_key"
        const val KEY_SCHOOL = "school_id"
        const val KEY_MEMBERSHIP = "membership_id"
        const val KEY_ROLE = "role"

        fun targetOf(data: Data): SyncTarget? {
            val sessionId = data.getString(KEY_SESSION_ID) ?: return null
            val account = data.getString(KEY_ACCOUNT) ?: return null
            val membership = data.getString(KEY_MEMBERSHIP) ?: return null
            val school = data.getString(KEY_SCHOOL).orEmpty()
            return SyncTarget(OfflineScope(account, school, membership, data.getString(KEY_ROLE).orEmpty()), sessionId)
        }

        fun inputOf(target: SyncTarget): Data = Data.Builder()
            .putString(KEY_SESSION_ID, target.sessionId)
            .putString(KEY_ACCOUNT, target.scope.accountKey)
            .putString(KEY_SCHOOL, target.scope.schoolId)
            .putString(KEY_MEMBERSHIP, target.scope.membershipId)
            .putString(KEY_ROLE, target.scope.role)
            .build()

        fun uniqueName(scope: OfflineScope, sessionId: String) = "register-sync-${scope.accountKey}-${scope.membershipId}-$sessionId"

        fun accountTag(accountKey: String) = "register-sync-account-$accountKey"

        const val TAG = "register-sync"
    }
}

/**
 * Prefetches the teacher's registers from today for the next days every 6 hours (004 R4), so a
 * register opened offline later has its roster. Runs only for the verified session's teacher roles.
 */
class PrefetchWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        val env = syncEnvironment(AndroidSessionStore(applicationContext)) ?: return Result.success()
        val store = OfflineRegisters.store(applicationContext)
        for (context in env.identity.contexts.values) {
            if (context.role != "teacher" || context.membershipId !in env.identity.membershipIds) continue
            val zone = runCatching { ZoneId.of(context.settings.timezone) }.getOrDefault(ZoneId.systemDefault())
            val today = LocalDate.now(zone)
            val api = OfflineRegisters.attendanceApi(context.membershipId, env.token)
            val engine = SyncEngine(store, api, env.identity.scopeFor(context))
            try {
                prefetchRegisters(engine, api, today.toString(), today.plusDays(PREFETCH_DAYS).toString())
            } catch (e: CancellationException) {
                throw e
            } catch (_: ProblemException) {
                // No connection or no access now: the next run (or opening the app) tries again.
            }
        }
        return Result.success()
    }

    companion object {
        const val UNIQUE_NAME = "register-prefetch"

        /** Today and the next days; covers the next two teaching days over a two-day weekend. */
        const val PREFETCH_DAYS = 4L
    }
}

/** Delay before the background send of draft marks; taps in the meantime join the same batch. */
private const val DRAFT_WAKE_DELAY_S = 10L

/**
 * [SyncScheduler] on WorkManager. Scheduling is best effort: if WorkManager is unavailable the
 * marks stay in the store and are sent by the next foreground send or sign-in.
 */
class WorkManagerSyncScheduler(private val context: Context) : SyncScheduler {
    private inline fun withWorkManager(block: WorkManager.() -> Unit) {
        runCatching { WorkManager.getInstance(context).block() }
    }

    override fun enqueue(scope: OfflineScope, sessionId: String, expedited: Boolean) {
        val target = SyncTarget(scope, sessionId)
        val builder = OneTimeWorkRequestBuilder<RegisterSyncWorker>()
            .setInputData(RegisterSyncWorker.inputOf(target))
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 30, TimeUnit.SECONDS)
            .addTag(RegisterSyncWorker.TAG)
            .addTag(RegisterSyncWorker.accountTag(scope.accountKey))
        // "Now" (submit, sign-in, foreground) replaces a send waiting out its back-off: the batch is
        // resent with the same id, so an interrupted send is harmless. A tap only makes sure a send
        // is pending: a short delay gathers the next taps into the same draft batch, and the job
        // survives the app being closed.
        if (expedited) {
            builder.setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
        } else {
            builder.setInitialDelay(DRAFT_WAKE_DELAY_S, TimeUnit.SECONDS)
        }
        withWorkManager {
            enqueueUniqueWork(
                RegisterSyncWorker.uniqueName(scope, sessionId),
                if (expedited) ExistingWorkPolicy.REPLACE else ExistingWorkPolicy.KEEP,
                builder.build(),
            )
        }
    }

    override fun schedulePrefetch() {
        val request = PeriodicWorkRequestBuilder<PrefetchWorker>(6, TimeUnit.HOURS)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .build()
        withWorkManager { enqueueUniquePeriodicWork(PrefetchWorker.UNIQUE_NAME, ExistingPeriodicWorkPolicy.KEEP, request) }
    }

    override fun cancelAccount(accountKey: String) = withWorkManager {
        cancelAllWorkByTag(RegisterSyncWorker.accountTag(accountKey))
        cancelUniqueWork(PrefetchWorker.UNIQUE_NAME)
    }

    override fun cancelAll() = withWorkManager {
        cancelAllWorkByTag(RegisterSyncWorker.TAG)
        cancelUniqueWork(PrefetchWorker.UNIQUE_NAME)
    }
}
