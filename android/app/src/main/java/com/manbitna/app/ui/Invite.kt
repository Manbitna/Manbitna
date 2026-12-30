package com.manbitna.app.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.api.InvitationCreate
import com.manbitna.api.InviteAccount
import com.manbitna.api.ManbitnaApi
import com.manbitna.app.R
import com.manbitna.app.context.roleLabel
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbToastBar
import com.manbitna.app.ui.components.ProfilePhotoDraft
import com.manbitna.app.ui.components.MbProfilePhotoPicker
import com.manbitna.app.ui.theme.MbTokens
import java.time.DayOfWeek
import java.time.LocalDate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Who a place invites, with what it knows about them (057). [role] is null when the place cannot tell. */
data class InviteTarget(
    val personId: String,
    val name: String,
    val account: InviteAccount,
    val role: String? = account.role,
    val email: String? = null,
)

internal data class InviteNotice(val queued: Boolean, val name: String, val undo: String?)

val INVITE_ROLES = listOf("director", "administrator", "teacher", "finance_officer", "guardian", "student")

/** The permissions a role can hold (domain `Permission::applies_to`). The server refuses the rest. */
fun grantsFor(role: String): List<String> {
    val staff = role != "guardian" && role != "student"
    return listOfNotNull(
        "manage_roles".takeIf { role == "director" || role == "administrator" },
        "tuition".takeIf { role == "director" || role == "administrator" || role == "finance_officer" },
        "salary_visibility".takeIf { role == "director" || role == "administrator" || role == "finance_officer" },
        "contact_visibility".takeIf { staff },
        "cover_announcements".takeIf { role == "teacher" },
        "card_scanning".takeIf { staff },
    )
}

/**
 * The one invite of the app (057): one tap with undo, and one form. Every screen uses it, and reloads
 * when [revision] moves. It needs a connection and queues nothing.
 */
class Inviter(
    private val api: ManbitnaApi,
    private val membershipId: String,
    private val scope: CoroutineScope,
) {
    var revision by mutableIntStateOf(0)
        private set
    var form by mutableStateOf<InviteTarget?>(null)
    var error by mutableStateOf<Throwable?>(null)
    internal var notice by mutableStateOf<InviteNotice?>(null)
        private set
    /** What another page says after a change, in the same toast (166). */
    private var said by mutableStateOf<String?>(null)
    var loading by mutableStateOf(false)
        private set
    private var busy = false
    /** 057 FR-010: many at once, over the whole app like the form. */
    private var bulk by mutableStateOf<BulkInvite?>(null)
    /** 057 FR-023: the guardians of one pupil when several can be invited: each one, or all. */
    private var several by mutableStateOf<Pair<String, List<InviteTarget>>?>(null)

    fun inviteMany(whom: suspend () -> com.manbitna.api.InviteMany) {
        bulk = BulkInvite(api, membershipId, whom)
    }

    /** One guardian to invite: one tap. Several: a short list. */
    fun inviteGuardians(pupil: String, guardians: List<InviteTarget>) {
        if (guardians.size == 1) tap(guardians.single()) else several = pupil to guardians
    }

    fun say(message: String) {
        notice = null
        said = message
    }

    /** Work that must outlive the page that starts it, like saving the text of a closed composer. A failure says nothing. */
    fun keep(block: suspend () -> Unit) {
        scope.launch { runCatching { block() } }
    }

    /** One tap: the role's default permissions, no dates. Without a role or an email, the form asks. */
    fun tap(target: InviteTarget) {
        if (target.role == null || target.account.state == "no_email") form = target
        else send(target, target.role)
    }

    fun send(
        target: InviteTarget,
        role: String,
        grants: List<String> = emptyList(),
        startsOn: String? = null,
        endsOn: String? = null,
        photo: String? = null,
        newEmail: String? = null,
    ) = call {
        if (newEmail != null) api.updatePersonEmail(membershipId, target.personId, newEmail)
        val (invitation, created) = api.inviteOnce(
            membershipId,
            InvitationCreate(target.personId, role, grants, startsOn, endsOn, photo),
        )
        // Undo cancels only what this tap made, never a colleague's earlier invitation.
        notice = InviteNotice(invitation.status == "queued", target.name, invitation.invitationId.takeIf { created })
        form = null
    }

    fun resend(invitationId: String, name: String) = call {
        val invitation = api.resendInvitation(membershipId, invitationId)
        notice = InviteNotice(invitation.status == "queued", name, null)
    }

    fun cancel(invitationId: String) = call {
        api.revokeInvitation(membershipId, invitationId, "cancelled by the inviter")
        notice = null
    }

    private fun call(block: suspend () -> Unit) {
        if (busy) return
        busy = true
        loading = true
        error = null
        scope.launch {
            runCatching { block() }
                .onSuccess { revision++ }
                .onFailure { error = it }
            busy = false
            loading = false
        }
    }

    /** The toast, the failure and the form, drawn once over the whole app. */
    @Composable
    fun Host(monthNames: String?, weekendDays: List<Int>) {
        Box(Modifier.fillMaxSize().navigationBarsPadding(), contentAlignment = Alignment.BottomCenter) {
            val shown = notice
            val failed = error
            if (failed != null && form == null) {
                MbToastBar(message = failureText(failed))
                LaunchedEffect(failed) { delay(6_000); error = null }
            } else if (shown != null) {
                MbToastBar(
                    message = stringResource(if (shown.queued) R.string.invite_queued_to else R.string.invite_sent_to, shown.name),
                    actionLabel = shown.undo?.let { stringResource(R.string.invite_undo) },
                    onAction = shown.undo?.let { id -> { notice = null; cancel(id) } },
                )
                LaunchedEffect(shown) { delay(6_000); notice = null }
            } else said?.let {
                MbToastBar(message = it)
                LaunchedEffect(it) { delay(6_000); said = null }
            }
        }
        form?.let { InviteSheet(it, monthNames, weekendDays) }
        several?.let { (pupil, guardians) ->
            com.manbitna.app.ui.components.MbBottomSheet(onDismiss = { several = null }, title = stringResource(R.string.invite_guardians_of, pupil)) {
                Column {
                    val noEmail = stringResource(R.string.invite_state_no_email)
                    guardians.forEach { g ->
                        com.manbitna.app.ui.components.MbListRow(
                            primary = g.name, secondary = noEmail.takeIf { g.account.state == "no_email" }, icon = R.drawable.ic_mail,
                            onClick = { several = null; tap(g) },
                        )
                    }
                    com.manbitna.app.ui.components.MbListRow(
                        primary = stringResource(R.string.invite_guardians_all), icon = R.drawable.ic_users, showDivider = false,
                        onClick = { several = null; inviteMany { com.manbitna.api.InviteMany(personIds = guardians.map { it.personId }) } },
                    )
                }
            }
        }
        bulk?.let { many -> BulkInviteSheet(many) { if (many.started) revision++; bulk = null } }
    }

    @OptIn(ExperimentalLayoutApi::class)
    @Composable
    private fun InviteSheet(target: InviteTarget, monthNames: String?, weekendDays: List<Int>) {
        val weekend = weekendDays.mapNotNull { runCatching { DayOfWeek.of(it) }.getOrNull() }.toSet()
            .ifEmpty { setOf(DayOfWeek.FRIDAY, DayOfWeek.SATURDAY) }
        val photo = remember(target) { ProfilePhotoDraft() }
        var role by rememberSaveable(target.personId) { mutableStateOf(target.role ?: "teacher") }
        var email by rememberSaveable(target.personId) { mutableStateOf("") }
        var more by rememberSaveable(target.personId) { mutableStateOf(false) }
        var grants by rememberSaveable(target.personId) { mutableStateOf(listOf<String>()) }
        var startsOn by rememberSaveable(target.personId) { mutableStateOf<String?>(null) }
        var endsOn by rememberSaveable(target.personId) { mutableStateOf<String?>(null) }
        val needsEmail = target.account.state == "no_email"
        val start = startsOn?.let(LocalDate::parse)
        val end = endsOn?.let(LocalDate::parse)
        val ordered = start == null || end == null || !end.isBefore(start)
        MbBottomSheet(
            onDismiss = { form = null; error = null },
            title = "${stringResource(R.string.invite_title)} · ${target.name}",
            footer = {
                com.manbitna.app.ui.components.MbSheetButtons(
                    confirm = stringResource(R.string.invite_submit),
                    onConfirm = {
                        send(
                            target, role, grants.filter { it in grantsFor(role) }, startsOn, endsOn,
                            photo.jpeg.takeUnless { role == "guardian" }, email.trim().takeIf { needsEmail },
                        )
                    },
                    onCancel = { form = null; error = null },
                    loading = loading,
                    enabled = ordered && !photo.loading && (!needsEmail || email.isNotBlank()),
                )
            },
        ) {
            Column(
                Modifier.heightIn(max = 480.dp).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2),
            ) {
                error?.let { Text(failureText(it)) }
                Text(stringResource(R.string.invite_role_label))
                FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s1)) {
                    INVITE_ROLES.forEach { r ->
                        FilterChip(selected = role == r, onClick = { role = r }, label = { Text(roleLabel(r)) })
                    }
                }
                if (needsEmail) {
                    MbTextField(email, { email = it }, stringResource(R.string.field_email), kind = MbFieldKind.Ltr)
                }
                MbButton(
                    text = stringResource(R.string.invite_more),
                    onClick = { more = !more },
                    variant = MbButtonVariant.Quiet,
                )
                if (more) {
                    Text(stringResource(R.string.invite_more_note))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s1)) {
                        grantsFor(role).forEach { g ->
                            FilterChip(
                                selected = g in grants,
                                onClick = { grants = if (g in grants) grants - g else grants + g },
                                label = { Text(com.manbitna.app.admin.people.permissionLabel(g)) },
                            )
                        }
                    }
                    if (role != "guardian") MbProfilePhotoPicker(photo)
                    MbDatePicker(
                        label = stringResource(R.string.android_invite_start_date),
                        value = start,
                        onChange = { startsOn = it.toString() },
                        weekendDays = weekend,
                        monthStyle = com.manbitna.app.ui.components.monthStyleOf(monthNames),
                    )
                    MbDatePicker(
                        label = stringResource(R.string.membership_end_date_label),
                        value = end,
                        onChange = { endsOn = it.toString() },
                        weekendDays = weekend,
                        monthStyle = com.manbitna.app.ui.components.monthStyleOf(monthNames),
                        error = stringResource(R.string.android_absence_error_order).takeUnless { ordered },
                    )
                }
            }
        }
    }
}

val LocalInviter = staticCompositionLocalOf<Inviter?> { null }

/** What a row, a header or a record draws for one person: nothing for someone who may not invite. */
data class InviteParts(val chip: MbDataChip? = null, val button: MbDataAction? = null, val menu: List<MbDataAction> = emptyList())

@Composable
fun rememberInviteParts(): (personId: String, name: String, account: InviteAccount?, role: String?, email: String?) -> InviteParts {
    val inviter = LocalInviter.current
    val invite = stringResource(R.string.invite_action)
    val sent = stringResource(R.string.invite_state_sent)
    val noEmail = stringResource(R.string.invite_state_no_email)
    val resend = stringResource(R.string.invite_resend)
    val cancel = stringResource(R.string.invite_revoke)
    val options = stringResource(R.string.invite_more)
    return parts@{ personId, name, account, role, email ->
        if (inviter == null || account == null) return@parts InviteParts()
        val target = InviteTarget(personId, name, account, role ?: account.role, email)
        when (account.state) {
            "sent" -> InviteParts(
                chip = MbDataChip(MbStatusKind.Late, sent),
                menu = account.invitationId?.let { id ->
                    listOf(
                        MbDataAction(resend, R.drawable.ic_mail) { inviter.resend(id, name) },
                        MbDataAction(cancel, R.drawable.ic_circle_minus, danger = true) { inviter.cancel(id) },
                    )
                }.orEmpty(),
            )
            "no_email" -> InviteParts(
                chip = MbDataChip(MbStatusKind.Neutral, noEmail),
                button = MbDataAction(invite, R.drawable.ic_mail) { inviter.form = target },
            )
            "none" -> InviteParts(
                button = MbDataAction(invite, R.drawable.ic_mail) { inviter.tap(target) },
                menu = listOf(MbDataAction(options, R.drawable.ic_pencil) { inviter.form = target }),
            )
            else -> InviteParts()
        }
    }
}

/** A record's invite, inside the person's details card (057 FR-005; 048 amendment 2026-12-30). */
@Composable
fun InviteRecordAction(
    personId: String,
    name: String,
    account: InviteAccount?,
    role: String?,
    modifier: Modifier = Modifier,
    email: String? = null,
    asCardRow: Boolean = true,
) {
    val parts = rememberInviteParts()(personId, name, account, role, email)
    if (parts.button == null && parts.chip == null) return
    val space = MbTokens.Space
    val colors = com.manbitna.app.ui.theme.LocalMbColors.current
    val type = com.manbitna.app.ui.theme.LocalMbType.current
    if (asCardRow) {
        androidx.compose.foundation.layout.Row(
            modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s3),
            Arrangement.SpaceBetween,
            androidx.compose.ui.Alignment.CenterVertically,
        ) {
            androidx.compose.foundation.layout.Row(
                horizontalArrangement = Arrangement.spacedBy(space.s2),
                verticalAlignment = androidx.compose.ui.Alignment.CenterVertically,
            ) {
                androidx.compose.foundation.text.BasicText(
                    stringResource(R.string.invite_account_column),
                    style = type.small.copy(color = colors.fg2, fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold),
                )
                val chip = parts.chip
                com.manbitna.app.ui.components.MbStatusChip(
                    kind = chip?.kind ?: MbStatusKind.Neutral,
                    label = chip?.label ?: stringResource(R.string.invite_state_none),
                )
            }
            when {
                parts.button != null -> MbButton(
                    text = stringResource(R.string.invite_action),
                    onClick = parts.button.onClick,
                    variant = MbButtonVariant.Tinted,
                    icon = parts.button.icon,
                )
                parts.menu.isNotEmpty() -> MbButton(
                    text = parts.menu.first().label,
                    onClick = parts.menu.first().onClick,
                    variant = MbButtonVariant.Secondary,
                )
            }
        }
    } else if (parts.button != null) {
        MbButton(
            text = stringResource(R.string.invite_record_action),
            onClick = parts.button.onClick,
            modifier = modifier.fillMaxWidth(),
            variant = MbButtonVariant.Tinted,
            icon = parts.button.icon,
        )
    } else if (account?.state == "sent") {
        Column(modifier) {
            Text(stringResource(R.string.invite_state_sent))
            FlowRowOfQuiet(parts.menu)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun FlowRowOfQuiet(actions: List<MbDataAction>) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
        actions.forEach { MbButton(text = it.label, onClick = it.onClick, variant = MbButtonVariant.Quiet) }
    }
}
