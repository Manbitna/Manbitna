package com.manbitna.app.checkin

import android.content.Context
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.CheckInResultDto
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.isRetryable
import com.manbitna.app.attendance.sync.OfflineRegisters
import com.manbitna.app.attendance.sync.syncEnvironment
import com.manbitna.app.auth.AndroidSessionStore
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.TimeUnit

/** One scan waiting to reach the school. `scanId` makes a resend answer the same. */
data class PendingScan(val scanId: String, val membershipId: String, val code: String, val scannedAt: String)

interface ScanStore {
    fun pending(): List<PendingScan>
    fun add(scan: PendingScan)
    fun remove(scanId: String)

    /** What the last scan sent in the background did, to tell the student when they come back. */
    fun saveAnswer(membershipId: String, outcome: String?)
    fun answer(membershipId: String): String?

    /** The clock offset survives a restart, for a scan made offline. */
    var offsetMs: Long
}

private val LOCK = Any()

class PrefsScanStore(context: Context) : ScanStore {
    private val prefs = context.applicationContext.getSharedPreferences("check_in", Context.MODE_PRIVATE)

    override fun pending(): List<PendingScan> {
        val array = JSONArray(prefs.getString("pending", "[]"))
        return List(array.length()) { i ->
            array.getJSONObject(i).let { PendingScan(it.getString("id"), it.getString("m"), it.getString("code"), it.getString("at")) }
        }
    }

    private fun write(scans: List<PendingScan>) {
        val array = JSONArray()
        scans.forEach { array.put(JSONObject().put("id", it.scanId).put("m", it.membershipId).put("code", it.code).put("at", it.scannedAt)) }
        // commit: a scan must survive the app being closed right after.
        prefs.edit().putString("pending", array.toString()).commit()
    }

    // The screen and the worker each have their own store: the lock is shared by all of them.
    override fun add(scan: PendingScan) = synchronized(LOCK) { write(pending() + scan) }
    override fun remove(scanId: String) = synchronized(LOCK) { write(pending().filterNot { it.scanId == scanId }) }

    override fun saveAnswer(membershipId: String, outcome: String?) {
        prefs.edit().putString("answer-$membershipId", outcome).apply()
    }

    override fun answer(membershipId: String): String? = prefs.getString("answer-$membershipId", null)

    override var offsetMs: Long
        get() = prefs.getLong("offset", 0)
        set(value) = prefs.edit().putLong("offset", value).apply()
}

sealed interface Sent {
    data class Answered(val result: CheckInResultDto) : Sent
    data object Kept : Sent
    data class Refused(val problem: ProblemException) : Sent
}

/** Sends one stored scan. It stays stored only when the school could not be reached. */
suspend fun sendScan(store: ScanStore, api: AttendanceApi, scan: PendingScan): Sent {
    val result = try {
        api.checkIn(scan.scanId, scan.code, scan.scannedAt)
    } catch (e: ProblemException) {
        // An expired sign-in keeps the scan too: it is sent after signing in again.
        if (e.problem.isRetryable || e.problem.status == 401) return Sent.Kept
        store.remove(scan.scanId)
        return Sent.Refused(e)
    }
    store.remove(scan.scanId)
    return Sent.Answered(result)
}

/** Sends the queued scans of the signed-in account when a connection returns. */
class CheckInWorker(appContext: Context, params: WorkerParameters) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        val env = syncEnvironment(AndroidSessionStore(applicationContext)) ?: return Result.success()
        val store = PrefsScanStore(applicationContext)
        var kept = false
        for (scan in store.pending().filter { it.membershipId in env.identity.membershipIds }) {
            when (val sent = sendScan(store, OfflineRegisters.attendanceApi(scan.membershipId, env.token), scan)) {
                is Sent.Answered -> store.saveAnswer(scan.membershipId, sent.result.outcome)
                Sent.Kept -> kept = true
                is Sent.Refused -> Unit
            }
        }
        return if (kept) Result.retry() else Result.success()
    }

    companion object {
        fun schedule(context: Context) {
            val request = OneTimeWorkRequestBuilder<CheckInWorker>()
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 30, TimeUnit.SECONDS)
                .build()
            // Best effort: without WorkManager the scan stays stored and the next scan screen sends it.
            runCatching { WorkManager.getInstance(context).enqueueUniqueWork("check-in", ExistingWorkPolicy.REPLACE, request) }
        }
    }
}
