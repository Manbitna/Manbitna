package com.manbitna.app.conversations

import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ConversationsApi
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/** 054 FR-014: how a page anywhere in the school writes to a person it shows. */
internal class Writer(
    val api: ConversationsApi,
    /** [draft] is put in the message field for the person to change; it is never sent by itself (166). */
    val open: (conversationId: String, draft: String?) -> Unit,
) {
    /** The conversation with a person the server already said may be written to. */
    suspend fun write(personId: String, audience: String, draft: String? = null) = try {
        api.openDirect(personId, audience)?.let { open(it, draft) }
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (_: Exception) {
        null
    }
}

internal val LocalWriter = compositionLocalOf<Writer?> { null }

/**
 * «مراسلة» for those of [ids] the viewer may write to, keyed by the id asked for (a person, staff or
 * guardian id). A page offers nothing until the server answers, and nothing if it refuses.
 */
@Composable
internal fun rememberWrite(ids: List<String>, audience: String): Map<String, () -> Unit> {
    val writer = LocalWriter.current ?: return emptyMap()
    val scope = rememberCoroutineScope()
    val people by produceState(emptyMap<String, String>(), writer.api, ids, audience) {
        value = if (ids.isEmpty()) emptyMap() else try {
            writer.api.writable(ids)
                .filter { it.audience == audience && it.joined }
                .mapNotNull { r -> r.requestedId?.let { it to r.personId } }
                .toMap()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            emptyMap()
        }
    }
    return people.mapValues { (_, person) ->
        {
            scope.launch { writer.write(person, audience) }
            Unit
        }
    }
}

/** A search row's «مراسلة»: [id] may be a person, staff or guardian id. */
internal suspend fun Writer.openFor(id: String, audience: String) {
    val person = api.writable(listOf(id)).firstOrNull { it.audience == audience && it.joined }?.personId ?: return
    api.openDirect(person, audience)?.let { open(it, null) }
}

@Composable
internal fun WriteButton(onClick: () -> Unit, modifier: Modifier = Modifier) {
    MbButton(
        text = stringResource(R.string.conversations_write),
        onClick = onClick,
        modifier = modifier,
        variant = MbButtonVariant.Tinted,
        icon = R.drawable.ic_message_circle,
    )
}
