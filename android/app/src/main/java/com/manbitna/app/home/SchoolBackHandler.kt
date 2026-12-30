package com.manbitna.app.home

import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CancellationException
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState

/**
 * System Back, the back gesture and predictive back for the signed-in stack (022 FR-002).
 *
 * [back] is read through [rememberUpdatedState] at the moment Back is pressed, so the handler can
 * never pop a stack older than the one on screen.
 */
@Composable
internal fun SchoolBackHandler(enabled: Boolean, progress: androidx.compose.runtime.MutableFloatState, back: () -> Unit) {
    val latest by rememberUpdatedState(back)
    // The page follows the gesture while it is held (progress 0..1); a cancelled gesture snaps it back.
    PredictiveBackHandler(enabled) { events ->
        try {
            events.collect { progress.floatValue = it.progress }
            latest()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } finally {
            progress.floatValue = 0f
        }
    }
}

/** The three ways a screen changes the stack. */
internal class SchoolNavigator(
    val open: (SchoolRoute) -> Unit,
    val back: () -> Unit,
    val replace: (SchoolRoute) -> Unit,
    /** Drawer destination: the home, then that page. */
    val top: (SchoolRoute) -> Unit,
    /** A row of «المدرسة» or a tab of the entry shown: as [top], keeping «المدرسة» below when it is there. */
    val within: (SchoolRoute) -> Unit,
    /** How far the back gesture has gone, 0 to 1; the page frame reads it to move. */
    val backProgress: () -> Float = { 0f },
    val guard: LeaveGuard = LeaveGuard(),
)

/**
 * Builds the navigator of the current stack and registers system Back. These are lambdas, not
 * local function references: strong skipping memoised `::back` and the handler kept the first,
 * one-entry stack, so Back did nothing on every page (022 FR-002).
 */
@Composable
internal fun schoolNavigator(
    navigation: SchoolNavigation,
    access: SchoolAccess,
    updateNavigation: (SchoolNavigation) -> Unit,
    removeState: (Int) -> Unit,
    dropDraft: (Int) -> Unit,
): SchoolNavigator {
    val key = navigation.current.key
    val open: (SchoolRoute) -> Unit = { target ->
        if (access.allows(target.page)) updateNavigation(navigation.push(target))
    }
    val guard = remember { LeaveGuard() }
    val back: () -> Unit = {
        if (navigation.hasPrevious) {
            guard.leave {
                removeState(key)
                dropDraft(key)
                updateNavigation(navigation.pop())
            }
        }
    }
    val replace: (SchoolRoute) -> Unit = replace@{ target ->
        if (!access.allows(target.page)) return@replace
        removeState(key)
        dropDraft(key)
        updateNavigation(navigation.pop().push(target))
    }
    val jump: (SchoolRoute, Boolean) -> Unit = jump@{ target, withinSchool ->
        if (!access.allows(target.page)) return@jump
        val next = navigation.jump(target, withinSchool)
        if (next === navigation) return@jump
        guard.leave {
            (navigation.entries - next.entries.toSet()).forEach { removeState(it.key); dropDraft(it.key) }
            updateNavigation(next)
        }
    }
    val progress = remember { mutableFloatStateOf(0f) }
    SchoolBackHandler(navigation.hasPrevious, progress, back)
    LeaveDialog(guard)
    return SchoolNavigator(open, back, replace, { jump(it, false) }, { jump(it, true) }, { progress.floatValue }, guard)
}
