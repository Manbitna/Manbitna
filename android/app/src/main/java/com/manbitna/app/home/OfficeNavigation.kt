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

/**
 * The areas the drawer lists, in the sections of the web navigation (`crates/app/src/nav.rs`), kept to
 * what [access] opens. Every entry is a page that exists, so none leads to a refusal (012 FR-050).
 * The four office areas the old home menu held (daily operations, planning) stay one hop away.
 */
internal fun officeDrawer(access: SchoolAccess): List<DrawerSection> {
    fun e(page: SchoolPage, @StringRes label: Int, @DrawableRes icon: Int) = DrawerEntry(page, label, icon)
    val all = listOf(
        DrawerSection(
            null,
            listOf(
                e(SchoolPage.Home, R.string.nav_home, R.drawable.ic_house),
                e(SchoolPage.Inbox, R.string.inbox_title, R.drawable.ic_inbox),
                e(SchoolPage.Suggestions, R.string.suggestions_title, R.drawable.ic_inbox),
                e(SchoolPage.Conversations, R.string.conversations_title, R.drawable.ic_inbox),
            ),
        ),
        DrawerSection(
            R.string.daily_ops_nav_label,
            listOf(
                e(SchoolPage.Today, R.string.today_title, R.drawable.ic_sun),
                e(SchoolPage.OfficeAbsences, R.string.absence_office_title, R.drawable.ic_user),
                e(SchoolPage.CoverDesk, R.string.cover_desk_title, R.drawable.ic_users),
                e(SchoolPage.AbsentPupils, R.string.contact_absent_title, R.drawable.ic_phone),
                e(SchoolPage.Outstanding, R.string.outstanding_title, R.drawable.ic_clipboard_check),
                e(SchoolPage.ReleaseQueue, R.string.release_queue_title, R.drawable.ic_log_out),
            ),
        ),
        DrawerSection(
            R.string.nav_section_today,
            listOf(
                e(SchoolPage.Week, R.string.week_schedule_title, R.drawable.ic_calendar_days),
                e(SchoolPage.Timetables, R.string.timetable_title, R.drawable.ic_calendar_days),
                e(SchoolPage.Calendar, R.string.calendar_title, R.drawable.ic_calendar),
                e(SchoolPage.Changes, R.string.changes_title, R.drawable.ic_refresh_cw),
                e(SchoolPage.AttendanceSettings, R.string.attendance_settings_title, R.drawable.ic_settings),
            ),
        ),
        DrawerSection(
            R.string.nav_section_community,
            listOf(
                e(SchoolPage.Students, R.string.students_directory_title, R.drawable.ic_graduation_cap),
                e(SchoolPage.Guardians, R.string.guardians_directory_title, R.drawable.ic_users),
                e(SchoolPage.Groups, R.string.groups_title, R.drawable.ic_users),
                e(SchoolPage.Staff, R.string.teachers_directory_title, R.drawable.ic_user),
                e(SchoolPage.OwnStaff, R.string.android_own_staff_record, R.drawable.ic_user),
                e(SchoolPage.PeopleAdmin, R.string.admin_nav_people, R.drawable.ic_user_plus),
            ),
        ),
        DrawerSection(
            R.string.nav_section_admin,
            listOf(
                e(SchoolPage.Employees, R.string.employees_directory_title, R.drawable.ic_users),
                e(SchoolPage.Inventory, R.string.inventory_title, R.drawable.ic_layout_grid),
                e(SchoolPage.Tuition, R.string.area_tuition_title, R.drawable.ic_banknote),
                e(SchoolPage.Settings, R.string.settings_title, R.drawable.ic_settings),
                e(SchoolPage.Campuses, R.string.admin_nav_campuses, R.drawable.ic_school),
                e(SchoolPage.Grants, R.string.admin_nav_grants, R.drawable.ic_shield_check),
                e(SchoolPage.Audit, R.string.admin_nav_audit, R.drawable.ic_file_text),
                e(SchoolPage.Support, R.string.admin_nav_support, R.drawable.ic_circle_help),
            ),
        ),
    )
    fun shown(page: SchoolPage) = access.allows(page) && (page != SchoolPage.Suggestions || access.suggestionBox)
    return all.map { s -> s.copy(entries = s.entries.filter { shown(it.page) }) }.filter { it.entries.isNotEmpty() }
}

/** The page of the drawer a screen belongs to: a record belongs to the list it was opened from. */
internal fun drawerOwner(page: SchoolPage): SchoolPage = when (page) {
    SchoolPage.StudentRecord, SchoolPage.EditStudent, SchoolPage.Enrol, SchoolPage.Duplicates,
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

/** The office's bottom bar (028 M01), first item on the right in Arabic. The scanner shows only when the school lets this person scan (T028). */
internal fun officeTabs(access: SchoolAccess): List<DrawerEntry> = listOf(
    DrawerEntry(SchoolPage.Home, R.string.nav_home, R.drawable.ic_house),
    DrawerEntry(SchoolPage.Week, R.string.nav_timetable, R.drawable.ic_calendar_days),
    DrawerEntry(SchoolPage.Scan, R.string.nav_scan, R.drawable.ic_camera),
    DrawerEntry(SchoolPage.Inbox, R.string.nav_messages, R.drawable.ic_inbox),
    DrawerEntry(SchoolPage.More, R.string.nav_more, R.drawable.ic_layout_grid),
).filter { access.allows(it.page) }

/**
 * المزيد (028 FR-028): the services by task, with the suggestion box beside the messages. An entry of
 * [officeDrawer] that no task names still follows, under its own section, so nothing is lost.
 */
internal fun moreSections(access: SchoolAccess): List<DrawerSection> {
    fun e(page: SchoolPage, @StringRes label: Int, @DrawableRes icon: Int) = DrawerEntry(page, label, icon)
    val menu = officeDrawer(access)
    val offered = menu.flatMap { it.entries }.associateBy { it.page }
    val tasks = listOf(
        R.string.nav_section_today to listOf(
            e(SchoolPage.Today, R.string.today_sessions_title, R.drawable.ic_sun),
            e(SchoolPage.Outstanding, R.string.outstanding_title, R.drawable.ic_clipboard_check),
            e(SchoolPage.Week, R.string.week_schedule_title, R.drawable.ic_calendar_days),
            e(SchoolPage.Calendar, R.string.calendar_title, R.drawable.ic_calendar),
            e(SchoolPage.AbsentPupils, R.string.absent_today_title, R.drawable.ic_user),
            e(SchoolPage.OfficeAbsences, R.string.absence_office_title, R.drawable.ic_clock),
            e(SchoolPage.CoverDesk, R.string.cover_desk_title, R.drawable.ic_users),
            e(SchoolPage.ReleaseQueue, R.string.release_queue_title, R.drawable.ic_log_out),
            e(SchoolPage.Timetables, R.string.timetable_title, R.drawable.ic_calendar_days),
            e(SchoolPage.Changes, R.string.changes_title, R.drawable.ic_refresh_cw),
        ),
        R.string.nav_section_community to listOf(
            e(SchoolPage.Students, R.string.students_directory_title, R.drawable.ic_graduation_cap),
            e(SchoolPage.Groups, R.string.groups_title, R.drawable.ic_users),
            e(SchoolPage.Inbox, R.string.school_messages_title, R.drawable.ic_inbox),
            e(SchoolPage.Suggestions, R.string.suggestions_title, R.drawable.ic_message_circle),
        ),
        R.string.nav_section_admin to listOf(
            e(SchoolPage.Tuition, R.string.fees_follow_up_title, R.drawable.ic_wallet),
            e(SchoolPage.AttendanceSettings, R.string.attendance_settings_title, R.drawable.ic_settings),
        ),
    )
    val named = tasks.flatMap { it.second }.map { it.page }.toSet() + SchoolPage.Home
    val sections = tasks.map { (label, entries) ->
        val rest = menu.filter { it.label == label }.flatMap { it.entries }.filter { it.page !in named }
        DrawerSection(label, entries.filter { it.page in offered } + rest)
    }
    // Menu sections that are not one of the three tasks (the daily operations) keep their leftovers.
    val others = menu.filter { s -> s.label !in tasks.map { it.first } }
        .map { s -> s.copy(entries = s.entries.filter { it.page !in named }) }
    val account = DrawerSection(null, listOf(e(SchoolPage.Account, R.string.nav_account, R.drawable.ic_user)))
    return (sections + others + account).filter { it.entries.isNotEmpty() }
}
