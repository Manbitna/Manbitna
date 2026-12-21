package com.manbitna.app.home

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

internal data class DrawerEntry(val page: SchoolPage, @StringRes val label: Int, @DrawableRes val icon: Int)

internal data class DrawerSection(@StringRes val label: Int?, val entries: List<DrawerEntry>)

/** The roles that have the drawer: the office and the finance officer (022 FR-003). */
internal val DRAWER_ROLES = setOf("director", "administrator", "finance_officer")

/** The page of the drawer a screen belongs to: a record belongs to the list it was opened from. */
internal fun drawerOwner(page: SchoolPage): SchoolPage = when (page) {
    SchoolPage.StudentRecord, SchoolPage.EditStudent, SchoolPage.Enrol, SchoolPage.Duplicates, SchoolPage.StudentProgress,
    SchoolPage.Import, SchoolPage.ImportHistory -> SchoolPage.Students
    SchoolPage.GuardianRecord -> SchoolPage.Guardians
    SchoolPage.StaffDetail -> SchoolPage.Staff
    SchoolPage.GroupDetail, SchoolPage.SubjectWeek -> SchoolPage.Groups
    SchoolPage.Timetable -> SchoolPage.Timetables
    SchoolPage.MembershipManage -> SchoolPage.PeopleAdmin
    SchoolPage.OfficeAbsence, SchoolPage.PickAbsentTeacher, SchoolPage.ReportTeacherAbsence -> SchoolPage.OfficeAbsences
    SchoolPage.CoverOptions, SchoolPage.CoverHistory -> SchoolPage.CoverDesk
    SchoolPage.PupilAttendance, SchoolPage.CallGuardian -> SchoolPage.AbsentPupils
    SchoolPage.TuitionPayer, SchoolPage.RecordPayment, SchoolPage.TuitionCharge, SchoolPage.ReversePayment -> SchoolPage.Tuition
    SchoolPage.FamilyThread, SchoolPage.Enquiry -> SchoolPage.Inbox
    SchoolPage.ConversationDetail -> SchoolPage.Conversations
    SchoolPage.ExtraSessionForm, SchoolPage.ExtraSessionTypes -> SchoolPage.ExtraSessions
    else -> page
}

/**
 * The drawer of the office roles (022 FR-003): search first, then the sections, then the account.
 * Every row is at least 48 dp tall and says which row is the current one to a screen reader.
 */
@Composable
internal fun OfficeDrawerSheet(
    sections: List<DrawerSection>,
    current: SchoolPage,
    identity: String?,
    onSelect: (SchoolPage) -> Unit,
    onSwitchContext: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val owner = drawerOwner(current)
    ModalDrawerSheet(modifier = modifier, drawerContainerColor = colors.bg, drawerContentColor = colors.fg) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(vertical = space.s3)) {
            identity?.let {
                BasicText(
                    it,
                    modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
                    style = type.bodyStrong.copy(color = colors.fg),
                )
            }
            DrawerRow(R.string.search_label, R.drawable.ic_search, current == SchoolPage.Search) { onSelect(SchoolPage.Search) }
            sections.forEach { section ->
                section.label?.let {
                    BasicText(
                        stringResource(it),
                        modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2).semantics { heading() },
                        style = type.small.copy(color = colors.fg2),
                    )
                }
                section.entries.forEach { entry ->
                    DrawerRow(entry.label, entry.icon, entry.page == owner) { onSelect(entry.page) }
                }
            }
            DrawerRow(R.string.nav_account, R.drawable.ic_user, current == SchoolPage.Account) { onSelect(SchoolPage.Account) }
            onSwitchContext?.let { DrawerRow(R.string.nav_switch_context, R.drawable.ic_refresh_cw, false, it) }
        }
    }
}

@Composable
private fun DrawerRow(@StringRes label: Int, @DrawableRes icon: Int, current: Boolean, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    Row(
        Modifier
            .padding(horizontal = space.s2)
            .fillMaxWidth()
            .clip(RoundedCornerShape(space.radiusControl))
            .background(if (current) colors.mainTint else colors.bg)
            .defaultMinSize(minHeight = 48.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { selected = current }
            .padding(horizontal = space.s3),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        Icon(painterResource(icon), contentDescription = null, tint = if (current) colors.mainText else colors.fg2, modifier = Modifier.size(22.dp))
        BasicText(
            stringResource(label),
            style = (if (current) type.bodyStrong else type.body).copy(color = if (current) colors.mainText else colors.fg),
        )
    }
}

/** The office's bottom bar (028 M01, 032): the pages of [barPages], first item on the right in Arabic. */
internal fun officeTabs(access: SchoolAccess): List<DrawerEntry> = barPages(access).map(::barEntry)
