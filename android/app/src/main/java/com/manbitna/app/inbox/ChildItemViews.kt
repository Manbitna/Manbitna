package com.manbitna.app.inbox

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.generated.models.ChildItem
import com.manbitna.api.inbox.InboxApi
import com.manbitna.app.R
import com.manbitna.app.api.BehaviourFamilyCopy
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.activities.ACTIVITY_ITEM_TYPE
import com.manbitna.app.activities.ChildActivitiesSection
import com.manbitna.app.behaviour.BEHAVIOUR_ITEM_TYPE
import com.manbitna.app.behaviour.FamilyNoteContent
import com.manbitna.app.behaviour.loadFamilyNote
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException

/**
 * What the child's page needs to list the school's child-specific items (005 FR-033): the school's time zone
 * for the dates and the read of one child's items.
 */
class ChildItemsSource(
    val timezone: String,
    /** 038 FR-019: an item type's outcome line for a row (who collected the child, the answer, cancelled); null for none. */
    val outcome: (@Composable (ChildItem) -> String?)? = null,
    /** 047 FR-009: the child's «الأنشطة» list has its own read; null hides it. */
    val activities: com.manbitna.app.api.ActivitiesApi? = null,
    val monthNames: String? = null,
    val load: suspend (studentId: String) -> List<ChildItem>,
)

private val ChildItem.isOpen: Boolean get() = state == ChildItem.State.OPEN

/** The guardian's open items, newest urgent first as the school sends them; a failed read is an absent card, like the notice card. */
@Composable
fun rememberOpenChildItems(membership: InboxApi.Membership, membershipId: String): List<ChildItem> {
    var items by rememberKept("open-child-items", membershipId) { mutableStateOf<List<ChildItem>>(emptyList()) }
    LoadEffect("open-child-items", membershipId) {
        try {
            items = membership.childItems(state = "open")
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // A failed read leaves the cards as they were (none at first).
            markFailed()
        }
    }
    return items
}

/**
 * One generic Home card of a child-specific item (005 FR-033): the title, the kind of a note, the child's name from
 * the app's own list, the sent date and «فتح». Urgent says so in words. Every card is one list row, so the cards share one height.
 */
@Composable
fun ChildItemCard(item: ChildItem, childName: String?, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    MbListCard(modifier) {
        MbListRow(
            primary = item.title,
            secondary = listOfNotNull(
                stringResource(R.string.child_items_urgent).takeIf { item.urgent },
                // 040 FR-014: two notes about one child are told apart by kind and date, never by their text.
                item.kindLabel,
                childName?.takeIf { it.isNotBlank() },
                schoolDates().moment(item.sentAt),
                stringResource(R.string.inbox_reminded).takeIf { item.isOpen && item.lastRemindedAt != null },
            )
                .joinToString(" · ").ifEmpty { null },
            icon = if (item.urgent) R.drawable.ic_triangle_alert else R.drawable.ic_bell,
            // 040 FR-014: «قراءة الملاحظة», or «قراءة الإشادة».
            trailing = { BasicText(stringResource(if (item.praise == true) R.string.behaviour_family_read_praise else if (item.itemType == BEHAVIOUR_ITEM_TYPE) R.string.behaviour_family_read else R.string.child_items_open), style = LocalMbType.current.bodyStrong.copy(color = colors.mainText)) },
            chevron = true,
            showDivider = false,
            onClick = onOpen,
        )
    }
}

/** The child's-page list (005 FR-033): open items first, then past ones; no section at all when there is none. */
@Composable
internal fun ChildItemsSection(source: ChildItemsSource, studentId: String, onOpen: (String) -> Unit, modifier: Modifier = Modifier) {
    var items by rememberKept("child-items", studentId) { mutableStateOf<List<ChildItem>>(emptyList()) }
    LoadEffect("child-items", studentId) {
        try {
            items = source.load(studentId)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            markFailed()
        }
    }
    if (items.isEmpty()) return
    // 040 behaviour notes: «ملاحظات المعلّمين» is its own list right under the school's requests (FR-015).
    // 047: activity invitations are listed by their own section, with the activity's day and the answer.
    val (notes, others) = items.filterNot { it.itemType == ACTIVITY_ITEM_TYPE }.partition { it.itemType == BEHAVIOUR_ITEM_TYPE }
    Column(modifier) {
        source.activities?.let { ChildActivitiesSection(it, studentId, source.monthNames, onOpen) }
        if (others.isNotEmpty()) ChildItemGroup(
            // 038 FR-019: a list of presence requests only is titled «طلبات المدرسة».
            if (others.all { it.itemType == "presence_request" }) R.string.presence_app_child_title else R.string.child_items_title,
            others, source, onOpen)
        if (notes.isNotEmpty()) ChildItemGroup(R.string.behaviour_family_title, notes, source, onOpen)
    }
}

/** One titled list of the child's page: open items first, then past ones. */
@Composable
private fun ChildItemGroup(title: Int, items: List<ChildItem>, source: ChildItemsSource, onOpen: (String) -> Unit) {
    val space = LocalMbSpacing.current
    Column {
        MbSectionHeader(text = stringResource(title))
        listOf(R.string.child_items_current to items.filter { it.isOpen }, R.string.child_items_past to items.filterNot { it.isOpen })
            .filter { it.second.isNotEmpty() }
            .forEach { (heading, group) ->
                MbSectionHeader(text = stringResource(heading))
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    group.forEachIndexed { i, item ->
                        MbListRow(
                            primary = item.title,
                            secondary = listOfNotNull(
                                stringResource(R.string.child_items_urgent).takeIf { item.urgent && item.isOpen },
                                item.kindLabel,
                                inboxDate(item.sentAt, source.timezone),
                                stringResource(R.string.inbox_reminded).takeIf { item.isOpen && item.lastRemindedAt != null },
                                source.outcome?.invoke(item),
                            ).joinToString(" · "),
                            chevron = true,
                            showDivider = i < group.lastIndex,
                            onClick = { onOpen(item.noticeId) },
                        )
                    }
                }
            }
    }
}

/**
 * A child-specific notice on a page of its own (037 FR-021): over Home or the child's page, so Back returns there and
 * never lands in الرسائل. Acknowledging and the private reply work as for any notice.
 */
@Composable
internal fun ChildItemScreen(
    membership: InboxApi.Membership,
    id: String,
    timezone: String,
    modifier: Modifier,
    back: () -> Unit,
    onThread: (String) -> Unit,
    behaviour: BehaviourNotesApi? = null, // 040 behaviour notes
) {
    var history by rememberSaveable(id) { mutableStateOf(false) }
    BackHandler(enabled = history) { history = false }
    // 040 behaviour notes: the `behaviour_note` renderer. The route carries only the notice id (Home card, child's
    // page, push), so the note's copy is asked for; any other item type answers 404 and keeps the generic notice.
    var note by rememberKept("family-note", id) { mutableStateOf<BehaviourFamilyCopy?>(null) }
    var probed by rememberKept("family-note-probed", id) { mutableStateOf(behaviour == null) }
    LoadEffect("family-note", id, behaviour) {
        if (behaviour != null) {
            note = loadFamilyNote(behaviour, id)
            probed = true
        }
    }
    if (!probed) {
        MbSkeleton(rows = 3, modifier = modifier.padding(LocalMbSpacing.current.s4))
        return
    }
    val copy = note
    val body: (@Composable () -> Unit)? = copy?.let { { FamilyNoteContent(it, timezone) } }
    if (history) NoticeHistoryScreen(membership, id, timezone, modifier) { history = false }
    else NoticeScreen(
        membership, id, timezone, modifier, back, onHistory = { history = true }, onStatus = {}, onThread = onThread, body = body,
        // 040 behaviour notes: «ملاحظة عن إلياس», as in the approved mockup.
        title = copy?.let { stringResource(R.string.behaviour_detail_title, it.studentName) },
    )
}
