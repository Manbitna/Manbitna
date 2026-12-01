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
import java.util.concurrent.TimeUnit

/**
 * WorkManager background sync for queued register batches (feature 004 US3 T108; research R4):
 * unique work per session, `CONNECTED` constraint, exponential backoff 30 s to 1 h, expedited on submit.
 */
class RegisterSyncWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        val sessionId = inputData.getString(KEY_SESSION_ID) ?: return Result.failure()
        val engine = engineProvider?.invoke(applicationContext) ?: return Result.success()
        val outcome = engine.flush(sessionId)
        return when (outcome.indicator) {
            SyncIndicatorState.SENT, SyncIndicatorState.FAILED,
            SyncIndicatorState.NEEDS_SIGN_IN, SyncIndicatorState.NEEDS_DISCARD_CONFIRM -> Result.success()
            else -> Result.retry()
        }
    }

    companion object {
        const val KEY_SESSION_ID = "session_id"
        @Volatile
        var engineProvider: ((Context) -> SyncEngine)? = null

        fun enqueue(context: Context, sessionId: String, expedited: Boolean = false) {
            val builder = OneTimeWorkRequestBuilder<RegisterSyncWorker>()
                .setInputData(Data.Builder().putString(KEY_SESSION_ID, sessionId).build())
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 30, TimeUnit.SECONDS)
            if (expedited) {
                builder.setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
            }
            WorkManager.getInstance(context).enqueueUniqueWork(
                "register-sync-$sessionId",
                ExistingWorkPolicy.APPEND_OR_REPLACE,
                builder.build(),
            )
        }
    }
}

/**
 * Prefetches today's and the next two teaching days' registers every 6 hours (feature 004 US3 T108; research R4).
 */
class PrefetchWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        prefetchAction?.invoke(applicationContext)
        return Result.success()
    }

    companion object {
        @Volatile
        var prefetchAction: (suspend (Context) -> Unit)? = null

        fun schedulePeriodic(context: Context) {
            val req = PeriodicWorkRequestBuilder<PrefetchWorker>(6, TimeUnit.HOURS)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .build()
            WorkManager.getInstance(context).enqueueUniquePeriodicWork(
                "register-prefetch",
                ExistingPeriodicWorkPolicy.KEEP,
                req,
            )
        }
    }
}
