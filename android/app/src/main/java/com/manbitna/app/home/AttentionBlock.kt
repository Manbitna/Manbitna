package com.manbitna.app.home

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.AttentionCard
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens

/** 027 FR-030: the block shows at most this many cards; «عرض الكل (n)» expands it in place. */
internal const val ATTENTION_LIMIT = 5

/** What a card's action opens (027 FR-029, 033 FR-010): a page pushed over Home with رجوع, or a bottom sheet. */
internal sealed interface AttentionDestination {
    class Page(val route: (id: String?) -> SchoolRoute) : AttentionDestination
    class Sheet(val content: @Composable (id: String?, onDismiss: () -> Unit) -> Unit) : AttentionDestination
}

/**
 * The route keys cards may name, resolved here (027 FR-033). The foundation registers none in production: 038, 039 and 040
 * add theirs next to their card types, and a card whose route is not here shows its action disabled.
 */
internal val attentionRoutes: Map<String, AttentionDestination> =
    com.manbitna.app.extrasessions.extraSessionAttentionRoutes + com.manbitna.app.presence.presenceAttentionRoutes +
        // 040 behaviour notes: `id` is the note id (attention cards and 037 staff alerts); the note opens over Home.
        ("behaviour_note" to AttentionDestination.Page { id -> SchoolRoute(SchoolPage.BehaviourNotes, id) }) +
        // 059: `id` is the pupil.
        ("pupil_absence" to AttentionDestination.Page { id -> SchoolRoute(SchoolPage.PupilAbsences, id) })

/** Kind icons by card type code; 038 to 040 add theirs, any other kind draws the generic bell. */
private val attentionIcons: Map<String, Int> = com.manbitna.app.presence.presenceAttentionIcons + mapOf(
    // 040 behaviour notes
    "behaviour_incident" to R.drawable.ic_triangle_alert,
    "behaviour_follow_up" to R.drawable.ic_calendar,
)

/** Resolves a card's action through [routes]: a page is pushed (with رجوع), a sheet is handed back to be shown, an unknown route does nothing. */
internal fun openAttention(
    card: AttentionCard,
    routes: Map<String, AttentionDestination>,
    allows: (SchoolPage) -> Boolean,
    onPage: (SchoolRoute) -> Unit,
    onSheet: (AttentionDestination.Sheet) -> Unit,
) {
    when (val destination = routes[card.action.route]) {
        is AttentionDestination.Page -> destination.route(card.action.id).takeIf { allows(it.page) }?.let(onPage)
        is AttentionDestination.Sheet -> onSheet(destination)
        null -> Unit
    }
}

/**
 * Where a staff alert link goes (037 T054): the page its route names in [routes], when the person may open it. Anything else,
 * an unknown route or a sheet, has no page: the caller opens the role's Home, with no error.
 */
internal fun staffAlertRoute(route: String, id: String?, routes: Map<String, AttentionDestination>, allows: (SchoolPage) -> Boolean): SchoolRoute? =
    (routes[route] as? AttentionDestination.Page)?.route(id)?.takeIf { allows(it.page) }

@DrawableRes
internal fun attentionIcon(kind: String): Int = attentionIcons[kind] ?: R.drawable.ic_bell

/**
 * «يحتاج انتباهك» (027 FR-028 to FR-033, 033 FR-020): one card shape, the school's order, the first five and the rest
 * on «عرض الكل (n)». Nothing is drawn when the school sends no card.
 */
@Composable
internal fun MbAttentionBlock(
    cards: List<AttentionCard>,
    routes: Map<String, AttentionDestination>,
    onAction: (AttentionCard) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (cards.isEmpty()) return
    val space = LocalMbSpacing.current
    var expanded by rememberSaveable { mutableStateOf(false) }
    val shown = if (expanded) cards else cards.take(ATTENTION_LIMIT)
    Column(modifier, verticalArrangement = Arrangement.spacedBy(space.s2)) {
        MbSectionHeader(stringResource(R.string.attention_title))
        shown.forEach { card -> AttentionCardRow(card, card.action.route in routes, { onAction(card) }, Modifier.padding(horizontal = space.s4)) }
        if (!expanded && cards.size > ATTENTION_LIMIT) {
            MbButton(
                LocalMbDigits.current.format(stringResource(R.string.attention_show_all, cards.size)),
                { expanded = true },
                Modifier.fillMaxWidth().padding(horizontal = space.s4),
                MbButtonVariant.Secondary,
            )
        }
    }
}

/** Icon with its word, the title, one status line and the one action; urgent and escalated cards take the amber tone. */
@Composable
private fun AttentionCardRow(card: AttentionCard, enabled: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val shape = RoundedCornerShape(space.radiusCard)
    val tone = if (card.urgent || card.escalated) colors.late else colors.fg2
    Row(
        modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.raised)
            .background(if (card.urgent || card.escalated) colors.late.copy(alpha = 0.12f) else colors.raised)
            .border(space.hair, if (card.urgent || card.escalated) colors.late.copy(alpha = 0.3f) else colors.line, shape)
            .then(if (enabled) Modifier.clickable(role = Role.Button, onClick = onClick) else Modifier.semantics { disabled() })
            .semantics(mergeDescendants = true) {}
            .defaultMinSize(minHeight = 80.dp)
            .padding(horizontal = space.s4, vertical = space.s3),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                Icon(painterResource(attentionIcon(card.kind)), contentDescription = null, tint = tone, modifier = Modifier.size(MbTokens.Size.iconMd))
                BasicText(
                    card.word.ifBlank { stringResource(R.string.attention_kind_generic) },
                    style = type.small.copy(color = tone),
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            BasicText(card.title, style = type.bodyStrong.copy(color = colors.fg), maxLines = 3, overflow = TextOverflow.Ellipsis)
            BasicText(card.status, style = type.small.copy(color = colors.fg2), maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        BasicText(
            card.action.label,
            style = type.bodyStrong.copy(color = if (enabled) colors.mainText else colors.stone),
            maxLines = 2,
        )
        Icon(painterResource(R.drawable.ic_chevron_right), contentDescription = null, tint = if (enabled) colors.mainText else colors.stone, modifier = Modifier.size(MbTokens.Size.iconMd))
    }
}
