package com.manbitna.app.sessioncancel

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ProblemException
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import com.manbitna.app.presence.CoverPresenceBlock
import com.manbitna.app.presence.CoverPresenceOption
import com.manbitna.app.presence.PresencePage
import com.manbitna.app.presence.PresenceProblem
import com.manbitna.app.presence.PresenceUnloaded
import com.manbitna.app.presence.PresenceState
import com.manbitna.app.presence.PresenceText
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbRowMenu
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.theme.LocalMbSpacing
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

private const val OTHER = "other"

private val REASONS = listOf(
    "teacherAbsence" to R.string.session_cancel_why_teacher_absence,
    "schoolCircumstance" to R.string.session_cancel_why_school,
    "tooFewPupils" to R.string.session_cancel_why_few,
    OTHER to R.string.session_cancel_why_other,
)

/** The one cancel confirmation (038 FR-047 to FR-059): reason, call the guardians, tell the families; then call or restore. */
class SessionCancelViewModel(private val api: SessionCancelApi, val sessionId: String, private val office: Boolean) : PresenceState() {
    var preview by mutableStateOf<SessionCancelPreview?>(null)
        private set
    var reason by mutableStateOf<String?>(null)
    var reasonText by mutableStateOf("")
    var notify by mutableStateOf(false)
    val call = CoverPresenceOption()
    /** A missing reason, said under the choices. */
    @get:StringRes
    var reasonError by mutableStateOf<Int?>(null)
        private set
    /** What the last action did. */
    @get:StringRes
    var done by mutableStateOf<Int?>(null)
        private set
    /** Chosen when the confirmation opens, so a second confirm writes nothing (FR-061). */
    private var cancellationId = UUID.randomUUID().toString()

    suspend fun load(): Boolean = run { show(api.preview(sessionId)) }

    private suspend fun show(p: SessionCancelPreview) {
        val first = preview == null
        preview = p
        call.preview = p.call
        if (first) {
            reason = p.suggestedReason
            notify = p.noticeTicked
            call.ask = p.callTicked
        }
        // The direction read it: its card leaves the home (FR-058). Losing this only leaves the card.
        if (office && p.cancelled) try {
            api.seen(sessionId)
        } catch (_: ProblemException) {
        }
    }

    /** Returns the group request it sent, if any. */
    suspend fun cancel(): String? {
        val p = preview ?: return null
        val text = reasonText.trim()
        reasonError = when {
            reason == null && p.reasonRequired -> R.string.session_cancel_reason_required
            reason == OTHER && text.length !in 3..280 -> R.string.session_cancel_reason_text
            else -> null
        }
        if (reasonError != null) return null
        val calls = p.callOffered && call.ask
        val input = SessionCancelInput(
            cancellationId, p.revision, reason, text.takeIf { reason == OTHER },
            p.noticeOffered && notify, calls, call.waitingPlace.trim().ifEmpty { null }.takeIf { calls },
        )
        return act(R.string.session_cancel_done) { api.cancel(sessionId, input) }
    }

    suspend fun callGuardians(): String? = act(null) { api.callGuardians(sessionId, call.waitingPlace.trim().ifEmpty { null }) }

    suspend fun restore() {
        act(R.string.session_restore_done) { api.restore(sessionId); null }
    }

    private suspend fun act(said: Int?, block: suspend () -> String?): String? {
        var group: String? = null
        done = null
        val ok = run { group = block() }
        val refused = problem
        if (ok) done = said
        // The page shows the state after the action, or the change that refused it.
        if (ok || refused?.status == 409) {
            cancellationId = UUID.randomUUID().toString()
            run { show(api.preview(sessionId)) }
            if (!ok) problem = refused
        }
        return group
    }
}

@Composable
fun SessionCancelScreen(vm: SessionCancelViewModel, onOpenGroup: (String) -> Unit, modifier: Modifier = Modifier) {
    LoadEffect("session-cancel", vm) { if (!vm.load()) markFailed() }
    val p = vm.preview
    if (p == null) {
        vm.problem?.let { PresenceUnloaded(it, modifier) { vm.load() } } ?: MbSkeleton(modifier = modifier)
        return
    }
    SessionCancelContent(vm, p, onOpenGroup, modifier)
}

@Composable
internal fun SessionCancelContent(vm: SessionCancelViewModel, p: SessionCancelPreview, onOpenGroup: (String) -> Unit, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    PresencePage(modifier) {
        PresenceText(p.sessionLabel, strong = true)
        p.teacherName?.let { PresenceText(it) }
        vm.done?.let { MbBanner(MbBannerKind.Success, stringResource(it)) }
        PresenceProblem(vm.problem)
        if (p.canCancel) {
            PresenceText(stringResource(R.string.session_cancel_lead), quiet = true)
            MbRadioGroup(
                options = REASONS.map { MbOption(it.first, stringResource(it.second)) },
                selectedId = vm.reason,
                onSelect = { vm.reason = it },
                legend = stringResource(if (p.reasonRequired) R.string.session_cancel_why else R.string.session_cancel_why_optional),
            )
            if (vm.reason == OTHER) MbTextArea(
                vm.reasonText, { vm.reasonText = it }, stringResource(R.string.session_cancel_why_text),
                maxChars = 280, help = stringResource(R.string.session_cancel_why_hint),
            )
            vm.reasonError?.let { MbBanner(MbBannerKind.Error, stringResource(it)) }
            if (p.callOffered) CoverPresenceBlock(vm.call)
            if (p.noticeOffered) FamiliesNotice(vm, p)
            when {
                p.officeWillBeAlerted -> MbBanner(MbBannerKind.Warning, stringResource(R.string.session_cancel_office_alert))
                !p.reasonRequired -> PresenceText(stringResource(R.string.session_cancel_extra_note), quiet = true)
            }
            MbButton(stringResource(R.string.session_cancel_confirm), {
                scope.launch { vm.cancel()?.let(onOpenGroup) }
            }, Modifier.fillMaxWidth(), MbButtonVariant.DangerFill, loading = vm.busy)
            return@PresencePage
        }
        p.refusal?.let { PresenceText(it) }
        p.openPresenceGroupId?.let { group ->
            MbBanner(
                MbBannerKind.Warning, stringResource(R.string.session_restore_open_request),
                actionLabel = stringResource(R.string.session_restore_open_request_action), onAction = { onOpenGroup(group) },
            )
        }
        if (p.canCallGuardians) {
            PresenceText(stringResource(R.string.session_cancel_call_lead), quiet = true)
            CoverPresenceBlock(vm.call, askable = false)
            MbButton(stringResource(R.string.session_cancel_call), {
                scope.launch { vm.callGuardians()?.let(onOpenGroup) }
            }, Modifier.fillMaxWidth(), loading = vm.busy)
        }
        if (p.canRestore) {
            PresenceText(stringResource(R.string.session_restore_body), quiet = true)
            MbButton(stringResource(R.string.session_restore_action), { scope.launch { vm.restore() } }, Modifier.fillMaxWidth(), MbButtonVariant.Secondary, loading = vm.busy)
        }
    }
}

@Composable
private fun FamiliesNotice(vm: SessionCancelViewModel, p: SessionCancelPreview) {
    val count = LocalMbDigits.current.format(pluralStringResource(R.plurals.session_cancel_notify_count, p.guardianCount, p.guardianCount))
    Column(verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s2)) {
        MbCheckbox(vm.notify, { vm.notify = it }, stringResource(R.string.session_cancel_notify))
        if (!vm.notify) return@Column
        PresenceText(if (p.callOffered) "$count ${stringResource(R.string.session_cancel_notify_once)}" else count, quiet = true)
        p.noticePreview?.let {
            PresenceText(stringResource(R.string.presence_app_message_preview), quiet = true)
            PresenceText(it)
        }
    }
}

/**
 * What a lesson's own page offers (FR-052, FR-057, FR-059): cancel it, or after a cancellation call the guardians and
 * restore it. Nothing for whoever may do none of these, and nothing offline.
 */
@Composable
fun SessionCancelEntry(api: SessionCancelApi, sessionId: String, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val (label, variant) = cancelAction(rememberCancelPreview(api, sessionId) ?: return) ?: return
    val space = LocalMbSpacing.current
    MbButton(stringResource(label), onOpen, modifier.fillMaxWidth().padding(horizontal = space.s4), variant)
}

/**
 * The same on a register (FR-052): one item of the header's «⋮». It is there too when the lesson cannot be
 * cancelled any more, and the page it opens says why.
 */
@Composable
fun SessionCancelMenu(api: SessionCancelApi, sessionId: String, onOpen: () -> Unit) {
    val p = rememberCancelPreview(api, sessionId) ?: return
    val (label, variant) = cancelAction(p)
        ?: (R.string.session_cancel_action to MbButtonVariant.Danger).takeIf { p.refusal != null } ?: return
    var open by rememberSaveable(sessionId) { mutableStateOf(false) }
    MbBandButton(R.drawable.ic_ellipsis_vertical, stringResource(R.string.nav_more), { open = true })
    if (open) {
        val danger = variant == MbButtonVariant.Danger
        val item = MbDataAction(stringResource(label), if (danger) R.drawable.ic_x else R.drawable.ic_bell, danger = danger, onClick = onOpen)
        MbBottomSheet(onDismiss = { open = false }, title = stringResource(R.string.nav_more)) {
            MbRowMenu(MbDataRow(id = sessionId, title = "", menu = listOf(item))) { open = false }
        }
    }
}

private fun cancelAction(p: SessionCancelPreview): Pair<Int, MbButtonVariant>? = when {
    p.canCancel -> R.string.session_cancel_action to MbButtonVariant.Danger
    p.canCallGuardians -> R.string.session_cancel_call to MbButtonVariant.Primary
    p.canRestore -> R.string.session_restore_action to MbButtonVariant.Secondary
    else -> null
}

@Composable
private fun rememberCancelPreview(api: SessionCancelApi, sessionId: String): SessionCancelPreview? {
    var preview by rememberKept("session-cancel-entry", sessionId) { mutableStateOf<SessionCancelPreview?>(null) }
    LoadEffect("session-cancel-entry", api, sessionId) {
        preview = try {
            api.preview(sessionId)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            null
        }
    }
    return preview
}
