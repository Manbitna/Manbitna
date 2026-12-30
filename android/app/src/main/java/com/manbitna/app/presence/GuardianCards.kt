package com.manbitna.app.presence

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.generated.models.ChildItem
import com.manbitna.app.R
import com.manbitna.app.inbox.ChildItemCard
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import kotlinx.coroutines.CancellationException

/**
 * The guardian's Home card of an open child-specific item (005 FR-033). A presence request (038 FR-018, US4 AC1) adds
 * its state: «ينتظر ردّكِ» or «ردّكِ: قادمة · خلال 30 د». Any other item type keeps the foundation's generic card.
 */
@Composable
fun GuardianItemCard(item: ChildItem, childName: String?, presence: PresenceApi, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    if (item.itemType != PRESENCE_ITEM_TYPE) {
        ChildItemCard(item, childName, onOpen, modifier)
        return
    }
    var detail by rememberKept("presence-card/${item.noticeId}") { mutableStateOf<PresenceDetail?>(null) }
    LoadEffect("presence-card/${item.noticeId}") {
        try {
            detail = presence.detail(item.noticeId)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            markFailed()
        }
    }
    PresenceHomeCard(item, childName, detail, onOpen, modifier)
}

@Composable
internal fun PresenceHomeCard(item: ChildItem, childName: String?, detail: PresenceDetail?, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val state = detail?.myAnswer?.let { stringResource(R.string.presence_app_your_answer, it.label) } ?: detail?.labels?.waiting
    // FR-018: an open urgent request stands out with the danger tint (the warning icon and «عاجل» below).
    val tint = if (item.urgent) com.manbitna.app.ui.theme.LocalMbColors.current.absent.copy(alpha = 0.08f) else androidx.compose.ui.graphics.Color.Transparent
    MbListCard(modifier) {
        // Over the row, which paints its own ground.
        androidx.compose.foundation.layout.Column(Modifier.drawWithContent { drawContent(); drawRect(tint) }) {
        MbListRow(
            primary = item.title,
            secondary = listOfNotNull(
                stringResource(R.string.presence_app_urgent).takeIf { item.urgent },
                childName?.takeIf { it.isNotBlank() },
                state,
            ).joinToString(" · ").ifEmpty { null },
            icon = if (item.urgent) R.drawable.ic_triangle_alert else R.drawable.ic_bell,
            chevron = true,
            showDivider = false,
            onClick = onOpen,
        )
        }
    }
}
