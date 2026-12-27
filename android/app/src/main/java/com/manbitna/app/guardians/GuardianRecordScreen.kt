package com.manbitna.app.guardians

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.GuardianDetail
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.MbCallSheet
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing

/**
 * Guardian record screen (002 T103; US4, FR-007, FR-008):
 * details, linked children, contact number + masked number history (gated on `contact_visibility`),
 * shared-phone notice, desk verification sheet, number change sheet, and two-tap call sheet.
 */
@Composable
fun GuardianRecordScreen(
    api: StudentsApi,
    membershipId: String,
    guardianId: String,
    hasContactVisibility: Boolean,
    onOpenStudent: (String) -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var detail by rememberKept("guardian", guardianId) { mutableStateOf<GuardianDetail?>(null) }
    var error by rememberKept("guardian-error", guardianId) { mutableStateOf<String?>(null) }
    var showNumberSheet by remember { mutableStateOf(false) }
    var showVerifySheet by remember { mutableStateOf(false) }
    var showCallSheet by remember { mutableStateOf(false) }
    val vm = remember(api, membershipId, hasContactVisibility) {
        NumberSheetViewModel(api, membershipId, canManageNumber = hasContactVisibility)
    }

    LoadEffect("guardian", guardianId, failed = { error != null }) {
        when (val r = studentRequest { api.getGuardian(membershipId, guardianId) }) {
            is ApiResult.Ok -> { detail = r.value; error = null }
            is ApiResult.Err -> error = r.problem.title
        }
    }

    val inviter = com.manbitna.app.ui.LocalInviter.current
    androidx.compose.runtime.LaunchedEffect(inviter?.revision) {
        if ((inviter?.revision ?: 0) > 0) (studentRequest { api.getGuardian(membershipId, guardianId) } as? ApiResult.Ok)?.let { detail = it.value }
    }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        val current = detail
        val write = com.manbitna.app.conversations.rememberWrite(listOf(guardianId), "guardian")
        MbTopBar(
            title = current?.displayName ?: stringResource(R.string.guardians_directory_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        if (error != null) MbBanner(kind = MbBannerKind.Error, text = error!!, modifier = Modifier.padding(space.s4))
        if (error == null && current == null) MbSkeleton(modifier = Modifier.padding(space.s4))

        if (current != null) {
            Column(
                modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(top = space.s3),
                verticalArrangement = Arrangement.spacedBy(space.s3),
            ) {
                MbSectionHeader(text = stringResource(R.string.guardians_section_details))
                val rows = buildList {
                    current.nameAr?.let { add(MbDetailRow(stringResource(R.string.students_detail_name), it)) }
                    current.nameLatin?.let { add(MbDetailRow(stringResource(R.string.students_detail_latin), it, ltrValue = true)) }
                    current.contact?.contactLanguage?.let {
                        add(MbDetailRow(stringResource(R.string.guardians_detail_language), stringResource(StudentLabels.language(it))))
                    }
                    if (hasContactVisibility) {
                        add(
                            MbDetailRow(
                                stringResource(R.string.guardians_detail_email),
                                current.contact?.email ?: stringResource(R.string.guardians_detail_none),
                                ltrValue = current.contact?.email != null,
                            ),
                        )
                    }
                }
                MbDetails(rows = rows, modifier = Modifier.padding(horizontal = space.s4))
                write[guardianId]?.let { com.manbitna.app.conversations.WriteButton(it, Modifier.fillMaxWidth().padding(horizontal = space.s4)) }
                com.manbitna.app.ui.InviteRecordAction(current.personId, current.displayName, current.invite, "guardian", Modifier.fillMaxWidth().padding(horizontal = space.s4))

                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = space.s4),
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    MbButton(
                        text = stringResource(R.string.guardians_verify_open),
                        variant = MbButtonVariant.Secondary,
                        onClick = { showVerifySheet = true },
                    )
                    if (hasContactVisibility) {
                        MbButton(
                            text = stringResource(R.string.guardians_number_change),
                            variant = MbButtonVariant.Secondary,
                            onClick = { showNumberSheet = true },
                        )
                    }
                }

                if (hasContactVisibility) {
                    MbSectionHeader(text = stringResource(R.string.guardians_section_number))
                    val contact = current.contact
                    if (contact?.phoneE164 != null) {
                        MbListRow(
                            primary = "\u2066${contact.phoneDisplay ?: contact.phoneE164}\u2069",
                            trailing = {
                                MbStatusChip(
                                    kind = MbStatusKind.Neutral,
                                    label = stringResource(
                                        if (contact.phoneVerified) R.string.verified_chip_verified else R.string.verified_chip_unverified,
                                    ),
                                )
                            },
                            onClick = { showCallSheet = true },
                        )
                    } else {
                        MbEmptyState(text = stringResource(R.string.call_no_number))
                    }
                    if (current.otherGuardiansOnNumber.isNotEmpty()) {
                        MbBanner(
                            kind = MbBannerKind.Info,
                            text = stringResource(R.string.guardians_shared_notice) + " " +
                                current.otherGuardiansOnNumber.joinToString("، ") { it.name },
                            modifier = Modifier.padding(horizontal = space.s4),
                        )
                    }
                    if (current.numberHistory.isNotEmpty()) {
                        MbSectionHeader(text = stringResource(R.string.guardians_number_history))
                        current.numberHistory.forEach { n ->
                            val line = when {
                                n.endsOn == null -> stringResource(R.string.guardians_number_open, n.phoneMasked, n.startsOn)
                                n.endsOn == n.startsOn -> stringResource(R.string.guardians_number_empty, n.phoneMasked, n.startsOn)
                                else -> stringResource(R.string.guardians_number_range, n.phoneMasked, n.startsOn, n.endsOn!!)
                            }
                            MbListRow(primary = line, secondary = n.endedReason)
                        }
                    }
                }

                MbSectionHeader(text = stringResource(R.string.guardians_section_children))
                if (current.children.isEmpty()) {
                    MbEmptyState(text = stringResource(R.string.guardians_no_children))
                } else {
                    current.children.forEach { c ->
                        val rel = stringResource(StudentLabels.relationship(c.relationship))
                        MbListRow(
                            primary = c.student.displayName,
                            secondary = "$rel · \u2066${c.student.schoolNumber}\u2069",
                            onClick = { onOpenStudent(c.student.studentId) },
                        )
                    }
                }
            }
        }
    }

    val current = detail
    if (current != null && showNumberSheet && hasContactVisibility) {
        NumberSheet(
            viewModel = vm,
            guardianId = current.guardianId,
            onUpdated = { updated ->
                detail = updated
                showNumberSheet = false
            },
            onDismiss = { showNumberSheet = false },
        )
    }
    if (current != null && showVerifySheet) {
        VerifySheet(
            viewModel = vm,
            guardian = current,
            canVerifyNumber = hasContactVisibility,
            onUpdated = { updated ->
                detail = updated
                showVerifySheet = false
            },
            onDismiss = { showVerifySheet = false },
        )
    }
    if (current != null && showCallSheet && hasContactVisibility && current.contact?.phoneE164 != null) {
        val c = current.contact!!
        val relLabel = current.children.firstOrNull()?.let { stringResource(StudentLabels.relationship(it.relationship)) }
            ?: stringResource(R.string.guardians_directory_title)
        MbCallSheet(
            guardianName = current.displayName,
            relationshipLabel = relLabel,
            phoneE164 = c.phoneE164!!,
            phoneDisplay = c.phoneDisplay ?: c.phoneE164!!,
            phoneVerified = c.phoneVerified,
            onDismiss = { showCallSheet = false },
        )
    }
}
