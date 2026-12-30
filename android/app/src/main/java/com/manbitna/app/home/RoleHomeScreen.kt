package com.manbitna.app.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.Home
import com.manbitna.api.HomeSection
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.MembershipContext
import com.manbitna.app.R
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.timeRange
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate
import kotlinx.coroutines.CancellationException

enum class AdminDestination {
    Employees,
    Settings,
    Campuses,
    People,
    Grants,
    Audit,
    Support,
}

@Composable
fun sectionTitle(id: String): String = stringResource(
    when (id) {
        "todays_groups" -> R.string.section_todays_groups
        "uncovered_sessions" -> R.string.section_uncovered_sessions
        "missing_registers" -> R.string.section_missing_registers
        "notices" -> R.string.section_notices
        "balances" -> R.string.section_authorised_balances
        "enrolment_queue" -> R.string.section_enrolment_queue
        "timetable" -> R.string.section_timetable
        "cover_desk" -> R.string.section_cover_desk
        "office_inbox" -> R.string.section_office_inbox
        "next_session" -> R.string.section_next_session
        "registers_due" -> R.string.section_registers_due
        "todays_classes" -> R.string.section_todays_classes
        "my_attendance" -> R.string.section_my_attendance
        "children" -> R.string.section_child_chooser
        "due_instalments" -> R.string.section_due_instalments
        "receipts" -> R.string.section_receipts
        "open_pay_records" -> R.string.section_open_pay_records
        else -> R.string.home_title
    },
)

@Composable
fun sectionEmptyText(id: String): String = stringResource(
    when (id) {
        "todays_groups" -> R.string.empty_todays_groups
        "uncovered_sessions" -> R.string.empty_uncovered_sessions
        "missing_registers" -> R.string.empty_missing_registers
        "notices" -> R.string.empty_notices
        "balances" -> R.string.empty_authorised_balances
        "enrolment_queue" -> R.string.empty_enrolment_queue
        "timetable" -> R.string.empty_timetable
        "cover_desk" -> R.string.empty_cover_desk
        "office_inbox" -> R.string.empty_office_inbox
        "next_session" -> R.string.empty_next_session
        "registers_due" -> R.string.empty_registers_due
        "todays_classes" -> R.string.empty_todays_classes
        "my_attendance" -> R.string.empty_my_attendance
        "children" -> R.string.empty_child_chooser
        "due_instalments" -> R.string.empty_due_instalments
        "receipts" -> R.string.empty_receipts
        "open_pay_records" -> R.string.empty_open_pay_records
        else -> R.string.status_none
    },
)

/**
 * Staff role home screen for director, administrator, finance officer and operator
 * (feature 001 T050; FR-012, FR-017, FR-025; 015 FR-039).
 *
 * Sections come directly from `GET /m/{membershipId}/home`, so sensitive areas without grants
 * are never shown. Classes read as group, time and room. An item the app cannot read, and a
 * failed request, produce a translated sentence, never the object or the exception text.
 * School administration shortcuts appear only when the role may use the administration APIs
 * (an office role that holds `manage_roles`), so no button leads to a refusal.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun StaffRoleHomeScreen(
    api: ManbitnaApi,
    context: MembershipContext,
    onOpenAdmin: (AdminDestination) -> Unit,
    modifier: Modifier = Modifier,
    workShortcuts: (@Composable () -> Unit)? = null,
) {
    var home by rememberKept("staff-home", context.membershipId) { mutableStateOf<Home?>(null) }
    var loading by rememberKept("staff-home-loading", context.membershipId) { mutableStateOf(true) }
    var failure by rememberKept("staff-home-failure", context.membershipId) { mutableStateOf<Throwable?>(null) }
    var attempt by rememberKept("staff-home-attempt", context.membershipId) { mutableStateOf(0) }

    LoadEffect("staff-home", context.membershipId, attempt, failed = { failure != null }) {
        loading = true
        failure = null
        try {
            home = api.home(context.membershipId)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
        loading = false
    }

    val canManageSchool = (context.role == "director" || context.role == "administrator") &&
        "manage_roles" in context.permissions
    val canViewEmployees = context.role == "director" || context.role == "administrator"

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        workShortcuts?.let { shortcuts ->
            item(key = "work-shortcuts") { Column(Modifier.fillMaxWidth()) { shortcuts() } }
        }
        if (canManageSchool || canViewEmployees) {
            item(key = "admin-shortcuts") {
                Card(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(MbTokens.Space.s4)) {
                        Text(
                            text = stringResource(R.string.admin_title),
                            style = MaterialTheme.typography.titleMedium,
                        )
                        Spacer(Modifier.height(MbTokens.Space.s2))
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2),
                            verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2),
                        ) {
                            if (canViewEmployees) {
                                AssistChip(
                                    onClick = { onOpenAdmin(AdminDestination.Employees) },
                                    label = { Text(stringResource(R.string.employees_directory_title)) },
                                )
                            }
                            if (canManageSchool) {
                                AssistChip(
                                    onClick = { onOpenAdmin(AdminDestination.People) },
                                    label = { Text(stringResource(R.string.admin_nav_people)) },
                                )
                                AssistChip(
                                    onClick = { onOpenAdmin(AdminDestination.Settings) },
                                    label = { Text(stringResource(R.string.admin_nav_settings)) },
                                )
                                AssistChip(
                                    onClick = { onOpenAdmin(AdminDestination.Campuses) },
                                    label = { Text(stringResource(R.string.admin_nav_campuses)) },
                                )
                                AssistChip(
                                    onClick = { onOpenAdmin(AdminDestination.Grants) },
                                    label = { Text(stringResource(R.string.admin_nav_grants)) },
                                )
                                AssistChip(
                                    onClick = { onOpenAdmin(AdminDestination.Audit) },
                                    label = { Text(stringResource(R.string.admin_nav_audit)) },
                                )
                                AssistChip(
                                    onClick = { onOpenAdmin(AdminDestination.Support) },
                                    label = { Text(stringResource(R.string.admin_nav_support)) },
                                )
                            }
                        }
                    }
                }
            }
        }

        if (loading && home == null) {
            item(key = "loading") { MbSkeleton(rows = 3) }
        }
        failure?.let { error ->
            item(key = "error") {
                MbBanner(
                    kind = MbBannerKind.Error,
                    text = failureText(error),
                    actionLabel = stringResource(R.string.sync_retry),
                    onAction = { attempt++ },
                )
            }
        }
        val sections = home?.sections.orEmpty()
        items(sections, key = { it.id }) { section ->
            HomeSectionCard(section, context.settings.monthNames)
        }
        item(key = "endorsement") {
            Spacer(Modifier.height(MbTokens.Space.s2))
            Text(
                text = stringResource(R.string.provider_endorsement),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

/** A home section: its title, then readable rows, or its empty sentence. */
@Composable
internal fun HomeSectionCard(section: HomeSection, monthNames: String?) {
    val read = remember(section) { readHomeItems(section.items) }
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    Card(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(MbTokens.Space.s4)) {
            Text(text = sectionTitle(section.id), style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(MbTokens.Space.s2))
            if (section.items.isEmpty()) {
                Text(
                    text = sectionEmptyText(section.id),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            } else {
                read.items.forEach { item ->
                    when (item) {
                        is HomeItem.Session -> {
                            val when_ = buildList {
                                item.date?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
                                    ?.let { add(formatDayDate(it, language, monthNames, digits)) }
                                add(timeRange(item.start, item.end, digits))
                            }.joinToString(" · ")
                            val where = listOfNotNull(item.room, item.teacher).joinToString(" · ")
                            Column(Modifier.fillMaxWidth().padding(vertical = MbTokens.Space.s1)) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2),
                                ) {
                                    BasicText(
                                        item.group,
                                        modifier = Modifier.weight(1f),
                                        style = type.bodyStrong.copy(color = colors.fg),
                                    )
                                    if (item.cancelled) {
                                        MbStatusChip(MbStatusKind.Neutral, stringResource(R.string.schedule_chip_cancelled))
                                    }
                                }
                                BasicText(
                                    listOf(when_, where).filter { it.isNotEmpty() }.joinToString(" · "),
                                    style = type.small.copy(color = colors.fg2),
                                )
                            }
                        }
                        is HomeItem.Person -> Column(Modifier.fillMaxWidth().padding(vertical = MbTokens.Space.s1)) {
                            BasicText(item.name, style = type.bodyStrong.copy(color = colors.fg))
                            item.detail?.let { BasicText(isolate(digits.format(it)), style = type.small.copy(color = colors.fg2)) }
                        }
                    }
                }
                if (read.unreadable > 0) {
                    Text(
                        text = stringResource(R.string.android_home_unreadable),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}
