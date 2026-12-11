package com.manbitna.app.attendance

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import com.manbitna.app.R
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.api.CheckInDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBandTitle
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbHeaderBand
import java.time.OffsetDateTime
import kotlinx.coroutines.delay

/** The code to show at [serverNowMs], or null outside the scan window. */
internal fun checkInCodeAt(key: CheckInDto, sessionId: String, serverNowMs: Long): String? {
    val opens = OffsetDateTime.parse(key.windowOpensAt).toInstant().toEpochMilli()
    val closes = OffsetDateTime.parse(key.windowClosesAt).toInstant().toEpochMilli()
    if (serverNowMs < opens || serverNowMs >= closes) return null
    return CheckInCode.phone(key.phoneKey, sessionId, key.teacherMembershipId, Math.floorDiv(serverNowMs, 1000L))
}

/** The teacher's changing code (020 FR-001 to FR-004). It works offline once the register is open. */
@Composable
fun ShowCodeScreen(vm: RegisterViewModel, reg: RegisterViewDto, onHide: () -> Unit, modifier: Modifier = Modifier) {
    val key = reg.checkIn ?: return
    val code by produceState<String?>(null, key) {
        val step = CheckInCode.STEP_SECONDS * 1000
        while (true) {
            val now = System.currentTimeMillis() + vm.clockOffsetMs
            value = checkInCodeAt(key, reg.session.id, now)
            delay(step - Math.floorMod(now, step))
        }
    }
    LaunchedEffect(reg.session.id) {
        while (true) {
            vm.refreshCheckIns()
            delay(CheckInCode.STEP_SECONDS * 1000)
        }
    }
    // A screen that sleeps hides the code from the class.
    val view = LocalView.current
    DisposableEffect(view) {
        view.keepScreenOn = true
        onDispose { view.keepScreenOn = false }
    }
    BackHandler(onBack = onHide)
    ShowCodeContent(
        title = reg.session.group.label,
        time = "${reg.session.startTime}–${reg.session.endTime}",
        code = code,
        checkedIn = reg.roster.count { it.source?.startsWith("check_in") == true },
        offline = vm.checkInOffline,
        onHide = onHide,
        modifier = modifier,
    )
}

@Composable
fun ShowCodeContent(
    title: String,
    time: String,
    code: String?,
    checkedIn: Int,
    offline: Boolean,
    onHide: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    Column(modifier.fillMaxSize().background(colors.bg).verticalScroll(rememberScrollState())) {
        MbHeaderBand {
            Row(verticalAlignment = Alignment.CenterVertically) {
                MbBandButton(R.drawable.ic_arrow_left, stringResource(R.string.action_back), onClick = onHide)
                MbBandTitle(title, Modifier.padding(horizontal = space.s3))
            }
        }
        Column(
            Modifier.fillMaxWidth().padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            BasicText(isolate(digits.format(time)), style = type.bodyStrong.copy(color = colors.fg))
            if (code == null) {
                MbBanner(kind = MbBannerKind.Info, text = stringResource(R.string.check_in_closed))
            } else {
                val rows = remember(code) { CheckInCode.matrix(code) }
                val label = stringResource(R.string.check_in_hint)
                // Black on white in both themes: scanners need the contrast. The matrix carries its quiet zone.
                Canvas(Modifier.fillMaxWidth().aspectRatio(1f).background(Color.White).semantics { contentDescription = label }) {
                    val cell = size.width / rows.size
                    rows.forEachIndexed { y, row ->
                        row.forEachIndexed { x, dark ->
                            // Half a pixel over, so neighbouring squares leave no seam.
                            if (dark) drawRect(Color.Black, Offset(x * cell, y * cell), Size(cell + 0.5f, cell + 0.5f))
                        }
                    }
                }
                BasicText(label, style = type.caption.copy(color = colors.fg2, textAlign = TextAlign.Center))
            }
            BasicText(
                pluralStringResource(R.plurals.check_in_count, checkedIn, checkedIn, isolate(digits.format(checkedIn))),
                style = type.bodyStrong.copy(color = colors.fg),
            )
            if (offline) MbBanner(kind = MbBannerKind.Info, text = stringResource(R.string.offline_banner))
            MbButton(text = stringResource(R.string.check_in_hide), onClick = onHide, size = MbButtonSize.Wide)
        }
    }
}
