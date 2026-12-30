package com.manbitna.app.presence

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import androidx.compose.ui.res.pluralStringResource
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbSpacing

/**
 * The 004 cancel confirmation's option (038 FR-009 to FR-012): ticked by default, the counts, the pupils left out with
 * their cause, an optional waiting place («مكتب الإدارة» when empty) and the guardians' text. Unticked, the cancel is
 * exactly 004's and nothing is sent. Not [askable] after the cancellation, where the page's button sends it. Without a preview (not a request handler, or offline) nothing is shown or sent.
 */
@Composable
fun CoverPresenceBlock(option: CoverPresenceOption, modifier: Modifier = Modifier, askable: Boolean = true) {
    val preview = option.preview ?: return
    Column(modifier, verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s2)) {
        if (askable) MbCheckbox(option.ask, { option.ask = it }, stringResource(R.string.presence_app_group_ask))
        if (askable && !option.ask) return@Column
        PresenceText(stringResource(R.string.presence_app_group_counts, preview.pupilCount, preview.recipientCount, preview.withoutAppCount), quiet = true)
        if (preview.withoutRecipient > 0) {
            MbBanner(MbBannerKind.Warning, LocalMbDigits.current.format(pluralStringResource(R.plurals.presence_app_group_without_recipient, preview.withoutRecipient, preview.withoutRecipient)))
        }
        if (preview.excluded.isNotEmpty()) {
            MbSectionHeader(stringResource(R.string.presence_app_group_excluded), count = preview.excluded.size.toString())
            MbListCard {
                preview.excluded.forEachIndexed { i, e ->
                    MbListRow(primary = e.name, secondary = e.causeLabel, showDivider = i < preview.excluded.lastIndex)
                }
            }
        }
        MbTextField(
            option.waitingPlace, { option.waitingPlace = it.take(80) }, stringResource(R.string.presence_app_waiting_place),
            help = stringResource(R.string.presence_app_waiting_place_hint),
        )
        PresenceText(stringResource(R.string.presence_app_message_preview), quiet = true)
        PresenceText(preview.messagePreview)
    }
}
