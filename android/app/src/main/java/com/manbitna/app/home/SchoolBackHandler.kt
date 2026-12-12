package com.manbitna.app.home

import androidx.activity.compose.BackHandler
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
internal fun SchoolBackHandler(enabled: Boolean, back: () -> Unit) {
    val latest by rememberUpdatedState(back)
    BackHandler(enabled) { latest() }
}

/** The three ways a screen changes the stack. */
internal class SchoolNavigator(
    val open: (SchoolRoute) -> Unit,
    val back: () -> Unit,
    val replace: (SchoolRoute) -> Unit,
    /** Drawer destination: the home, then that page. */
    val top: (SchoolRoute) -> Unit,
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
    val back: () -> Unit = {
        if (navigation.hasPrevious) {
            removeState(key)
            dropDraft(key)
            updateNavigation(navigation.pop())
        }
    }
    val replace: (SchoolRoute) -> Unit = replace@{ target ->
        if (!access.allows(target.page)) return@replace
        removeState(key)
        dropDraft(key)
        updateNavigation(navigation.pop().push(target))
    }
    val top: (SchoolRoute) -> Unit = top@{ target ->
        if (!access.allows(target.page)) return@top
        val next = navigation.jump(target)
        if (next === navigation) return@top
        navigation.entries.drop(1).forEach { removeState(it.key); dropDraft(it.key) }
        updateNavigation(next)
    }
    SchoolBackHandler(navigation.hasPrevious, back)
    return SchoolNavigator(open, back, replace, top)
}
