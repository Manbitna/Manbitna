package com.manbitna.app.home

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.staticCompositionLocalOf
import com.manbitna.api.DataRevision
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first

/**
 * What each screen loaded, kept by route for one signed-in school shell (028 FR-036). The shell composes only the
 * page on top, so a plain `remember` dies on every navigation; values kept here outlive Back and tab switches and
 * go with the shell (sign-in, school, membership and role, FR-022). The server still checks every read.
 */
internal class KeptScreens(private val capacity: Int = 24) {
    private class Slot(val inputs: List<Any?>, val value: Any?)

    // Access order: the least recently shown route is dropped first once more than [capacity] are kept.
    private val routes = LinkedHashMap<Any, MutableMap<String, Slot>>(16, 0.75f, true)

    /** Rises on every pull to refresh: the loads on screen run again. */
    var epoch by mutableIntStateOf(0)
        private set

    /** Loads running now, so the pull indicator stays until they end. */
    var inFlight by mutableIntStateOf(0)
        private set

    /** The person pulled and the loads it started have not all ended. */
    var refreshing by mutableStateOf(false)
        private set

    /** Parts of the page that must not be refreshed by a pull now (a form open inside a list page). */
    var pullBlocks by mutableIntStateOf(0)
        internal set

    val routeCount: Int get() = routes.size

    @Suppress("UNCHECKED_CAST")
    fun <T> get(route: Any, name: String, inputs: List<Any?>, create: () -> T): T {
        val slots = routes.getOrPut(route) { HashMap() }
        while (routes.size > capacity) routes.remove(routes.keys.first())
        val kept = slots[name]
        if (kept != null && kept.inputs == inputs) return kept.value as T
        return create().also { slots[name] = Slot(inputs, it) }
    }

    fun pull() {
        epoch++
        refreshing = true
    }

    suspend fun <T> track(block: suspend () -> T): T {
        inFlight++
        try {
            return block()
        } finally {
            inFlight--
        }
    }

    /** Ends the indicator once the loads a pull started are done; a page that loads nothing still shows it briefly. */
    suspend fun settle() {
        if (!refreshing) return
        delay(PULL_MIN_MS)
        snapshotFlow { inFlight }.first { it == 0 }
        refreshing = false
    }

    private companion object {
        const val PULL_MIN_MS = 400L
    }
}

/**
 * When a load last ended without failing or being cancelled: its keys, the pull epoch and the data revision it
 * started from. The same stamp again means the screen merely reappeared, so the load does not run.
 */
internal class LoadGate {
    private var done: List<Any?>? = null

    fun shouldRun(stamp: List<Any?>): Boolean = stamp != done

    fun completed(stamp: List<Any?>) {
        done = stamp
    }
}

internal data class KeptOwner(val store: KeptScreens, val route: Any)

internal val LocalKept = staticCompositionLocalOf<KeptOwner?> { null }

/**
 * `remember` that survives navigation within the signed-in shell: [name] is unique within the route, [inputs]
 * replace the value when they change. Outside the shell (previews, tests) it is a plain `remember`.
 */
@Composable
internal fun <T> rememberKept(name: String, vararg inputs: Any?, create: () -> T): T {
    val owner = LocalKept.current
    return remember(owner, name, *inputs) {
        owner?.store?.get(owner.route, name, inputs.toList(), create) ?: create()
    }
}

/** While composed, the page does not take a pull: a form or an editor shown inside a list page (028 FR-037). */
@Composable
internal fun NoPull() {
    val store = LocalKept.current?.store ?: return
    DisposableEffect(store) {
        store.pullBlocks++
        onDispose { store.pullBlocks-- }
    }
}

/**
 * A `LaunchedEffect` for a load: it runs when [keys] change, on a pull to refresh, or on return after the app sent
 * a change (the data revision rose), and not when the screen merely reappears. A load that is cancelled, throws, or
 * reports [failed] runs again on return. The block must write into kept state ([rememberKept] or a kept model).
 */
@Composable
internal fun LoadEffect(
    name: String,
    vararg keys: Any?,
    failed: () -> Boolean = { false },
    block: suspend LoadRun.() -> Unit,
) {
    val owner = LocalKept.current
    val gate = rememberKept("load:$name") { LoadGate() }
    val epoch = owner?.store?.epoch ?: 0
    LaunchedEffect(*keys, epoch) {
        // The revision is read here, not in composition: a change sent from this screen does not reload it under
        // the person, only when it shows again.
        val stamp = keys.toList() + epoch + DataRevision.value
        if (!gate.shouldRun(stamp)) return@LaunchedEffect
        val run = LoadRun(this)
        if (owner != null) owner.store.track { run.block() } else run.block()
        if (!run.failed && !failed()) gate.completed(stamp)
    }
}

/** The scope of one [LoadEffect] run; [markFailed] when the load did not get its answer, so it runs again on return. */
internal class LoadRun(scope: CoroutineScope) : CoroutineScope by scope {
    var failed = false
        private set

    fun markFailed() {
        failed = true
    }
}

/**
 * Pages a pull must not reload: forms in progress, the register being marked (it syncs with the school itself) and
 * the scanner (028 FR-037); the chats pull on their own.
 */
internal fun pullable(route: SchoolRoute): Boolean = when (route.page) {
    SchoolPage.Scan, SchoolPage.Register, SchoolPage.Correction, SchoolPage.Enrol, SchoolPage.EditStudent, SchoolPage.Import,
    SchoolPage.RecordPayment, SchoolPage.ReversePayment, SchoolPage.ReportMyAbsence, SchoolPage.ReportTeacherAbsence,
    SchoolPage.ExtraSessionForm, SchoolPage.PresenceCompose, SchoolPage.SessionCancellation, SchoolPage.Enquiry, SchoolPage.Settings,
    SchoolPage.AttendanceSettings, SchoolPage.Conversations, SchoolPage.ConversationDetail -> false
    SchoolPage.Inbox -> route.id != com.manbitna.app.inbox.COMPOSE_ID
    SchoolPage.Account -> route.id in setOf(null, com.manbitna.app.account.AccountPage.DEVICES, com.manbitna.app.account.AccountPage.NOTIFICATIONS)
    else -> true
}
