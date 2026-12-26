package com.manbitna.app.suggestions

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.Suggestion
import com.manbitna.app.api.SuggestionsApi
import java.security.SecureRandom
import java.util.UUID
import kotlinx.coroutines.CancellationException

internal const val MAX_SUGGESTION_CHARS = 1000

/** Characters as the server counts them (code points), after trimming. */
internal fun lengthOf(text: String): Int = text.trim().let { it.codePointCount(0, it.length) }

internal fun sendable(text: String): Boolean = lengthOf(text) in 1..MAX_SUGGESTION_CHARS

/** A UUIDv7: 48 bits of Unix milliseconds, then random. */
internal fun uuidV7(now: Long = System.currentTimeMillis(), random: SecureRandom = SecureRandom()): String =
    UUID(
        (now shl 16) or 0x7000L or random.nextInt(0x1000).toLong(),
        (random.nextLong() ushr 2) or Long.MIN_VALUE,
    ).toString()

/**
 * The author's unsent text and its send id (030 FR-003). Held in the entry's `ScreenDrafts`, so a change of
 * school, role or session drops both and nothing is ever sent in another context.
 */
internal class SuggestionDraft(private val api: SuggestionsApi, private val newId: () -> String = { uuidV7() }) {
    var text by mutableStateOf("")
    var title by mutableStateOf("")
    var id by mutableStateOf(newId())
        private set
    var sending by mutableStateOf(false)
        private set
    var failure by mutableStateOf<Throwable?>(null)
        private set
    var sent by mutableStateOf(false)

    /** True on delivery. A failure keeps the text and the id, so a retry is the same suggestion. */
    suspend fun send(): Boolean {
        if (sending || !sendable(text)) return false
        val submitted = text.trim()
        val subject = title.trim().ifEmpty { null }
        sending = true
        failure = null
        sent = false
        return try {
            val receipt = api.send(id, submitted, subject)
            // The receipt of an earlier, unconfirmed send may hold older text: keep what was typed since.
            if (receipt.text.trim() == submitted) {
                text = ""
                title = ""
            }
            id = newId()
            sent = true
            true
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            failure = e
            false
        } finally {
            sending = false
        }
    }
}

/** One suggestion with the director's unsent decision (030 FR-006). Reading it is what marks it seen. */
internal class SuggestionDetail(private val api: SuggestionsApi, private val id: String) {
    var item by mutableStateOf<Suggestion?>(null)
        private set
    var choice by mutableStateOf("")
    var explanation by mutableStateOf("")
    var reason by mutableStateOf("")
    var busy by mutableStateOf(false)
        private set
    var failure by mutableStateOf<Throwable?>(null)
        private set
    var errors by mutableStateOf<Map<String, String>>(emptyMap())
        private set
    var stale by mutableStateOf(false)
        private set
    var saved by mutableStateOf(false)
        private set

    suspend fun load() {
        failure = null
        try {
            item = api.detail(id)
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            failure = e
        }
    }

    suspend fun startReview() = act("review", null, null)

    suspend fun decide() =
        act(choice, explanation.trim(), reason.trim().takeIf { item?.decided == true })

    private suspend fun act(state: String, explanation: String?, correctionReason: String?) {
        val shown = item ?: return
        if (busy) return
        busy = true
        failure = null
        errors = emptyMap()
        stale = false
        saved = false
        try {
            item = api.act(id, shown.version, state, explanation, correctionReason)
            if (explanation != null) {
                this.explanation = ""
                reason = ""
                choice = ""
                saved = true
            }
        } catch (c: CancellationException) {
            throw c
        } catch (e: ProblemException) {
            when {
                e.problem.status == 409 -> {
                    // Someone else acted first: show the newer state before any other action, keep what was typed.
                    item = null
                    stale = true
                    load()
                }
                e.problem.errors.isNotEmpty() -> errors = e.problem.errors
                else -> failure = e
            }
        } catch (e: Exception) {
            failure = e
        } finally {
            busy = false
        }
    }
}
