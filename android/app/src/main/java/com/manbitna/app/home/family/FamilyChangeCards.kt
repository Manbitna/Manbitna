package com.manbitna.app.home.family

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.FamilyCard
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.presence.PresenceState
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.launch

/** 066 FR-032: the cards of the guardian's Home. The school decides which show and for how long. */
class FamilyChangeCardsModel(private val api: SchedulingApi) : PresenceState() {
    var cards by mutableStateOf<List<FamilyCard>>(emptyList())
        private set

    suspend fun load(): Boolean = run { cards = api.listFamilyChangeCards() }

    suspend fun dismiss(card: FamilyCard) {
        if (run { api.dismissFamilyChangeCard(card) }) cards = cards - card
    }
}

/** One card for each child (FR-032b): what changed, the way to the child's timetable, and «فهمت». */
@Composable
internal fun FamilyChangeCard(model: FamilyChangeCardsModel, card: FamilyCard, onOpenWeek: (String) -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val dates = schoolDates()
    Column(modifier.mbCard().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
            Icon(painterResource(R.drawable.ic_calendar_days), null, tint = colors.mainText)
            BasicText(
                stringResource(R.string.change_card_title, card.childName),
                Modifier.semantics { heading() },
                style = type.bodyStrong.copy(color = colors.fg),
            )
        }
        card.items.forEach { item ->
            Column {
                BasicText(
                    item.before?.let { stringResource(R.string.change_card_moved, item.group, item.now, it) }
                        ?: stringResource(R.string.change_card_new, item.group, item.now),
                    style = type.body.copy(color = colors.fg),
                )
                val when_ = item.from?.takeIf { item.scope == "weekly" }?.let { stringResource(R.string.change_card_weekly, dates.day(it)) }
                    ?: stringResource(R.string.change_card_once)
                BasicText(
                    listOfNotNull(item.room?.let { stringResource(R.string.change_card_room, it) }, when_).joinToString(" · "),
                    style = type.small.copy(color = colors.fg2),
                )
            }
        }
        if (card.more > 0) BasicText(stringResource(R.string.change_card_more, card.more), style = type.small.copy(color = colors.fg2))
        model.problem?.let { MbBanner(MbBannerKind.Error, problemText(it)) }
        MbButtonRow { button ->
            MbButton(stringResource(R.string.change_card_open, card.childName), { onOpenWeek(card.studentId) }, button, MbButtonVariant.Tinted)
            MbButton(stringResource(R.string.change_card_seen), { scope.launch { model.dismiss(card) } }, button, loading = model.busy)
        }
    }
}
