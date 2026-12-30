package com.manbitna.app.ui

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

/**
 * Shared call sheet (002 T065, FR-011, SC-004; reused by feature 004 for absence contact):
 * displays the guardian's relationship and name BEFORE dialling, renders the number in an LTR
 * isolate with verification state, and opens the phone dialler with [Intent.ACTION_DIAL] (never
 * `ACTION_CALL`, no `CALL_PHONE` permission).
 *
 * [onBeforeDial] runs immediately before opening the dialler so feature 004 can log the contact
 * attempt without coupling 002 to 004.
 */
@Composable
fun MbCallSheet(
    guardianName: String,
    relationshipLabel: String,
    phoneE164: String,
    phoneDisplay: String,
    phoneVerified: Boolean,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    onBeforeDial: (() -> Unit)? = null,
    onDial: ((Intent) -> Unit)? = null,
) {
    val context = LocalContext.current
    val launchDial = onDial ?: { intent: Intent -> context.startActivity(intent) }

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.call_sheet_title),
        modifier = modifier,
    ) {
        MbCallSheetContent(
            guardianName = guardianName,
            relationshipLabel = relationshipLabel,
            phoneE164 = phoneE164,
            phoneDisplay = phoneDisplay,
            phoneVerified = phoneVerified,
            onDismiss = onDismiss,
            onBeforeDial = onBeforeDial,
            onDial = launchDial,
        )
    }
}

/** Testable inner content of [MbCallSheet] (also usable inside Compose unit/UI tests). */
@Composable
fun MbCallSheetContent(
    guardianName: String,
    relationshipLabel: String,
    phoneE164: String,
    phoneDisplay: String,
    phoneVerified: Boolean,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    onBeforeDial: (() -> Unit)? = null,
    onDial: (Intent) -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val whoLine = stringResource(R.string.call_sheet_who, relationshipLabel, guardianName)
    val callAria = stringResource(R.string.call_action_aria, guardianName)

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = space.s4, vertical = space.s2),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        BasicText(
            text = whoLine,
            style = type.heading.copy(color = colors.fg),
        )
        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
            BasicText(
                text = phoneDisplay,
                style = type.title.copy(color = colors.fg, fontFeatureSettings = "tnum"),
            )
        }
        MbStatusChip(
            kind = MbStatusKind.Neutral,
            label = stringResource(if (phoneVerified) R.string.number_verified else R.string.number_unverified),
        )
        com.manbitna.app.ui.components.MbButtonRow { button ->
            MbButton(
                text = stringResource(R.string.call_sheet_close),
                variant = MbButtonVariant.Secondary,
                modifier = button,
                onClick = onDismiss,
            )
            MbButton(
                text = stringResource(R.string.call_action),
                icon = R.drawable.ic_phone,
                modifier = button.semantics { contentDescription = callAria },
                onClick = {
                    onBeforeDial?.invoke()
                    val intent = Intent(Intent.ACTION_DIAL, Uri.parse("tel:$phoneE164"))
                    onDial(intent)
                },
            )
        }
    }
}
