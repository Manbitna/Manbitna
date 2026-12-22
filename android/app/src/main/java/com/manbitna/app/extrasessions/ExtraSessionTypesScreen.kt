package com.manbitna.app.extrasessions

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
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
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SessionType
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

internal const val TYPE_LABEL_MAX = 40

/** A type name the contract accepts: 1 to 40 characters once trimmed. */
internal fun typeLabelValid(label: String): Boolean = label.trim().length in 1..TYPE_LABEL_MAX

/**
 * «أنواع الحصص الإضافية» (FR-005a): every type with `all=true`, rename, add, hide and show. The 1-to-12 rule is the
 * server's (`extra_types_limit`), shown as it answers.
 */
@Composable
internal fun ExtraSessionTypesScreen(api: SchedulingApi, onBack: (() -> Unit)?, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val scope = rememberCoroutineScope()
    var types by rememberKept("extra-types", api) { mutableStateOf<List<SessionType>?>(null) }
    var failure by rememberKept("extra-types-failure") { mutableStateOf<Throwable?>(null) }
    var problem by remember { mutableStateOf<ApiProblem?>(null) }
    var attempt by rememberKept("extra-types-attempt") { mutableIntStateOf(0) }
    var busy by remember { mutableStateOf(false) }
    // The sheet edits one type (its id) or a new one (""); null is closed.
    var editing by remember { mutableStateOf<String?>(null) }
    var label by rememberScreenDraft("extra-type-label") { mutableStateOf("") }

    LoadEffect("extra-types", api, attempt, failed = { failure != null }) {
        failure = null
        try {
            types = api.listExtraSessionTypes(all = true)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
    }

    fun change(call: suspend () -> Unit) {
        scope.launch {
            busy = true
            problem = null
            try {
                call()
                editing = null
                attempt++
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (refused: ProblemException) {
                problem = refused.problem
            } finally {
                busy = false
            }
        }
    }

    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(title = stringResource(R.string.extra_types_title), onBack = onBack)
        Column(
            Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            BasicText(stringResource(R.string.extra_types_lead), style = type.body.copy(color = colors.fg2))
            problem?.takeIf { editing == null }?.let { MbBanner(MbBannerKind.Error, problemText(it), onClose = { problem = null }) }
            val loaded = types
            when {
                failure != null -> MbEmptyState(text = failureText(failure!!), actionLabel = stringResource(R.string.sync_retry), onAction = { attempt++ })
                loaded == null -> MbSkeleton(rows = 5)
                else -> MbListCard {
                    loaded.forEachIndexed { i, t ->
                        MbListRow(
                            primary = t.label,
                            trailing = {
                                Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                                    if (!t.active) MbStatusChip(MbStatusKind.Neutral, stringResource(R.string.extra_types_hidden), showIcon = false)
                                    MbButton(
                                        stringResource(if (t.active) R.string.extra_types_hide else R.string.extra_types_show),
                                        { change { api.changeExtraSessionType(t.id, active = !t.active) } },
                                        variant = MbButtonVariant.Quiet,
                                        enabled = !busy,
                                    )
                                }
                            },
                            showDivider = i < loaded.lastIndex,
                            onClick = { label = t.label; problem = null; editing = t.id },
                        )
                    }
                }
            }
            MbButton(
                stringResource(R.string.extra_types_add),
                { label = ""; problem = null; editing = "" },
                Modifier.fillMaxWidth(),
                MbButtonVariant.Secondary,
                icon = R.drawable.ic_plus,
            )
        }
    }
    editing?.let { id ->
        MbBottomSheet(
            onDismiss = { editing = null },
            title = stringResource(if (id.isEmpty()) R.string.extra_types_add else R.string.extra_types_rename),
        ) {
            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                problem?.let { MbBanner(MbBannerKind.Error, problemText(it)) }
                MbTextField(
                    label,
                    { label = it },
                    stringResource(R.string.extra_types_label),
                    error = stringResource(R.string.extra_error_label_length).takeIf { label.isNotEmpty() && !typeLabelValid(label) },
                )
                MbButton(
                    stringResource(R.string.extra_types_save),
                    {
                        val text = label.trim()
                        change { if (id.isEmpty()) api.addExtraSessionType(text) else api.changeExtraSessionType(id, label = text) }
                    },
                    Modifier.fillMaxWidth(),
                    loading = busy,
                    enabled = typeLabelValid(label),
                )
            }
        }
    }
}
