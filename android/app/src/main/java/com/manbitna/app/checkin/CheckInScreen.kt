package com.manbitna.app.checkin

import com.manbitna.app.ui.timeRange
import androidx.activity.compose.BackHandler
import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.compose.ui.platform.LocalContext
import com.manbitna.app.R
import com.manbitna.app.api.RecentScanDto
import com.manbitna.app.api.ScanChoiceDto
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.LocalMbShell
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.launch

/**
 * What a register scanner says about its register before the camera opens (028 M05): who and when, and the late
 * context. [late] is the sentence for an ended class, already worded for the alert deadline; null when the class is on.
 */
data class ScanContext(val group: String, val whenText: String, val room: String?, val late: String?)

/** The scanner's words for the late context: no alert is promised or denied before the deadline (FR-027). */
@Composable
fun lateContext(endTime: String, pastAlertDeadline: Boolean): String =
    stringResource(if (pastAlertDeadline) R.string.scan_late_no_alert else R.string.scan_late, isolate(LocalMbDigits.current.format(endTime)))

/** Scan student cards at the entrance (context null) or in one register, and show each result (027, 028 M05). */
@Composable
fun CheckInScreen(
    vm: CheckInViewModel,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    context: ScanContext? = null,
    /** After a result the register or Home refreshes from the school; called on every accepted scan. */
    onAccepted: () -> Unit = {},
    /** 061: the office's paper sheets, read by the same camera; null when the person may not. */
    paper: com.manbitna.app.api.PaperApi? = null,
    onSheet: (String) -> Unit = {},
    /** The way on without a camera: the day's registers at the entrance, the register itself in a class. */
    onManual: () -> Unit = onBack,
) {
    val app = LocalContext.current
    val scope = rememberCoroutineScope()
    var problem by remember { mutableStateOf<CameraProblem?>(null) }
    var front by rememberSaveable { mutableStateOf(false) }
    var twoCameras by remember { mutableStateOf(false) }
    var retry by remember { mutableIntStateOf(0) }
    val isRoot = onBack === LocalMbShell.current.rootBack
    if (!isRoot) BackHandler(onBack = onBack)
    var found by remember { mutableStateOf<com.manbitna.app.api.PaperSheet?>(null) }
    var unknown by remember { mutableStateOf(false) }
    LaunchedEffect(vm) { vm.loadRecent() }
    // The camera stops with the app; what the last scan showed does not wait for the person's return.
    androidx.lifecycle.compose.LifecycleEventEffect(androidx.lifecycle.Lifecycle.Event.ON_STOP) { vm.clear() }
    // Back from the phone's settings with the camera allowed: it starts (028 FR-010).
    androidx.lifecycle.compose.LifecycleResumeEffect(Unit) {
        if (problem == CameraProblem.Denied && ContextCompat.checkSelfPermission(app, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) problem = null
        onPauseOrDispose { }
    }
    ScanContent(
        entrance = context == null,
        context = context,
        state = vm.state,
        recent = vm.recent,
        recentCount = vm.recentCount,
        cameraProblem = problem,
        twoCameras = twoCameras,
        onBack = onBack,
        onSwitchCamera = { front = !front },
        onRetryCamera = { retry++ },
        onOpenSettings = { app.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", app.packageName, null))) },
        onManual = onManual,
        onChoose = { scope.launch { vm.choose(it) } },
        onDismiss = vm::dismiss,
        onReconcile = { scope.launch { vm.reconcile(); onAccepted() } },
        modifier = modifier,
        hint = if (paper != null) R.string.paper_scan_hint else R.string.scan_frame_hint,
        sheet = {
            if (unknown) MbBanner(MbBannerKind.Error, stringResource(R.string.paper_error_unknown))
            found?.let { com.manbitna.app.paper.PaperFoundCard(it) { onSheet(it.id) } }
        },
        camera = {
            CameraPreview(
                active = vm.capturing && problem != CameraProblem.Missing,
                onCode = { code ->
                    if (paper != null && com.manbitna.app.paper.isSheetCode(code)) {
                        scope.launch {
                            found = runCatching { paper.resolve(code).sheet }.getOrNull()
                            unknown = found == null
                        }
                    } else {
                        found = null
                        unknown = false
                        scope.launch { vm.scanned(code); onAccepted() }
                    }
                },
                onProblem = { problem = it },
                useFront = front,
                onCameras = { twoCameras = it },
                retry = retry,
            )
        },
    )
}

/** The stateless scanner screen: the camera is a slot, so a snapshot shows every state without one. */
@Composable
fun ScanContent(
    entrance: Boolean,
    context: ScanContext?,
    state: CheckInState,
    recent: List<RecentScanDto>,
    recentCount: Int,
    cameraProblem: CameraProblem?,
    twoCameras: Boolean,
    onBack: () -> Unit,
    onSwitchCamera: () -> Unit,
    onRetryCamera: () -> Unit,
    onOpenSettings: () -> Unit,
    onManual: () -> Unit,
    onChoose: (ScanChoiceDto) -> Unit,
    onDismiss: () -> Unit,
    onReconcile: () -> Unit,
    modifier: Modifier = Modifier,
    hint: Int = R.string.scan_frame_hint,
    /** 061: what a sheet's code found, under the camera. */
    sheet: @Composable () -> Unit = {},
    camera: @Composable () -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(if (entrance) R.string.scan_entrance_title else R.string.scan_class_title),
            subtitle = null,
            onBack = onBack,
        )
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            context?.let {
                MbListCard {
                    MbListRow(it.group, secondary = listOfNotNull(it.whenText, it.room).joinToString(" · "), showDivider = false)
                }
                it.late?.let { text -> MbBanner(kind = MbBannerKind.Info, text = text) }
            }
            // The frame: the camera inside four corners, nothing recorded. A refused camera has none (FR-010).
            if (cameraProblem != CameraProblem.Denied) Box(Modifier.fillMaxWidth().height(CAMERA_HEIGHT).clip(RoundedCornerShape(space.radiusCard)).background(colors.fg)) {
                if (cameraProblem == null || cameraProblem == CameraProblem.Failed) camera()
                val corner = colors.onMain
                Canvas(Modifier.fillMaxSize().padding(space.s6)) {
                    val len = size.minDimension / 6
                    val stroke = Stroke(width = 4.dp.toPx())
                    for ((x, y, dx, dy) in listOf(
                        listOf(0f, 0f, 1f, 1f), listOf(size.width, 0f, -1f, 1f),
                        listOf(0f, size.height, 1f, -1f), listOf(size.width, size.height, -1f, -1f),
                    )) {
                        drawLine(corner, Offset(x, y), Offset(x + dx * len, y), stroke.width)
                        drawLine(corner, Offset(x, y), Offset(x, y + dy * len), stroke.width)
                    }
                }
                BasicText(
                    stringResource(hint),
                    Modifier.align(androidx.compose.ui.Alignment.BottomCenter).padding(space.s3),
                    style = type.caption.copy(color = colors.onMain),
                )
            }
            when (cameraProblem) {
                CameraProblem.Denied -> {
                    MbBanner(MbBannerKind.Warning, stringResource(if (entrance) R.string.scan_camera_denied_entrance else R.string.scan_camera_denied))
                    com.manbitna.app.ui.components.MbButtonRow { button ->
                        MbButton(
                            stringResource(if (entrance) R.string.scan_open_registers else R.string.scan_manual_fallback),
                            onManual, button, variant = MbButtonVariant.Secondary,
                        )
                        MbButton(stringResource(R.string.scan_open_settings), onOpenSettings, button)
                    }
                }
                CameraProblem.Missing -> MbBanner(MbBannerKind.Warning, stringResource(R.string.scan_camera_missing))
                CameraProblem.Failed -> {
                    MbBanner(MbBannerKind.Error, stringResource(R.string.scan_camera_failed))
                    MbButton(stringResource(R.string.scan_retry), onRetryCamera, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary)
                }
                null -> if (twoCameras) {
                    MbButton(stringResource(R.string.scan_camera_switch), onSwitchCamera, Modifier.fillMaxWidth(), variant = MbButtonVariant.Quiet, icon = R.drawable.ic_refresh_cw)
                }
            }
            sheet()
            // Ready for a card only with a camera to read it.
            if (state != CheckInState.Ready || cameraProblem == null) {
                Column(Modifier.semantics { liveRegion = LiveRegionMode.Polite }) { ScanResult(state, onReconcile) }
            }
            if (state !is CheckInState.Revoked) Recent(entrance, recent, recentCount)
            if (cameraProblem != CameraProblem.Denied) MbButton(stringResource(R.string.scan_stop), onBack, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary, size = MbButtonSize.Wide)
        }
    }
    (state as? CheckInState.Choose)?.let { choose ->
        MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.scan_result_choose)) {
            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                BasicText(
                    stringResource(if (choose.stale) R.string.scan_result_stale else R.string.scan_choose_body),
                    style = type.body.copy(color = colors.fg),
                )
                choose.studentName?.let { BasicText(it, style = type.bodyStrong.copy(color = colors.fg)) }
                MbListCard {
                    choose.choices.forEachIndexed { i, c ->
                        MbListRow(
                            c.group,
                            secondary = listOfNotNull(c.teacher, c.room, timeRange(clock(c.startsAt), clock(c.endsAt), LocalMbDigits.current)).joinToString(" · "),
                            chevron = true, showDivider = i < choose.choices.lastIndex, onClick = { onChoose(c) },
                        )
                    }
                }
                MbButton(stringResource(R.string.scan_choice_dismiss), onDismiss, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary)
            }
        }
    }
}

@Composable
private fun ScanResult(state: CheckInState, onReconcile: () -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    when (state) {
        CheckInState.Ready -> BasicText(stringResource(R.string.scan_next_ready), style = type.body.copy(color = colors.fg2))
        CheckInState.Sending -> BasicText(stringResource(R.string.check_in_sending), style = type.body.copy(color = colors.fg))
        CheckInState.Unavailable -> MbBanner(MbBannerKind.Warning, stringResource(R.string.check_in_unavailable))
        CheckInState.Revoked -> MbBanner(MbBannerKind.Error, stringResource(R.string.scan_result_not_authorised))
        is CheckInState.Failed -> MbBanner(MbBannerKind.Error, problemText(state.problem))
        CheckInState.Uncertain -> Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
            MbBanner(MbBannerKind.Warning, stringResource(R.string.scan_pending))
            MbButton(stringResource(R.string.scan_reconcile), onReconcile, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary)
        }
        is CheckInState.Choose -> Unit
        is CheckInState.Answered -> {
            val good = state.outcome == "accepted"
            val kind = when (state.outcome) {
                "accepted" -> MbBannerKind.Success
                "already_recorded", "already_taken" -> MbBannerKind.Info
                else -> MbBannerKind.Warning
            }
            // Name and register only for results that identify the pupil; a refusal names nobody (M05).
            val who = listOfNotNull(state.studentName, state.target?.group).joinToString(" · ")
            Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
                if (who.isNotEmpty() && (good || kind == MbBannerKind.Info)) BasicText(who, style = type.bodyStrong.copy(color = colors.fg))
                MbBanner(kind, stringResource(outcomeText(state.outcome)))
            }
        }
    }
}

@Composable
private fun Recent(entrance: Boolean, recent: List<RecentScanDto>, count: Int) {
    val space = LocalMbSpacing.current
    MbSectionHeader(stringResource(if (entrance) R.string.scan_recent_title else R.string.scan_recent_title_class), horizontalPadding = 0.dp)
    if (recent.isEmpty()) {
        BasicText(stringResource(R.string.scan_recent_empty), style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg2))
        return
    }
    BasicText(
        stringResource(R.string.scan_recent_count, count),
        style = LocalMbType.current.caption.copy(color = LocalMbColors.current.fg2),
        modifier = Modifier.padding(bottom = space.s1),
    )
    MbListCard {
        recent.forEachIndexed { i, r ->
            MbListRow(r.studentName, secondary = listOfNotNull(r.group, clock(r.at)).joinToString(" · "), showDivider = i < recent.lastIndex)
        }
    }
}

/** "09:05" from an RFC 3339 moment, as the server wrote it (the school's offset). */
internal fun clock(moment: String): String = runCatching { java.time.OffsetDateTime.parse(moment).toLocalTime().toString().take(5) }.getOrDefault(moment)

private val CAMERA_HEIGHT = 300.dp

internal fun outcomeText(outcome: String): Int = when (outcome) {
    "accepted" -> R.string.scan_result_accepted
    "already_recorded", "already_taken" -> R.string.scan_result_recorded
    "not_on_roster" -> R.string.scan_result_not_on_roster
    "closed" -> R.string.scan_result_closed
    "no_session" -> R.string.scan_result_no_session
    "disabled" -> R.string.scan_result_disabled
    "not_authorised" -> R.string.scan_result_not_authorised
    else -> R.string.scan_result_invalid
}

/** المسح of the bottom bar: the entrance scanner, new on every school or identity change. */
@Composable
fun EntranceScanPage(
    api: com.manbitna.app.api.AttendanceApi,
    identity: Any,
    onSignInExpired: () -> Unit,
    onBack: () -> Unit,
    onRegisters: () -> Unit,
    modifier: Modifier = Modifier,
    paper: com.manbitna.app.api.PaperApi? = null,
    onSheet: (String) -> Unit = {},
) {
    val vm = remember(api, identity) { CheckInViewModel(api, null, onSignInExpired) }
    CheckInScreen(vm, onBack, modifier, onManual = onRegisters, paper = paper, onSheet = onSheet)
}
