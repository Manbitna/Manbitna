package com.manbitna.app.home.family

import android.graphics.BitmapFactory
import android.util.Base64
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.AttendanceCardDto
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.isRetryable
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlin.math.floor

@Composable
internal fun AttendanceCardDialog(api: AttendanceApi, onClose: () -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    var card by remember(api) { mutableStateOf<AttendanceCardDto?>(null) }
    var problem by remember(api) { mutableStateOf<ApiProblem?>(null) }
    var attempt by remember(api) { mutableIntStateOf(0) }
    LaunchedEffect(api, attempt) {
        problem = null
        try {
            card = api.getMyAttendanceCard()
        } catch (e: ProblemException) {
            problem = e.problem
        }
    }
    Dialog(onDismissRequest = onClose) {
        Column(
            modifier = Modifier.fillMaxWidth().mbCard()
                .verticalScroll(rememberScrollState()).padding(space.s4),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            BasicText(stringResource(R.string.attendance_card_my), style = type.heading.copy(color = colors.fg))
            val shown = card
            val failure = problem
            when {
                shown != null -> {
                    BasicText(shown.schoolName, style = type.body.copy(color = colors.fg))
                    val portrait = remember(shown.photo) {
                        shown.photo?.let { encoded ->
                            runCatching {
                                val bytes = Base64.decode(encoded, Base64.DEFAULT)
                                BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
                            }.getOrNull()
                        }
                    }
                    if (portrait != null) {
                        Image(
                            bitmap = portrait,
                            contentDescription = null,
                            contentScale = ContentScale.Crop,
                            modifier = Modifier.size(56.dp).clip(CircleShape),
                        )
                    }
                    BasicText(shown.studentName, style = type.bodyStrong.copy(color = colors.fg))
                    AttendanceCardQr(shown.qrRows)
                    BasicText(stringResource(R.string.attendance_card_show_hint), style = type.small.copy(color = colors.fg2))
                }
                failure != null -> {
                    val unavailable = failure.status == 404
                    MbBanner(
                        kind = MbBannerKind.Warning,
                        text = if (unavailable) stringResource(R.string.attendance_card_not_available) else problemText(failure),
                        actionLabel = if (failure.isRetryable) stringResource(R.string.sync_retry) else null,
                        onAction = if (failure.isRetryable) ({ attempt++ }) else null,
                    )
                }
                else -> MbSkeleton(rows = 2)
            }
            MbButton(stringResource(R.string.action_close), onClose, variant = MbButtonVariant.Quiet)
        }
    }
}

@Composable
private fun AttendanceCardQr(rows: List<String>) {
    val description = stringResource(R.string.attendance_card_qr)
    Canvas(
        Modifier.widthIn(max = 300.dp).fillMaxWidth().aspectRatio(1f)
            .semantics { contentDescription = description },
    ) {
        drawRect(Color.White)
        val module = floor(size.width / (rows.size + 8))
        val offset = floor((size.width - rows.size * module) / 2)
        rows.forEachIndexed { y, row ->
            row.forEachIndexed { x, pixel ->
                if (pixel == '1') {
                    drawRect(Color.Black, Offset(offset + x * module, offset + y * module), Size(module, module))
                }
            }
        }
    }
}
