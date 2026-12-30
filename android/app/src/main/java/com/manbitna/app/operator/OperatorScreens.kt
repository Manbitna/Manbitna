package com.manbitna.app.operator

import com.manbitna.app.ui.schoolDates
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.MembershipContext
import com.manbitna.api.OperatorAccess
import com.manbitna.api.OperatorMember
import com.manbitna.api.ProblemException
import com.manbitna.app.R
import com.manbitna.app.context.roleLabel
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.MbTokens
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

@Composable
private fun levelLabel(level: String): String =
    stringResource(if (level == "read") R.string.support_level_read else R.string.support_level_act)

/** The bar every screen of a support session wears (053 FR-006): who, what, since when, and the ways out. */
@Composable
fun SupportBar(context: MembershipContext, onSwitch: () -> Unit, onEnd: () -> Unit, modifier: Modifier = Modifier) {
    val support = context.support ?: return
    val dates = schoolDates()
    val since = "${dates.day(support.openedAt.take(10))} ${isolate(dates.digits.format(support.openedAt.drop(11).take(5)))}"
    val who = context.personName
    var confirming by remember { mutableStateOf(false) }
    Surface(color = MaterialTheme.colorScheme.errorContainer, modifier = modifier.fillMaxWidth()) {
        Column(Modifier.statusBarsPadding().padding(horizontal = MbTokens.Space.s4, vertical = MbTokens.Space.s2)) {
            Text(
                "${context.school.nameAr} · " +
                    stringResource(R.string.support_bar_as, who, levelLabel(support.level), since),
                style = MaterialTheme.typography.bodySmall,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                TextButton(onClick = onSwitch) { Text(stringResource(R.string.support_bar_switch)) }
                TextButton(onClick = { confirming = true }) { Text(stringResource(R.string.support_bar_end)) }
            }
        }
    }
    if (confirming) {
        MbDialog(
            title = stringResource(R.string.support_end),
            body = stringResource(R.string.support_end_body),
            confirmLabel = stringResource(R.string.support_end),
            onConfirm = { confirming = false; onEnd() },
            onDismiss = { confirming = false },
            destructive = true,
        )
    }
}

/**
 * What a signed-in account with no school sees when it is an operator's (053 T029): the open
 * accesses, then who to be. [fallback] is what anyone else with no school sees. Accesses are
 * opened on the web console.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OperatorScreen(
    api: ManbitnaApi,
    onEnter: (token: String, membershipId: String) -> Unit,
    onSignOut: () -> Unit,
    fallback: @Composable () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var accesses by remember { mutableStateOf<List<OperatorAccess>?>(null) }
    var notOperator by remember { mutableStateOf(false) }
    var chosen by remember { mutableStateOf<OperatorAccess?>(null) }
    var members by remember { mutableStateOf<List<OperatorMember>>(emptyList()) }
    var search by remember { mutableStateOf("") }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    var attempt by remember { mutableStateOf(0) }

    suspend fun <T> ask(call: suspend () -> T): T? = try {
        failure = null
        call()
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        if ((e as? ProblemException)?.problem?.status == 403) notOperator = true else failure = e
        null
    }

    LaunchedEffect(attempt) { ask { api.operatorAccesses() }?.let { accesses = it } }
    LaunchedEffect(chosen, search, attempt) {
        val access = chosen ?: return@LaunchedEffect
        if (search.isNotEmpty()) delay(300)
        ask { api.operatorMembers(access.accessId, search.trim()) }?.let { members = it }
    }

    if (notOperator) {
        fallback()
        return
    }
    if (accesses == null && failure == null) return

    fun enter(access: OperatorAccess, membershipId: String?) = scope.launch {
        ask { api.enterAccess(access.accessId, membershipId) }?.let { onEnter(it.token, it.membershipId) }
    }

    val access = chosen
    if (access != null) BackHandler { chosen = null; search = ""; members = emptyList() }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(access?.schoolNameAr ?: stringResource(R.string.ops_access_title)) },
                actions = { TextButton(onClick = onSignOut) { Text(stringResource(R.string.action_sign_out)) } },
            )
        },
    ) { padding ->
        LazyColumn(
            Modifier.fillMaxSize().padding(padding).padding(horizontal = MbTokens.Space.s4),
            contentPadding = PaddingValues(vertical = MbTokens.Space.s4),
            verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
        ) {
            failure?.let { error ->
                item {
                    MbBanner(MbBannerKind.Error, failureText(error), actionLabel = stringResource(R.string.dv_retry), onAction = { attempt++ })
                }
            }
            if (access == null) {
                if (accesses?.isEmpty() == true) item { Text(stringResource(R.string.ops_access_app_empty)) }
                items(accesses.orEmpty(), key = { it.accessId }) { a ->
                    Card(Modifier.fillMaxWidth().clickable { chosen = a }) {
                        Column(Modifier.padding(MbTokens.Space.s4)) {
                            Text(a.schoolNameAr, style = MaterialTheme.typography.titleMedium)
                            Text("${levelLabel(a.level)} · ${a.reason}", style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                }
            } else {
                item {
                    Column(verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3)) {
                        MbButton(stringResource(R.string.ops_access_as_support), { enter(access, null) })
                        OutlinedTextField(
                            value = search,
                            onValueChange = { search = it },
                            label = { Text(stringResource(R.string.ops_access_search)) },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
                items(members, key = { it.membershipId }) { m ->
                    Card(Modifier.fillMaxWidth().clickable { enter(access, m.membershipId) }) {
                        Column(Modifier.padding(MbTokens.Space.s4)) {
                            Text(m.name, style = MaterialTheme.typography.titleMedium)
                            val note = when {
                                m.status == "invited" -> stringResource(R.string.ops_access_member_invited)
                                !m.hasAccount -> stringResource(R.string.ops_access_member_no_account)
                                else -> null
                            }
                            Text(listOfNotNull(roleLabel(m.role), note).joinToString(" · "), style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                }
            }
        }
    }
}
