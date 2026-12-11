package com.manbitna.app.checkin

import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import com.manbitna.app.R
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBandTitle
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbHeaderBand
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.launch

/** Opens a scanner and answers with the text of a code, or says scanning is not possible. */
typealias CodeScanner = (context: Context, onCode: (String) -> Unit, onUnavailable: () -> Unit) -> Unit

/** The scan screen of Play services: it holds the camera, so the app asks for no permission. */
val playServicesScanner: CodeScanner = { context, onCode, onUnavailable ->
    runCatching {
        val options = GmsBarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).build()
        GmsBarcodeScanning.getClient(context, options).startScan()
            .addOnSuccessListener { code -> code.rawValue?.let(onCode) }
            // Closing the scanner is a cancel, not a failure.
            .addOnFailureListener { onUnavailable() }
    }.onFailure { onUnavailable() }
}

/** The student's check-in (020 FR-005, FR-009): scan, then one sentence saying what happened. */
@Composable
fun CheckInScreen(vm: CheckInViewModel, onBack: () -> Unit, modifier: Modifier = Modifier, scanner: CodeScanner = playServicesScanner) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    LaunchedEffect(vm) { vm.open() }
    BackHandler(onBack = onBack)
    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbHeaderBand {
            Row(verticalAlignment = Alignment.CenterVertically) {
                MbBandButton(R.drawable.ic_arrow_left, stringResource(R.string.action_back), onClick = onBack)
                MbBandTitle(stringResource(R.string.check_in_scan), Modifier.padding(horizontal = space.s3))
            }
        }
        Column(Modifier.fillMaxWidth().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            val state = vm.state
            when (state) {
                CheckInState.Ready -> Unit
                CheckInState.Sending -> {
                    BasicText(stringResource(R.string.check_in_sending), style = type.body.copy(color = colors.fg))
                    MbSkeleton(rows = 1)
                }
                CheckInState.Queued -> MbBanner(kind = MbBannerKind.Info, text = stringResource(R.string.check_in_queued))
                CheckInState.Unavailable -> MbBanner(kind = MbBannerKind.Warning, text = stringResource(R.string.check_in_unavailable))
                is CheckInState.Failed -> MbBanner(kind = MbBannerKind.Error, text = problemText(state.problem))
                is CheckInState.Answered -> {
                    state.groupLabel?.let { BasicText(it, style = type.bodyStrong.copy(color = colors.fg)) }
                    val accepted = state.outcome == "accepted" || state.outcome == "already_recorded"
                    MbBanner(kind = if (accepted) MbBannerKind.Info else MbBannerKind.Warning, text = stringResource(outcomeText(state.outcome)))
                }
            }
            if (state != CheckInState.Sending) {
                MbButton(
                    text = stringResource(if (state == CheckInState.Ready) R.string.check_in_scan else R.string.check_in_again),
                    onClick = { scanner(context, { code -> scope.launch { vm.scanned(code) } }, vm::unavailable) },
                    size = MbButtonSize.Wide,
                )
            }
        }
    }
}

internal fun outcomeText(outcome: String): Int = when (outcome) {
    "accepted" -> R.string.check_in_outcome_accepted
    "already_recorded" -> R.string.check_in_outcome_already_recorded
    "already_taken" -> R.string.check_in_outcome_already_taken
    "not_on_roster" -> R.string.check_in_outcome_not_on_roster
    "expired" -> R.string.check_in_outcome_expired
    "not_in_charge" -> R.string.check_in_outcome_not_in_charge
    "closed" -> R.string.check_in_outcome_closed
    "disabled" -> R.string.check_in_outcome_disabled
    else -> R.string.check_in_outcome_invalid
}
