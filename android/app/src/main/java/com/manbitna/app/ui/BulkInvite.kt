package com.manbitna.app.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import com.manbitna.api.InviteMany
import com.manbitna.api.InviteManyResult
import com.manbitna.api.ManbitnaApi
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
import com.manbitna.app.ui.components.MbSheetButtons
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/**
 * One bulk invitation (057 FR-010 to FR-012): the summary first, then at most 50 people a call until nobody remains.
 * [whom] names persons, or pupils for their guardians; it is read once, when the sheet opens.
 */
class BulkInvite(private val api: ManbitnaApi, private val membershipId: String, private val whom: suspend () -> InviteMany) {
    var summary by mutableStateOf<InviteManyResult?>(null)
        private set
    /** What the calls did so far, added up. */
    var sent by mutableStateOf(InviteManyResult())
        private set
    var done by mutableStateOf(false)
        private set
    var busy by mutableStateOf(false)
        private set
    var error by mutableStateOf<Throwable?>(null)
        private set
    /** What the next call names: the choice at first, then whoever the school says remains. */
    private var next: InviteMany? = null

    val toSend: Int get() = summary?.let { it.invited + it.queued } ?: 0
    val started: Boolean get() = sent != InviteManyResult()
    val left: Int get() = (toSend - sent.invited - sent.queued).coerceAtLeast(0)

    suspend fun preview() = attempt {
        val body = next ?: whom().also { next = it }
        summary = api.inviteMany(membershipId, body, preview = true)
    }

    /** Sends the rest. After a failure another press continues where it stopped; a call repeated invites nobody twice. */
    suspend fun send() = attempt {
        while (!done) {
            val body = next ?: return@attempt
            val answer = api.inviteMany(membershipId, body, preview = false)
            sent = sent.copy(
                invited = sent.invited + answer.invited, queued = sent.queued + answer.queued, noEmail = sent.noEmail + answer.noEmail,
                alreadySent = sent.alreadySent + answer.alreadySent, hasAccount = sent.hasAccount + answer.hasAccount,
                unverified = sent.unverified + answer.unverified,
            )
            // A school that answers with the same people again would keep the loop for ever.
            if (answer.remaining.isEmpty() || answer.remaining == body.personIds) done = true else next = InviteMany(personIds = answer.remaining)
        }
    }

    private suspend fun attempt(work: suspend () -> Unit) {
        if (busy) return
        busy = true
        error = null
        try {
            work()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (failed: Exception) {
            error = failed
        } finally {
            busy = false
        }
    }
}

@Composable
internal fun BulkInviteSheet(bulk: BulkInvite, onClose: () -> Unit) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val digits = LocalMbDigits.current
    LaunchedEffect(bulk) { bulk.preview() }
    val summary = bulk.summary
    MbBottomSheet(
        onDismiss = { if (!bulk.busy) onClose() },
        title = stringResource(if (bulk.done) R.string.invite_bulk_done else R.string.invite_bulk_title),
        footer = if (summary == null) null else ({
            if (bulk.done || bulk.toSend == 0) {
                MbButton(stringResource(R.string.action_close), onClose, Modifier.fillMaxWidth())
            } else {
                MbSheetButtons(
                    confirm = digits.format(pluralStringResource(R.plurals.invite_bulk_confirm, bulk.left, bulk.left)),
                    onConfirm = { scope.launch { bulk.send() } }, onCancel = onClose, loading = bulk.busy,
                )
            }
        }),
    ) {
        Column(Modifier.fillMaxWidth().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            bulk.error?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
            if (summary == null) {
                if (bulk.error == null) MbSkeleton()
                return@Column
            }
            val text = LocalMbType.current.body.copy(color = LocalMbColors.current.fg)
            when {
                bulk.done -> {}
                bulk.busy || bulk.started -> BasicText(
                    stringResource(R.string.invite_bulk_sending) + " · " + stringResource(R.string.invite_bulk_left) + " " + digits.format(bulk.left),
                    style = text,
                )
                bulk.toSend == 0 -> BasicText(stringResource(R.string.invite_bulk_none), style = text)
                else -> BasicText(stringResource(R.string.invite_bulk_intro), style = text)
            }
            // The counts of the summary stay until the result replaces them.
            val counts = if (bulk.done) bulk.sent else summary
            MbDetails(
                listOf(
                    (if (bulk.done) R.string.invite_bulk_sent else R.string.invite_bulk_now) to counts.invited,
                    R.string.invite_bulk_later to counts.queued,
                    R.string.invite_bulk_no_email to counts.noEmail,
                    R.string.invite_bulk_already to counts.alreadySent,
                    R.string.invite_bulk_account to counts.hasAccount,
                ).filter { it.second > 0 }.map { (label, count) -> MbDetailRow(stringResource(label), digits.format(count)) },
            )
            if (counts.unverified > 0) {
                MbBanner(MbBannerKind.Warning, digits.format(pluralStringResource(R.plurals.invite_bulk_unverified, counts.unverified, counts.unverified)))
            }
        }
    }
}
