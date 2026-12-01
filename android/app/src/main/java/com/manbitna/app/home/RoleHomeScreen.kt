package com.manbitna.app.home

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.Home
import com.manbitna.api.HomeSection
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.MembershipContext
import com.manbitna.api.ProblemException
import com.manbitna.app.R
import com.manbitna.app.ui.theme.MbTokens

enum class AdminDestination {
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
 * Staff role home screen for director, administrator, teacher, and finance officer
 * (feature 001 T050; FR-012, FR-017, FR-025).
 *
 * Sections come directly from `GET /m/{membershipId}/home`, so sensitive areas without grants
 * are never shown. School administration shortcuts appear only when `manage_roles` is held.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun StaffRoleHomeScreen(
    api: ManbitnaApi,
    context: MembershipContext,
    onOpenAdmin: (AdminDestination) -> Unit,
    modifier: Modifier = Modifier,
) {
    var home by remember(context.membershipId) { mutableStateOf<Home?>(null) }
    var loading by remember(context.membershipId) { mutableStateOf(true) }
    var error by remember(context.membershipId) { mutableStateOf<String?>(null) }

    LaunchedEffect(context.membershipId) {
        loading = true
        error = null
        runCatching { api.home(context.membershipId) }
            .onSuccess { home = it }
            .onFailure { err -> error = (err as? ProblemException)?.problem?.title ?: err.message }
        loading = false
    }

    val canManageSchool = context.role == "director" || "manage_roles" in context.permissions

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        if (canManageSchool) {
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

        if (loading) {
            item(key = "loading") { CircularProgressIndicator() }
        }
        error?.let { msg ->
            item(key = "error") {
                Text(text = msg, color = MaterialTheme.colorScheme.error)
            }
        }
        val sections = home?.sections.orEmpty()
        items(sections, key = { it.id }) { section ->
            SectionCard(section)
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

@Composable
internal fun SectionCard(section: HomeSection, onClick: (() -> Unit)? = null) {
    val cardMod = if (onClick != null) {
        Modifier.fillMaxWidth().clickable(onClick = onClick)
    } else {
        Modifier.fillMaxWidth()
    }
    Card(modifier = cardMod) {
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
                section.items.forEach { item ->
                    val label = item["name"]?.toString()?.trim('"')
                        ?: item["name_ar"]?.toString()?.trim('"')
                        ?: item["group_name"]?.toString()?.trim('"')
                        ?: item.toString()
                    Text(
                        text = label,
                        style = MaterialTheme.typography.bodyLarge,
                        modifier = Modifier.padding(vertical = MbTokens.Space.s1),
                    )
                }
            }
        }
    }
}
