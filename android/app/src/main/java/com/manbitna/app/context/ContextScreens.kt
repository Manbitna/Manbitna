package com.manbitna.app.context

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.annotation.StringRes
import com.manbitna.api.MembershipContext
import com.manbitna.api.MembershipSummary
import com.manbitna.app.R
import com.manbitna.app.ui.theme.MbTokens

/**
 * Localised role title that agrees with the person (012 FR-019): feminine when their form of
 * address is `f`, the masculine form otherwise, including when it has not been set.
 */
@Composable
fun roleLabel(role: String, formOfAddress: String? = null): String = stringResource(roleTitleRes(role, formOfAddress))

/** The platform operator has no school person record, so its title stays as is. */
@StringRes
fun roleTitleRes(role: String, formOfAddress: String?): Int {
    val feminine = formOfAddress == "f"
    return when (role) {
        "director" -> if (feminine) R.string.role_director_gendered_female else R.string.role_director_gendered_male
        "administrator" -> if (feminine) R.string.role_administrator_gendered_female else R.string.role_administrator_gendered_male
        "teacher" -> if (feminine) R.string.role_teacher_gendered_female else R.string.role_teacher_gendered_male
        "student" -> if (feminine) R.string.role_student_gendered_female else R.string.role_student_gendered_male
        "guardian" -> if (feminine) R.string.role_guardian_gendered_female else R.string.role_guardian_gendered_male
        "finance_officer" -> if (feminine) R.string.role_finance_officer_gendered_female else R.string.role_finance_officer_gendered_male
        else -> R.string.role_operator
    }
}

/**
 * Header always showing the current school and role (FR-013), with a one-tap context switcher
 * button so switching contexts takes at most two taps (SC-004).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SchoolRoleTopBar(
    context: MembershipContext,
    hasMultipleMemberships: Boolean,
    onSwitchContext: () -> Unit,
    onOpenAccount: () -> Unit,
    onBack: (() -> Unit)? = null,
    logo: (@Composable () -> Unit)? = null,
) {
    TopAppBar(
        colors = TopAppBarDefaults.topAppBarColors(
            containerColor = MaterialTheme.colorScheme.surface,
            titleContentColor = MaterialTheme.colorScheme.onSurface,
        ),
        navigationIcon = {
            if (onBack != null) {
                IconButton(onClick = onBack) {
                    Icon(
                        painter = painterResource(R.drawable.ic_arrow_right),
                        contentDescription = stringResource(R.string.action_back),
                    )
                }
            }
        },
        title = {
            Row(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2),
                verticalAlignment = Alignment.CenterVertically) {
                logo?.invoke()
                Column {
                    Text(
                        text = context.school.nameAr,
                        style = MaterialTheme.typography.titleMedium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = roleLabel(context.role, context.person?.formOfAddress),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.primary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        },
        actions = {
            if (hasMultipleMemberships) {
                TextButton(onClick = onSwitchContext) {
                    Text(stringResource(R.string.context_switch))
                }
            }
            IconButton(onClick = onOpenAccount) {
                Icon(
                    painter = painterResource(R.drawable.ic_user),
                    contentDescription = stringResource(R.string.nav_account),
                )
            }
        },
    )
}

/** Explicit context chooser across roles and schools (feature 001 T068; FR-014). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ContextChooserScreen(
    memberships: List<MembershipSummary>,
    activeMembershipId: String?,
    onSelect: (String) -> Unit,
    onSignOut: () -> Unit,
    /** The signed-in person's form of address (same person in every membership, FR-019). */
    formOfAddress: String? = null,
    errorTitle: String? = null,
) {
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.choose_title)) },
                actions = {
                    TextButton(onClick = onSignOut) {
                        Text(stringResource(R.string.action_sign_out))
                    }
                },
            )
        },
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(MbTokens.Space.s4),
        ) {
            Text(
                text = stringResource(R.string.choose_intro),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(MbTokens.Space.s4))
            errorTitle?.let { Text(it, color = MaterialTheme.colorScheme.error) }
            if (memberships.isEmpty()) {
                Text(text = stringResource(R.string.choose_empty), style = MaterialTheme.typography.bodyLarge)
            } else {
                LazyColumn(verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3)) {
                    items(memberships, key = { it.membershipId }) { m ->
                        Card(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onSelect(m.membershipId) },
                        ) {
                            Column(modifier = Modifier.padding(MbTokens.Space.s4)) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Text(
                                        text = m.school.nameAr,
                                        style = MaterialTheme.typography.titleMedium,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.weight(1f),
                                    )
                                    if (m.membershipId == activeMembershipId) {
                                        Text(
                                            text = stringResource(R.string.context_current),
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.primary,
                                        )
                                    }
                                }
                                Spacer(Modifier.height(MbTokens.Space.s1))
                                Text(
                                    text = "${roleLabel(m.role, formOfAddress)} · ${m.personName}",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
