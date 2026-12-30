package com.manbitna.app.account

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import com.manbitna.api.AccountSession
import com.manbitna.api.Me
import com.manbitna.app.R
import com.manbitna.app.context.roleLabel
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatMoment
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.time.ZoneId

/** Sub-pages of حسابي (028 FR-032, M12), carried as the route id of `SchoolPage.Account`. */
object AccountPage {
    const val DETAILS = "details"
    const val LANGUAGE = "language"
    const val APPEARANCE = "appearance"
    const val NOTIFICATIONS = "notifications"
    const val DEVICES = "devices"
}

/** Top-bar title of an account page; the menu itself is حسابي. */
@StringRes
fun accountPageTitle(id: String?): Int = when (id) {
    AccountPage.DETAILS -> R.string.account_details
    AccountPage.LANGUAGE -> R.string.account_language
    AccountPage.APPEARANCE -> R.string.account_appearance
    AccountPage.NOTIFICATIONS -> R.string.inbox_alert_preferences
    AccountPage.DEVICES -> R.string.account_devices
    else -> R.string.nav_account
}

private val LANGUAGES = listOf(
    null to R.string.language_default,
    "ar" to R.string.language_ar,
    "fr" to R.string.language_fr,
    "en" to R.string.language_en,
)

private val APPEARANCES = listOf(
    "system" to R.string.appearance_system,
    "light" to R.string.appearance_light,
    "dark" to R.string.appearance_dark,
)

@Composable
private fun AccountColumn(modifier: Modifier, content: @Composable () -> Unit) {
    val space = LocalMbSpacing.current
    // The account scrolls, so at 200% text every action stays reachable (015 FR-034).
    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) { content() }
}

/**
 * حسابي as a menu (028 FR-032, M12): one card of rows, each opening its own page, then sign out.
 * The top bar names the page, so there is no second heading and no form here.
 */
@Composable
fun AccountScreen(
    me: Me,
    onOpen: (String) -> Unit,
    onSignOut: () -> Unit,
    modifier: Modifier = Modifier,
    sessionCount: Int? = null,
    /** 051 FR-006: a teacher's own record «بياناتي», under the person. */
    onOwnRecord: (() -> Unit)? = null,
) {
    AccountColumn(modifier) {
        MbListCard {
            onOwnRecord?.let {
                MbListRow(primary = stringResource(R.string.android_own_staff_record), icon = R.drawable.ic_id_card, chevron = true, onClick = it)
            }
            MbListRow(
                primary = stringResource(R.string.account_details), secondary = me.email,
                icon = R.drawable.ic_user, chevron = true, onClick = { onOpen(AccountPage.DETAILS) },
            )
            MbListRow(
                primary = stringResource(R.string.account_language),
                secondary = stringResource(LANGUAGES.firstOrNull { it.first == me.preferredLanguage }?.second ?: R.string.language_default),
                icon = R.drawable.ic_globe, chevron = true, onClick = { onOpen(AccountPage.LANGUAGE) },
            )
            MbListRow(
                primary = stringResource(R.string.account_appearance),
                secondary = stringResource(APPEARANCES.firstOrNull { it.first == me.appearance }?.second ?: R.string.appearance_system),
                icon = R.drawable.ic_moon, chevron = true, onClick = { onOpen(AccountPage.APPEARANCE) },
            )
            MbListRow(
                primary = stringResource(R.string.inbox_alert_preferences),
                icon = R.drawable.ic_bell, chevron = true, onClick = { onOpen(AccountPage.NOTIFICATIONS) },
            )
            MbListRow(
                primary = stringResource(R.string.account_devices),
                secondary = sessionCount?.let { pluralStringResource(R.plurals.account_sessions_count, it, it) },
                icon = R.drawable.ic_phone, chevron = true, showDivider = false, onClick = { onOpen(AccountPage.DEVICES) },
            )
        }
        MbButton(stringResource(R.string.action_sign_out), onSignOut, variant = MbButtonVariant.Secondary, size = MbButtonSize.Wide)
    }
}

/** بياناتي: the sign-in email, then the person's name and role in each school, read only (FR-032). */
@Composable
fun AccountDetailsPage(me: Me, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    AccountColumn(modifier) {
        MbListCard {
            MbListRow(primary = stringResource(R.string.account_email), secondary = me.email, showDivider = false)
        }
        if (me.memberships.isNotEmpty()) {
            BasicText(stringResource(R.string.account_details_schools), style = type.heading.copy(color = colors.fg))
            MbListCard {
                me.memberships.forEachIndexed { i, m ->
                    MbListRow(
                        primary = m.personName,
                        secondary = "${roleLabel(m.role, m.formOfAddress)} · ${m.school.nameAr}",
                        showDivider = i < me.memberships.lastIndex,
                    )
                }
            }
        }
        BasicText(stringResource(R.string.account_details_note), style = type.small.copy(color = colors.fg2))
    }
}

/**
 * One preference as a choice list that saves on tap (FR-032). The selection is what the account holds, so a
 * refused save leaves the previous choice selected; the outcome shows on this page.
 */
@Composable
private fun PreferenceChoicePage(
    legend: String,
    options: List<MbOption>,
    selectedId: String,
    errorTitle: String?,
    onSelect: (String) -> Unit,
    modifier: Modifier,
) {
    var requested by rememberSaveable { mutableStateOf<String?>(null) }
    AccountColumn(modifier) {
        MbListCard {
            Column(Modifier.padding(LocalMbSpacing.current.s4)) {
                MbRadioGroup(options, selectedId, onSelect = { requested = it; onSelect(it) }, legend = legend)
            }
        }
        when {
            requested == null -> {}
            errorTitle != null -> MbBanner(MbBannerKind.Error, errorTitle)
            requested == selectedId -> MbBanner(MbBannerKind.Success, stringResource(R.string.account_preferences_saved))
        }
    }
}

@Composable
fun AccountLanguagePage(
    me: Me,
    errorTitle: String?,
    onSave: (language: String?, appearance: String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    PreferenceChoicePage(
        legend = stringResource(R.string.account_language),
        options = LANGUAGES.map { (code, res) -> MbOption(code ?: "", stringResource(res)) },
        selectedId = me.preferredLanguage ?: "",
        errorTitle = errorTitle,
        onSelect = { id -> onSave(id.ifEmpty { null }, me.appearance) },
        modifier = modifier,
    )
}

@Composable
fun AccountAppearancePage(
    me: Me,
    errorTitle: String?,
    onSave: (language: String?, appearance: String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    PreferenceChoicePage(
        legend = stringResource(R.string.account_appearance),
        options = APPEARANCES.map { (mode, res) -> MbOption(mode, stringResource(res)) },
        selectedId = me.appearance,
        errorTitle = errorTitle,
        onSelect = { mode -> onSave(me.preferredLanguage, mode) },
        modifier = modifier,
    )
}

/** As the web account page: an app session is named by its app; a browser keeps its own label unless it is the bare "web". */
@Composable
private fun sessionName(s: AccountSession): String {
    val label = s.deviceLabel?.trim().orEmpty()
    return when {
        s.client == "android" -> stringResource(R.string.account_session_client_android)
        s.client == "ios" -> stringResource(R.string.account_session_client_ios)
        label.isNotEmpty() && label != "web" -> label
        else -> stringResource(R.string.account_session_client_web)
    }
}

/**
 * الأجهزة المتصلة: the account's live sessions, this device first (015 FR-016), and sign out of every device
 * behind a confirmation (015 FR-017).
 */
@Composable
fun AccountDevicesPage(
    load: suspend () -> List<AccountSession>,
    language: String,
    monthNames: String?,
    timezone: String?,
    onSignOutAll: () -> Unit,
    modifier: Modifier = Modifier,
    signOutAllUnconfirmed: Boolean = false,
) {
    var sessions by rememberKept("devices") { mutableStateOf<List<AccountSession>?>(null) }
    var failure by rememberKept("devices-failure") { mutableStateOf<Throwable?>(null) }
    var attempt by rememberKept("devices-attempt") { mutableIntStateOf(0) }
    var confirm by rememberSaveable { mutableStateOf(false) }
    LoadEffect("devices", attempt, failed = { failure != null }) {
        failure = null
        runCatching { load() }.onSuccess { sessions = it }.onFailure { if (it is kotlinx.coroutines.CancellationException) throw it; failure = it }
    }
    val zone = timezone ?: ZoneId.systemDefault().id
    val digits = LocalMbDigits.current
    AccountColumn(modifier) {
        val list = sessions
        when {
            failure != null -> MbBanner(
                MbBannerKind.Error, failureText(failure!!),
                actionLabel = stringResource(R.string.sync_retry), onAction = { attempt++ },
            )
            list == null -> MbSkeleton(rows = 3)
            else -> {
                BasicText(
                    pluralStringResource(R.plurals.account_sessions_count, list.size, list.size),
                    style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2),
                )
                MbListCard {
                    list.forEachIndexed { i, s ->
                        MbListRow(
                            primary = sessionName(s),
                            secondary = s.lastSeenAt.takeIf { it.isNotEmpty() }?.let {
                                "${stringResource(R.string.account_session_last_seen)}: ${formatMoment(it, zone, language, monthNames, digits)}"
                            },
                            icon = R.drawable.ic_phone,
                            trailing = if (s.isCurrent) {
                                { MbStatusChip(MbStatusKind.Present, stringResource(R.string.account_session_current), showIcon = false) }
                            } else null,
                            showDivider = i < list.lastIndex,
                        )
                    }
                }
            }
        }
        if (signOutAllUnconfirmed) MbBanner(MbBannerKind.Error, stringResource(R.string.offline_signout_all_unconfirmed))
        MbButton(
            stringResource(R.string.action_sign_out_all), { confirm = true },
            variant = MbButtonVariant.DangerFill, size = MbButtonSize.Wide,
        )
    }
    if (confirm) {
        MbDialog(
            title = stringResource(R.string.action_sign_out_all),
            body = stringResource(R.string.account_sign_out_all_confirm),
            confirmLabel = stringResource(R.string.action_confirm),
            onConfirm = { confirm = false; onSignOutAll() },
            onDismiss = { confirm = false },
            destructive = true,
        )
    }
}
