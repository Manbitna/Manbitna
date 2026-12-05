package com.manbitna.app.home

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.lifecycle.ViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Form text can contain pupil or contact details. Retain it on recreation, not in the OS bundle. */
internal class ScreenDrafts : ViewModel() {
    val entries = ScopedEntryDrafts()
}

internal data class ScreenDraftOwner(val store: ScopedEntryDrafts, val scope: String, val entry: Int)

internal val LocalScreenDraft = staticCompositionLocalOf<ScreenDraftOwner?> { null }

@Composable
internal fun <T : Any> rememberScreenDraft(name: String, create: () -> T): T {
    val owner = LocalScreenDraft.current
    return remember(owner, name) { owner?.store?.remember(owner.scope, owner.entry, name, create) ?: create() }
}

/** Feature 002's stdlib HTTP client is synchronous. Do not invoke it on Compose's main thread. */
internal suspend fun <T> studentRequest(block: () -> T): T = withContext(Dispatchers.IO) { block() }
