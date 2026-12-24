package com.manbitna.app.extrasessions

import com.manbitna.app.followup.LocalRows
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataPhase
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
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
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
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
internal fun ExtraSessionTypesScreen(api: SchedulingApi, source: QueueSource, onBack: (() -> Unit)?, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val scope = rememberCoroutineScope()
    var types by rememberKept("extra-types", api) { mutableStateOf<List<SessionType>?>(null) }
    var failure by rememberKept("extra-types-failure") { mutableStateOf<Throwable?>(null) }
    var problem by remember { mutableStateOf<ApiProblem?>(null) }
    var attempt by rememberKept("extra-types-attempt") { mutableIntStateOf(0) }
    var busy by remember { mutableStateOf(false) }
    var state by rememberSaveable { mutableStateOf(MbDataViewState()) }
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
        val hidden = stringResource(R.string.extra_types_hidden)
        val hide = stringResource(R.string.extra_types_hide)
        val show = stringResource(R.string.extra_types_show)
        LocalRows(
            source, "/extra-session-types/print", stringResource(R.string.extra_types_title), stringResource(R.string.extra_types_empty),
            rows = types.orEmpty().map { t ->
                MbDataRow(
                    t.id, t.label,
                    chip = if (t.active) null else MbDataChip(MbStatusKind.Neutral, hidden),
                    menu = listOf(MbDataAction(if (t.active) hide else show, if (t.active) R.drawable.ic_x else R.drawable.ic_check) {
                        if (!busy) change { api.changeExtraSessionType(t.id, active = !t.active) }
                    }),
                )
            },
            modifier = Modifier.weight(1f),
            phase = when {
                failure != null -> MbDataPhase.Failed
                types == null -> MbDataPhase.Loading
                else -> MbDataPhase.Ready
            },
            onRetry = { attempt++ },
            state = state,
            onState = { state = it },
            header = {
                Column(Modifier.padding(vertical = space.s3), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                    BasicText(stringResource(R.string.extra_types_lead), style = type.body.copy(color = colors.fg2))
                    problem?.takeIf { editing == null }?.let { MbBanner(MbBannerKind.Error, problemText(it), onClose = { problem = null }) }
                    MbButton(
                        stringResource(R.string.extra_types_add), { label = ""; problem = null; editing = "" },
                        variant = MbButtonVariant.Secondary, icon = R.drawable.ic_plus,
                    )
                }
            },
            onOpen = { id -> label = types?.firstOrNull { it.id == id }?.label.orEmpty(); problem = null; editing = id },
        )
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
