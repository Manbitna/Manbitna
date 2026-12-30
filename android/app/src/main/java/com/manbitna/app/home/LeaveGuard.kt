package com.manbitna.app.home

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbDialog

/** Whether the page shown holds something typed and not saved: back, a tab and the bottom bar ask before they drop it. */
internal class LeaveGuard {
    /** Asked at the moment of leaving, so a form just saved leaves at once. */
    var unsaved: () -> Boolean = { false }
    var waiting by mutableStateOf<(() -> Unit)?>(null)
        private set

    fun leave(go: () -> Unit) {
        if (unsaved()) waiting = go else go()
    }

    fun answer(discard: Boolean) {
        val go = waiting
        waiting = null
        if (discard) go?.invoke()
    }
}

internal val LocalLeaveGuard = staticCompositionLocalOf<LeaveGuard?> { null }

/** A form says here that leaving it now would lose what was typed. */
@Composable
internal fun AskBeforeLeaving(unsaved: () -> Boolean) {
    val guard = LocalLeaveGuard.current ?: return
    val latest by rememberUpdatedState(unsaved)
    DisposableEffect(guard) {
        guard.unsaved = { latest() }
        onDispose { guard.unsaved = { false } }
    }
}

@Composable
internal fun LeaveDialog(guard: LeaveGuard) {
    if (guard.waiting == null) return
    MbDialog(
        title = stringResource(R.string.activities_leave_title), body = "",
        confirmLabel = stringResource(R.string.activities_leave_discard), cancelLabel = stringResource(R.string.activities_leave_keep),
        onConfirm = { guard.answer(true) }, onDismiss = { guard.answer(false) }, destructive = true,
    )
}
