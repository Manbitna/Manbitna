package com.manbitna.app.home

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import com.manbitna.app.R

private fun e(page: SchoolPage, @StringRes label: Int, @DrawableRes icon: Int) = DrawerEntry(page, label, icon)

/**
 * The School tab's sections (032 FR-003), in order. Every page is in one section only. Learning has no
 * phone page yet (029 is web first), so it has no entry here and appears when its pages do. Messaging
 * pages are not sections: they live in Messages.
 */
private val SECTIONS: List<DrawerSection> = listOf(
    DrawerSection(
        R.string.nav_section_community,
        listOf(
            e(SchoolPage.Students, R.string.students_directory_title, R.drawable.ic_graduation_cap),
            e(SchoolPage.Guardians, R.string.guardians_directory_title, R.drawable.ic_users),
            e(SchoolPage.Groups, R.string.groups_title, R.drawable.ic_users),
            e(SchoolPage.Staff, R.string.teachers_directory_title, R.drawable.ic_user),
            e(SchoolPage.OwnStaff, R.string.android_own_staff_record, R.drawable.ic_user),
            e(SchoolPage.Inventory, R.string.inventory_title, R.drawable.ic_layout_grid),
            e(SchoolPage.Suggestions, R.string.suggestions_title, R.drawable.ic_inbox),
            e(SchoolPage.NotificationCenter, R.string.notification_center_title, R.drawable.ic_bell),
            // 040 behaviour notes
            e(SchoolPage.BehaviourNotes, R.string.behaviour_feed_title, R.drawable.ic_pencil),
            e(SchoolPage.MyBehaviourNotes, R.string.behaviour_mine_title, R.drawable.ic_pencil),
        ),
    ),
    DrawerSection(
        R.string.nav_section_planning,
        listOf(
            e(SchoolPage.Week, R.string.week_schedule_title, R.drawable.ic_calendar_days),
            e(SchoolPage.Timetables, R.string.timetable_title, R.drawable.ic_calendar_days),
            e(SchoolPage.Calendar, R.string.calendar_title, R.drawable.ic_calendar),
            e(SchoolPage.Activities, R.string.activities_title, R.drawable.ic_calendar_days),
            e(SchoolPage.Changes, R.string.changes_title, R.drawable.ic_refresh_cw),
            e(SchoolPage.ExtraSessions, R.string.extra_list_title, R.drawable.ic_plus),
            e(SchoolPage.CoverDesk, R.string.cover_desk_title, R.drawable.ic_users),
            e(SchoolPage.OfficeAbsences, R.string.absence_office_title, R.drawable.ic_clock),
            e(SchoolPage.MyAbsences, R.string.absence_my_title, R.drawable.ic_clock),
        ),
    ),
    DrawerSection(
        R.string.nav_section_attendance,
        listOf(
            e(SchoolPage.Today, R.string.today_sessions_title, R.drawable.ic_sun),
            e(SchoolPage.Registers, R.string.nav_registers, R.drawable.ic_clipboard_check),
            e(SchoolPage.Outstanding, R.string.outstanding_title, R.drawable.ic_clipboard_check),
            e(SchoolPage.AbsentPupils, R.string.absent_today_title, R.drawable.ic_user),
            e(SchoolPage.ReleaseQueue, R.string.release_queue_title, R.drawable.ic_log_out),
            e(SchoolPage.Scan, R.string.nav_scan, R.drawable.ic_camera),
            e(SchoolPage.AttendanceSettings, R.string.attendance_settings_title, R.drawable.ic_settings),
        ),
    ),
    DrawerSection(
        R.string.nav_section_finance,
        listOf(e(SchoolPage.Tuition, R.string.fees_follow_up_title, R.drawable.ic_wallet)),
    ),
    DrawerSection(
        R.string.nav_section_admin,
        listOf(
            e(SchoolPage.PeopleAdmin, R.string.admin_nav_people, R.drawable.ic_user_plus),
            e(SchoolPage.Employees, R.string.employees_directory_title, R.drawable.ic_users),
            e(SchoolPage.Settings, R.string.settings_title, R.drawable.ic_settings),
            e(SchoolPage.Campuses, R.string.admin_nav_campuses, R.drawable.ic_school),
            e(SchoolPage.Grants, R.string.admin_nav_grants, R.drawable.ic_shield_check),
            e(SchoolPage.Audit, R.string.admin_nav_audit, R.drawable.ic_file_text),
            e(SchoolPage.Support, R.string.admin_nav_support, R.drawable.ic_circle_help),
        ),
    ),
)

/** The sections the person may use: refused pages and then empty sections are dropped (FR-005). */
internal fun schoolSections(access: SchoolAccess): List<DrawerSection> =
    SECTIONS.map { s ->
        s.copy(
            entries = s.entries.filter {
                access.allows(it.page) && (it.page != SchoolPage.Suggestions || suggestionsOffered(access)) &&
                    (it.page != SchoolPage.BehaviourNotes || access.role == "director") // 040 behaviour notes: the feed is the direction's
            },
        )
    }.filter { it.entries.isNotEmpty() }

/** The wide-screen side sheet: the same model, with Home and Messages first (022 FR-014). */
internal fun sheetSections(access: SchoolAccess): List<DrawerSection> =
    listOf(
        DrawerSection(
            null,
            listOf(
                e(SchoolPage.Home, R.string.nav_home, R.drawable.ic_house),
                barEntry(messagesRoot(access)),
            ).filter { access.allows(it.page) },
        ),
    ) + schoolSections(access)

/** The bottom bar item of a page (label and icon); the bar's pages come from [barPages]. */
internal fun barEntry(page: SchoolPage): DrawerEntry = when (page) {
    SchoolPage.Home -> e(page, R.string.nav_home, R.drawable.ic_house)
    SchoolPage.Week -> e(page, R.string.nav_timetable, R.drawable.ic_calendar_days)
    SchoolPage.Registers -> e(page, R.string.nav_registers, R.drawable.ic_clipboard_check)
    SchoolPage.Scan -> e(page, R.string.nav_scan, R.drawable.ic_camera)
    SchoolPage.Conversations -> e(page, R.string.nav_messages, R.drawable.ic_message_circle)
    // a role without chat (student) has the announcements as its tab
    SchoolPage.Inbox -> e(page, R.string.inbox_title, R.drawable.ic_inbox)
    SchoolPage.School -> e(page, R.string.nav_school, R.drawable.ic_layout_grid)
    SchoolPage.FamilyAttendance -> e(page, R.string.nav_attendance, R.drawable.ic_clipboard_check)
    SchoolPage.FamilyWeek -> e(page, R.string.nav_week, R.drawable.ic_calendar_days)
    else -> error("Not a bar page: $page")
}

/** The favourites of [access] as rows: the section entry, or the bar entry for Messages, or the search row. */
internal fun favouriteEntries(access: SchoolAccess): List<DrawerEntry> {
    val known = SECTIONS.flatMap { it.entries }.associateBy { it.page }
    return favourites(access).map { page ->
        known[page] ?: when (page) {
            SchoolPage.Inbox, SchoolPage.Conversations -> barEntry(page)
            SchoolPage.Search -> e(page, R.string.search_label, R.drawable.ic_search)
            else -> error("No entry for favourite $page")
        }
    }
}
