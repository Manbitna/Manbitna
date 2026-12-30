package com.manbitna.app.presence

import com.manbitna.app.home.LoadEffect
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.components.MbSkeleton
import java.time.ZoneId

/**
 * 038's pages inside the signed-in school frame. A presence request opens as the office's tracking page for a request
 * handler and as the guardian's detail for a guardian (FR-005, FR-033): the server answers each with its projection.
 */
@Composable
internal fun PresenceDestination(
    route: SchoolRoute,
    api: PresenceApi,
    /** The data view calls of the group request's list (046). */
    queue: com.manbitna.app.followup.QueueSource,
    office: Boolean,
    zone: ZoneId,
    open: (SchoolRoute) -> Unit,
    replace: (SchoolRoute) -> Unit,
    modifier: Modifier,
) {
    when (route.page) {
        SchoolPage.PresenceRequest -> if (office) {
            val vm = rememberScreenDraft("presence-tracking") { OfficeTrackingViewModel(api, route.requiredId, justSent = SENT in route.prefill) }
            OfficeTrackingScreen(
                vm, zone, { open(SchoolRoute(SchoolPage.PresenceGroup, it)) }, modifier,
                onManageGuardians = { open(familyTab(it)) }, onCallPupil = { open(pupilCall(it, route.requiredId)) },
            )
        } else {
            GuardianRequest(api, route.requiredId, zone, open, modifier)
        }
        SchoolPage.PresenceGroup -> {
            val vm = rememberScreenDraft("presence-group") { GroupTrackingViewModel(api, route.requiredId) }
            GroupTrackingScreen(
                vm, api, queue, { open(SchoolRoute(SchoolPage.PresenceRequest, it)) }, modifier,
                onManageGuardians = { open(familyTab(it)) }, onCallPupil = { student, request -> open(pupilCall(student, request)) },
            )
        }
        SchoolPage.PresenceCompose -> {
            val vm = rememberScreenDraft("presence-compose") { OfficeComposeViewModel(api, route.requiredId, guardianId = route.relatedId) }
            OfficeComposeScreen(
                vm, zone,
                onSent = { replace(SchoolRoute(SchoolPage.PresenceRequest, it, prefill = mapOf(SENT to "1"))) },
                onOpenRequest = { replace(SchoolRoute(SchoolPage.PresenceRequest, it)) },
                onOpenGuardian = { open(SchoolRoute(SchoolPage.GuardianRecord, it)) },
                modifier = modifier,
            )
        }
        else -> error("Not a presence destination: ${route.page}")
    }
}

/** Tells the tracking page that the request was sent just now; never saved with the stack. */
private const val SENT = "sent"

private fun familyTab(studentId: String) = SchoolRoute(SchoolPage.StudentRecord, studentId, "guardians")

private fun pupilCall(studentId: String, requestId: String) =
    SchoolRoute(SchoolPage.CallGuardian, studentId, com.manbitna.app.followup.presenceCallTopic(requestId))

/** The guardian's detail, with the private reply on the item's own notice page (005 FR-013). */
@Composable
internal fun GuardianRequest(api: PresenceApi, id: String, zone: ZoneId, open: (SchoolRoute) -> Unit, modifier: Modifier) {
    val vm = rememberScreenDraft("presence-guardian") { GuardianRequestViewModel(api, id) }
    GuardianRequestScreen(vm, zone, modifier, onReplyPrivately = { open(SchoolRoute(SchoolPage.ChildItem, id, NOTICE_VIEW)) })
}

/**
 * A child-specific item opened by its notice id (the child's page): a presence request shows its own page in [frame];
 * any other item type (a 404 here) shows the foundation's [notice] page. Nothing is drawn until that is known.
 */
@Composable
internal fun PresenceOrNotice(
    api: PresenceApi,
    id: String,
    zone: ZoneId,
    open: (SchoolRoute) -> Unit,
    notice: @Composable () -> Unit,
    frame: @Composable (@Composable (Modifier) -> Unit) -> Unit,
) {
    val vm = rememberScreenDraft("presence-guardian") { GuardianRequestViewModel(api, id) }
    LoadEffect("presence-or-notice", vm, id) { if (!vm.load()) markFailed() }
    when {
        vm.detail == null && vm.problem?.status == 404 -> notice()
        vm.detail == null && vm.problem == null -> MbSkeleton()
        else -> frame { modifier ->
            GuardianRequestScreen(vm, zone, modifier, onReplyPrivately = { open(SchoolRoute(SchoolPage.ChildItem, id, NOTICE_VIEW)) })
        }
    }
}

/** `relatedId` of a [SchoolPage.ChildItem] route that asks for the item's notice page itself, not its typed view. */
internal const val NOTICE_VIEW = "notice"

/** Where a child-specific item opens, by its type: a presence request has its own page (FR-020). */
internal fun childItemRoute(itemType: String?, noticeId: String): SchoolRoute = when (itemType) {
    PRESENCE_ITEM_TYPE -> SchoolRoute(SchoolPage.PresenceRequest, noticeId)
    null -> SchoolRoute(SchoolPage.Inbox, noticeId)
    else -> SchoolRoute(SchoolPage.ChildItem, noticeId)
}

/** A `/presence/{requestId}` link's request id (contract deep link), or null. */
internal fun presenceIdFromPath(path: String?): String? =
    path?.removePrefix("/presence/")?.takeIf { path.startsWith("/presence/") && UUID_PATTERN.matches(it) }

private val UUID_PATTERN = Regex("[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}")
