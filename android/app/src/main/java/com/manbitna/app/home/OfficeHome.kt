package com.manbitna.app.home

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.manbitna.api.MembershipContext
import com.manbitna.app.R
import com.manbitna.app.api.HomeSummary
import com.manbitna.app.api.OfficeApi
import com.manbitna.app.api.Target
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBandChip
import com.manbitna.app.ui.components.MbBandMeta
import com.manbitna.app.ui.components.MbBandTitle
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbHeaderBand
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Where a server-named [Target] opens in the app, or null when the app has no such screen (the caller
 * then opens the page on the web, as the contract allows).
 */
internal fun routeFor(target: Target): SchoolRoute? = when (target.screen) {
    "cover_desk" -> SchoolRoute(SchoolPage.CoverDesk)
    "outstanding_registers" -> SchoolRoute(SchoolPage.Outstanding)
    "students" -> SchoolRoute(SchoolPage.Students)
    "guardians" -> SchoolRoute(SchoolPage.Guardians)
    "notice" -> target.id?.let { SchoolRoute(SchoolPage.Inbox, it) }
    "notice_recipients" -> target.id?.let { SchoolRoute(SchoolPage.Inbox, com.manbitna.app.inbox.STATUS_PREFIX + it) }
    "inbox_drafts" -> SchoolRoute(SchoolPage.Inbox)
    "staff_directory" -> SchoolRoute(SchoolPage.Staff)
    "office_today" -> SchoolRoute(SchoolPage.Today)
    "absent_today" -> SchoolRoute(SchoolPage.AbsentPupils)
    "groups" -> SchoolRoute(SchoolPage.Groups)
    "group" -> target.id?.let { SchoolRoute(SchoolPage.GroupDetail, it) }
    "enrol_student" -> SchoolRoute(SchoolPage.Enrol)
    "tuition_follow_up" -> SchoolRoute(SchoolPage.Tuition)
    "payer" -> target.id?.let { SchoolRoute(SchoolPage.TuitionPayer, it) }
    "student" -> target.id?.let { SchoolRoute(SchoolPage.StudentRecord, it) }
    "guardian" -> target.id?.let { SchoolRoute(SchoolPage.GuardianRecord, it) }
    "staff_member" -> target.id?.let { SchoolRoute(SchoolPage.StaffDetail, it) }
    else -> null
}

/**
 * The office home (012 US1, FR-044 to FR-051; 022 FR-005, FR-006): the school-colour band with the
 * logo, the greeting and the quick actions, then the blocks the server sent. A block the viewer may not
 * see is not in the payload, so it is not drawn. The page asks again every `refreshSeconds` while it is
 * on screen, and when the app comes back.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun OfficeHomeScreen(
    office: OfficeApi,
    context: MembershipContext,
    logo: @Composable () -> Unit,
    onMenu: (() -> Unit)?,
    onSwitch: (() -> Unit)?,
    onOpen: (SchoolRoute) -> Unit,
    allows: (SchoolPage) -> Boolean,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val androidContext = LocalContext.current
    val scope = rememberCoroutineScope()
    var summary by remember(context.membershipId) { mutableStateOf<HomeSummary?>(null) }
    var failure by remember(context.membershipId) { mutableStateOf<Throwable?>(null) }
    var attempt by remember(context.membershipId) { mutableIntStateOf(0) }
    var remindNote by remember { mutableStateOf<String?>(null) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle

    LaunchedEffect(context.membershipId, attempt, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
                try {
                    summary = office.homeSummary()
                    failure = null
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (error: Exception) {
                    failure = error
                }
                delay((summary?.refreshSeconds ?: 300) * 1000L)
            }
        }
    }

    val open: (Target) -> Unit = { target ->
        val route = routeFor(target)
        if (route != null && allows(route.page)) onOpen(route)
        else if (target.webPath.isNotEmpty()) {
            val base = Uri.parse(context.officeWebUrl)
            val uri = Uri.Builder().scheme(base.scheme).encodedAuthority(base.encodedAuthority).encodedPath(target.webPath).build()
            runCatching { androidContext.startActivity(Intent(Intent.ACTION_VIEW, uri)) }
        }
    }
    val reminded = stringResource(R.string.home_remind_submitted)
    val remind: (String) -> Unit = { sessionId ->
        scope.launch {
            remindNote = try {
                office.remind(sessionId)
                null
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                reminded
            }
            attempt++
        }
    }

    val current = summary
    val date = current?.date?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
    LazyColumn(modifier.fillMaxSize().background(colors.bg)) {
        item(key = "band") {
            MbHeaderBand {
                Row(
                    Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(space.s3),
                ) {
                    Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) { logo() }
                    Column(Modifier.weight(1f)) {
                        MbBandMeta(context.school.nameAr, maxLines = 1)
                        MbBandMeta(roleLabelFor(context), maxLines = 1)
                    }
                    onSwitch?.let { MbBandButton(R.drawable.ic_refresh_cw, stringResource(R.string.nav_switch_context), it) }
                    onMenu?.let { MbBandButton(R.drawable.ic_menu, stringResource(R.string.nav_label), it) }
                }
                val hour = current?.now?.take(2)?.toIntOrNull()
                val key = if (hour != null && hour >= 14) R.string.home_greeting_evening else R.string.home_greeting_morning
                MbBandTitle(stringResource(key, context.personName), Modifier.padding(top = space.s3))
                Row(Modifier.padding(top = space.s2), horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                    date?.let { MbBandMeta(formatDayDate(it, language, context.settings.monthNames, digits), maxLines = 1) }
                    current?.now?.let { MbBandChip(stringResource(R.string.home_now, isolate(digits.format(it))), R.drawable.ic_clock) }
                }
                if (current != null && current.quickActions.isNotEmpty()) {
                    FlowRow(
                        Modifier.padding(top = space.s3),
                        horizontalArrangement = Arrangement.spacedBy(space.s2),
                        verticalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        current.quickActions.forEach { action ->
                            BandAction(
                                text = stringResource(if (action.id == "enrol_student") R.string.home_action_enrol else R.string.home_action_new_notice),
                                icon = if (action.id == "enrol_student") R.drawable.ic_user_plus else R.drawable.ic_bell,
                                primary = action.primary,
                                onClick = { open(action.target) },
                            )
                        }
                    }
                }
            }
        }
        item(key = "pad") { Box(Modifier.padding(top = space.s3)) }
        failure?.let { error ->
            item(key = "error") {
                MbBanner(
                    kind = MbBannerKind.Error,
                    text = failureText(error),
                    modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
                    actionLabel = stringResource(R.string.sync_retry),
                    onAction = { attempt++ },
                )
            }
        }
        if (current == null && failure == null) {
            item(key = "loading") { MbSkeleton(rows = 4, modifier = Modifier.padding(space.s4)) }
        }
        remindNote?.let { note ->
            item(key = "remind") {
                MbBanner(MbBannerKind.Info, note, Modifier.padding(horizontal = space.s4, vertical = space.s2), onClose = { remindNote = null })
            }
        }
        if (current != null) {
            val padded = Modifier.padding(horizontal = space.s4, vertical = space.s2)
            current.decisions?.let { decisions ->
                item(key = "decisions") {
                    MbDecisionList(
                        decisions, current.calm, open, remind, padded,
                        calmDetail = if (current.uncoveredNone) stringResource(R.string.home_decision_uncovered_none) else null,
                    )
                }
            }
            if (current.info.isNotEmpty()) {
                item(key = "info") {
                    Column(padded, verticalArrangement = Arrangement.spacedBy(space.s2)) {
                        current.info.forEach { MbInfoLine(it, open) }
                    }
                }
            }
            current.attendance?.let { item(key = "marks") { MbTodayMarks(it, open, padded) } }
            current.timeline?.let { item(key = "timeline") { MbTimeline(it, open, padded) } }
            current.groups?.let { item(key = "groups") { MbGroupTiles(it, open, padded) } }
            current.lastNotice?.let { item(key = "notice") { MbLastNotice(it, open, padded) } }
            current.fees?.let { item(key = "fees") { MbFeesBlock(it, context.settings.currency, open, padded) } }
        }
        item(key = "end") { Box(Modifier.padding(bottom = space.s8)) }
    }
}

@Composable
private fun roleLabelFor(context: MembershipContext): String =
    com.manbitna.app.context.roleLabel(context.role, context.person?.formOfAddress)

/** A quick action on the band: the filled one in the accent colour, the other outlined (012 FR-044). */
@Composable
private fun BandAction(text: String, icon: Int, primary: Boolean, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)
    Row(
        Modifier
            .defaultMinSize(minHeight = 48.dp)
            .clip(shape)
            .background(if (primary) colors.second else colors.onMain.copy(alpha = 0.12f))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        val on = if (primary) colors.ink else colors.onMain
        Icon(painterResource(icon), contentDescription = null, tint = on, modifier = Modifier.size(18.dp))
        BasicText(text, style = LocalMbType.current.bodyStrong.copy(color = on))
    }
}
