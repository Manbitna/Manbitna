package com.manbitna.app.home.family

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.ChildSummary
import com.manbitna.api.Home
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.MembershipContext
import com.manbitna.api.ProblemException
import com.manbitna.app.R
import com.manbitna.app.home.SectionCard
import com.manbitna.app.ui.theme.MbTokens

/**
 * Guardian home: child chooser backed by `GET /m/{membershipId}/children` (verified links only)
 * and the selected child's space (feature 001 T063; US3, FR-015).
 */
@Composable
fun GuardianHomeScreen(
    api: ManbitnaApi,
    context: MembershipContext,
    modifier: Modifier = Modifier,
) {
    var children by remember(context.membershipId) { mutableStateOf<List<ChildSummary>>(emptyList()) }
    var selectedChild by remember(context.membershipId) { mutableStateOf<ChildSummary?>(null) }
    var loading by remember(context.membershipId) { mutableStateOf(true) }
    var error by remember(context.membershipId) { mutableStateOf<String?>(null) }

    LaunchedEffect(context.membershipId) {
        loading = true
        error = null
        runCatching { api.children(context.membershipId) }
            .onSuccess { children = it }
            .onFailure { err -> error = (err as? ProblemException)?.problem?.title ?: err.message }
        loading = false
    }

    val child = selectedChild
    if (child != null) {
        ChildSpaceScreen(child = child, onBack = { selectedChild = null }, modifier = modifier)
        return
    }

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        item(key = "title") {
            Text(
                text = stringResource(R.string.section_child_chooser),
                style = MaterialTheme.typography.titleMedium,
            )
        }
        if (loading) {
            item(key = "loading") { CircularProgressIndicator() }
        }
        error?.let { msg ->
            item(key = "error") { Text(text = msg, color = MaterialTheme.colorScheme.error) }
        }
        if (!loading && error == null && children.isEmpty()) {
            item(key = "empty") {
                Card(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        text = stringResource(R.string.empty_child_chooser),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(MbTokens.Space.s4),
                    )
                }
            }
        }
        items(children, key = { it.studentId }) { item ->
            Card(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { selectedChild = item },
            ) {
                Column(modifier = Modifier.padding(MbTokens.Space.s4)) {
                    Text(text = item.name, style = MaterialTheme.typography.titleMedium)
                    if (item.status.isNotBlank()) {
                        Spacer(Modifier.height(MbTokens.Space.s1))
                        Text(
                            text = item.status,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
        item(key = "endorsement") {
            Text(
                text = stringResource(R.string.provider_endorsement),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun ChildSpaceScreen(
    child: ChildSummary,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        item(key = "header") {
            TextButton(onClick = onBack) {
                Text(stringResource(R.string.action_back))
            }
            Text(text = child.name, style = MaterialTheme.typography.headlineMedium)
        }
        item(key = "attendance") {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(MbTokens.Space.s4)) {
                    Text(stringResource(R.string.section_child_attendance), style = MaterialTheme.typography.titleMedium)
                    Spacer(Modifier.height(MbTokens.Space.s2))
                    Text(
                        stringResource(R.string.empty_child_attendance),
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
        item(key = "notices") {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(MbTokens.Space.s4)) {
                    Text(stringResource(R.string.section_child_notices), style = MaterialTheme.typography.titleMedium)
                    Spacer(Modifier.height(MbTokens.Space.s2))
                    Text(
                        stringResource(R.string.empty_child_notices),
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
        if (child.isPayer) {
            item(key = "statement") {
                Card(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(MbTokens.Space.s4)) {
                        Text(stringResource(R.string.section_child_statement), style = MaterialTheme.typography.titleMedium)
                        Spacer(Modifier.height(MbTokens.Space.s2))
                        Text(
                            stringResource(R.string.empty_child_statement),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
    }
}

/**
 * Student home: today's classes, class notices and published attendance (feature 001 T063; US3).
 */
@Composable
fun StudentHomeScreen(
    api: ManbitnaApi,
    context: MembershipContext,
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

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        if (loading) {
            item(key = "loading") { CircularProgressIndicator() }
        }
        error?.let { msg ->
            item(key = "error") { Text(text = msg, color = MaterialTheme.colorScheme.error) }
        }
        items(home?.sections.orEmpty(), key = { it.id }) { section ->
            SectionCard(section)
        }
        item(key = "endorsement") {
            Text(
                text = stringResource(R.string.provider_endorsement),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}
