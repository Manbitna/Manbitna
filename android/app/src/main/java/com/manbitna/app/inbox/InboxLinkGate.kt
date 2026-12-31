package com.manbitna.app.inbox

import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.app.R
import com.manbitna.api.inbox.generated.models.LinkTarget
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute

internal fun LinkTarget.schoolRoute(): SchoolRoute? = when (destination?.value) {
    "conversation" -> destinationId?.let { SchoolRoute(SchoolPage.ConversationDetail, it) }
    "thread" -> destinationId?.let { SchoolRoute(SchoolPage.Inbox, it, relatedId = "thread") }
    "handover" -> SchoolRoute(SchoolPage.Inbox, relatedId = "handover")
    "suggestions" -> SchoolRoute(SchoolPage.Suggestions)
    "progress" -> destinationId?.let { SchoolRoute(SchoolPage.StudentProgress, it) }
    "activity" -> destinationId?.let { SchoolRoute(SchoolPage.Supervision, it) }
    "activity_office" -> destinationId?.let { SchoolRoute(SchoolPage.Activities, it) }
    "statement" -> SchoolRoute(SchoolPage.Statement)
    "register" -> destinationId?.let { SchoolRoute(SchoolPage.Register, it) }
    "cover_desk" -> SchoolRoute(SchoolPage.CoverDesk, date = destinationDate?.toString())
    "office_absence" -> destinationId?.let { SchoolRoute(SchoolPage.OfficeAbsence, it) }
    "my_absence" -> destinationId?.let { SchoolRoute(SchoolPage.MyAbsence, it) }
    "family_attendance" -> destinationId?.let { SchoolRoute(SchoolPage.FamilyAttendance, it) }
    // 066 FR-033: the child's week, on the day of the changed lesson.
    "family_week" -> destinationId?.let { SchoolRoute(SchoolPage.FamilyWeek, it, date = destinationDate?.toString()) }
    // 066 FR-033: the teacher's own week, on the day of the changed lesson.
    "teacher_week" -> SchoolRoute(SchoolPage.Week, date = destinationDate?.toString())
    null -> noticeId?.let { id ->
        childItem?.let { com.manbitna.app.presence.childItemRoute(it.itemType, id) }
            ?: SchoolRoute(SchoolPage.Inbox, id)
    }
    else -> null
}

@Composable
internal fun InboxLinkGate(
    api: InboxApi,
    locator: String,
    onOpen: (membershipId: String, route: SchoolRoute) -> Unit,
    onSignOut: () -> Unit,
    onDismiss: () -> Unit,
    /** A staff alert (037 T054): its route key and id, which the app resolves through its registry. */
    onOpenStaffAlert: (membershipId: String, route: String, id: String?) -> Unit = { _, _, _ -> },
    /** The open membership, when a school is open: another membership asks before switching (matching iOS). */
    activeMembershipId: String? = null,
    /** Browser handoff for web-only destinations such as `voice_lesson`. */
    onOpenWebPath: (membershipId: String, webPath: String) -> Unit = { _, _ -> },
    /** Optional push dispatch ID carried from a notification tap for click attribution (037 FR-033). */
    dispatchId: String? = null,
) {
    val actions = rememberInboxActions()
    InboxPage(R.string.inbox_title, Modifier.safeDrawingPadding()) {
        InboxText(stringResource(R.string.inbox_link_account))
        InboxLoad("link/$locator/${dispatchId ?: ""}", actions, { api.resolveLink(locator, dispatchId) }) { target, _ ->
            val alert = target.staffAlert
            val webPath = target.webPath?.takeIf { target.destination?.value == "voice_lesson" }
            val route = target.schoolRoute()
            val needsConfirm = activeMembershipId != null && activeMembershipId != target.membershipId
            var confirmed by remember(target) { mutableStateOf(false) }
            val open: () -> Unit = {
                when {
                    webPath != null -> onOpenWebPath(target.membershipId, webPath)
                    alert != null -> onOpenStaffAlert(target.membershipId, alert.route, alert.id)
                    route != null -> onOpen(target.membershipId, route)
                }
            }
            if (alert == null && route == null && webPath == null) {
                InboxText(stringResource(R.string.inbox_no_longer_available))
            } else {
                if (!needsConfirm || confirmed) {
                    LaunchedEffect(target, confirmed) { open() }
                }
                InboxButton(R.string.inbox_alert_open) {
                    if (needsConfirm) confirmed = true else open()
                }
            }
        }
        InboxButton(R.string.action_sign_out, onClick = onSignOut)
        InboxButton(R.string.action_close, onClick = onDismiss)
    }
}
