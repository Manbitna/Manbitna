package com.manbitna.app.inbox

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.Publish
import com.manbitna.app.R
import com.manbitna.app.followup.QueueScreen
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.CancellationException
import org.json.JSONObject

/** The server's limit of one bulk publish, the same on the web. */
private const val MAX_BULK = 10

/** A chosen draft as the confirmation shows it; [publish] is null when it cannot be sent as it is. */
internal data class CheckedDraft(val id: String, val label: String, val reach: Int = 0, val publish: Publish? = null)

/** Previews each of the first ten; a failed preview or a pupil nobody can be reached for leaves it unready. */
internal suspend fun checkDrafts(membership: InboxApi.Membership, chosen: List<Pair<String, String>>): List<CheckedDraft> =
    chosen.take(MAX_BULK).map { (id, label) ->
        try {
            val preview = membership.preview(id)
            if (preview.pupils.orEmpty().any { it.flagged }) CheckedDraft(id, label)
            else CheckedDraft(id, label, preview.recipientCount, Publish(preview.draftRevision, preview.audienceDigest))
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            CheckedDraft(id, label)
        }
    }

/** Publishes the ready ones, one by one; answers how many went out of how many were tried. */
internal suspend fun publishDrafts(membership: InboxApi.Membership, drafts: List<CheckedDraft>): Pair<Int, Int> {
    var sent = 0
    val ready = drafts.filter { it.publish != null }
    ready.forEach {
        try {
            membership.publish(it.id, requireNotNull(it.publish), inboxCommandKey())
            sent++
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // It stays a draft, and the count says so.
        }
    }
    return sent to ready.size
}

/** Drafts to publish (046 T018): the sender's drafts as a data view, published together after a confirmation. */
@Composable
internal fun DraftsList(
    membership: InboxApi.Membership,
    queue: QueueSource,
    onOpen: (String) -> Unit,
    modifier: Modifier = Modifier,
    /** Changes when the composer opens or closes, so the list is asked again. */
    refreshKey: Any? = null,
    preview: JSONObject? = null,
) {
    val actions = rememberInboxActions()
    val digits = LocalMbDigits.current
    var checked by remember { mutableStateOf<List<CheckedDraft>?>(null) }
    var finish by remember { mutableStateOf({}) }
    var sent by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    var publishedRuns by remember { mutableStateOf(0) }
    val open = stringResource(R.string.inbox_drafts_open)
    QueueScreen(
        source = queue,
        path = "/inbox/drafts/rows",
        views = emptyList(),
        filters = listOf("group" to stringResource(R.string.ui_col_group)),
        searchLabel = stringResource(R.string.inbox_drafts_search),
        emptyText = stringResource(R.string.inbox_no_drafts),
        printName = stringResource(R.string.inbox_drafts),
        modifier = modifier,
        onOpen = { onOpen(it.getString("id")) },
        preview = preview,
        refreshKey = refreshKey to publishedRuns,
        header = {
            InboxFeedback(actions, null)
            sent?.let { (done, total) ->
                InboxText(stringResource(R.string.inbox_drafts_sent, digits.format(done.toString()), digits.format(total.toString())))
            }
        },
        chosen = listOf(
            MbDataAction(stringResource(R.string.inbox_drafts_publish), R.drawable.ic_send) {} to { items, leave ->
                sent = null
                finish = leave
                actions.run { checked = checkDrafts(membership, items.map { it.getString("id") to it.getString("label") }) }
            },
        ),
        row = { item, _, _ ->
            val id = item.getString("id")
            MbDataRow(
                id = id,
                title = item.getString("label"),
                second = item.getString("audience"),
                menu = listOf(MbDataAction(open, R.drawable.ic_mail) { onOpen(id) }),
            )
        },
    )
    checked?.let { drafts ->
        val space = LocalMbSpacing.current
        MbBottomSheet(
            onDismiss = { checked = null },
            title = stringResource(R.string.inbox_drafts_confirm_title),
            footer = {
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    if (drafts.any { it.publish != null }) {
                        MbButton(stringResource(R.string.inbox_publish), {
                            checked = null
                            actions.run {
                                sent = publishDrafts(membership, drafts)
                                finish()
                                publishedRuns++
                            }
                        }, Modifier.fillMaxWidth())
                    }
                    MbButton(stringResource(R.string.action_cancel), { checked = null }, Modifier.fillMaxWidth(), MbButtonVariant.Secondary)
                }
            },
        ) {
            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                drafts.forEach {
                    Column {
                        InboxText(it.label)
                        InboxText(
                            if (it.publish == null) stringResource(R.string.inbox_drafts_not_ready)
                            else digits.format(stringResource(R.string.inbox_preview_count, it.reach)),
                        )
                    }
                }
            }
        }
    }
}
