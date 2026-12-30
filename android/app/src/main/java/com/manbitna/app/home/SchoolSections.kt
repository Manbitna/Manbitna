package com.manbitna.app.home

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import com.manbitna.app.R

/*
 * Where every page lives (051; contracts/navigation.md): the entries, their tabs and the rows of
 * «إدارة المدرسة». The same table as the web's `places.rs`; `cargo run -p tokens -- parity` compares them,
 * so keep one `place(` or `tab(` per line with its id first.
 */

/** A tab or a row: [id] is the web's, and the page it opens decides who sees it. */
internal data class PlaceTab(val id: String, val page: SchoolPage, @StringRes val label: Int)

internal data class Place(val id: String, @StringRes val label: Int, @DrawableRes val icon: Int, val tabs: List<PlaceTab>)

private fun tab(id: String, page: SchoolPage, @StringRes label: Int) = PlaceTab(id, page, label)

private fun place(id: String, @StringRes label: Int, @DrawableRes icon: Int, vararg tabs: PlaceTab) = Place(id, label, icon, tabs.toList())

private val OFFICE_PLACES = listOf(
    place(
        "notification-center", R.string.notification_center_title, R.drawable.ic_bell,
        tab("notification-center", SchoolPage.NotificationCenter, R.string.notification_center_title),
    ),
    place(
        "today", R.string.place_today, R.drawable.ic_sun,
        tab("today", SchoolPage.Today, R.string.today_sessions_title),
        tab("late-registers", SchoolPage.Outstanding, R.string.outstanding_title),
        tab("absent", SchoolPage.AbsentPupils, R.string.place_absent),
        tab("cover", SchoolPage.CoverDesk, R.string.place_cover),
        tab("release", SchoolPage.ReleaseQueue, R.string.place_release),
    ),
    place(
        "week", R.string.nav_timetable, R.drawable.ic_calendar_days,
        tab("timetable", SchoolPage.Week, R.string.nav_week),
        tab("activities", SchoolPage.Activities, R.string.activities_title),
        tab("closures", SchoolPage.Calendar, R.string.calendar_tab_exceptions),
        tab("changes", SchoolPage.Timetables, R.string.place_versions),
    ),
    place(
        "students", R.string.students_directory_title, R.drawable.ic_graduation_cap,
        tab("students", SchoolPage.Students, R.string.students_directory_title),
        tab("guardians", SchoolPage.Guardians, R.string.guardians_directory_title),
        tab("behaviour-notes", SchoolPage.BehaviourNotes, R.string.behaviour_feed_title),
    ),
    place(
        "groups", R.string.groups_title, R.drawable.ic_users,
        tab("groups", SchoolPage.Groups, R.string.groups_title),
    ),
    place(
        "staff", R.string.teachers_directory_title, R.drawable.ic_user,
        tab("staff", SchoolPage.Staff, R.string.teachers_directory_title),
    ),
    place(
        "paper", R.string.paper_title, R.drawable.ic_printer,
        tab("sheets", SchoolPage.Paper, R.string.paper_title),
    ),
    place(
        "employees", R.string.employees_directory_title, R.drawable.ic_id_card,
        tab("employees", SchoolPage.Employees, R.string.employees_directory_title),
    ),
    place(
        "tuition", R.string.nav_section_finance, R.drawable.ic_wallet,
        tab("tuition", SchoolPage.Tuition, R.string.fees_follow_up_title),
    ),
)

private val TEACHER_PLACES = listOf(
    place(
        "week", R.string.schedule_teacher_title, R.drawable.ic_calendar_days,
        tab("my-week", SchoolPage.Week, R.string.nav_week),
        tab("registers", SchoolPage.Registers, R.string.nav_registers),
        tab("my-absences", SchoolPage.MyAbsences, R.string.absence_my_title),
        tab("cover", SchoolPage.CoverDesk, R.string.cover_desk_title),
    ),
    place(
        "groups", R.string.groups_teacher_title, R.drawable.ic_users,
        tab("my-groups", SchoolPage.Groups, R.string.groups_teacher_title),
        tab("my-behaviour-notes", SchoolPage.MyBehaviourNotes, R.string.behaviour_mine_title),
    ),
)

/** The finance officer's two entries; the office's «المالية» is the same page. */
private val FINANCE_PLACES = listOf(
    place(
        "tuition", R.string.nav_section_finance, R.drawable.ic_wallet,
        tab("tuition", SchoolPage.Tuition, R.string.fees_follow_up_title),
    ),
    place(
        "students", R.string.students_directory_title, R.drawable.ic_graduation_cap,
        tab("students", SchoolPage.Students, R.string.students_directory_title),
    ),
)

internal data class AdminRow(val tab: PlaceTab, @DrawableRes val icon: Int, @StringRes val hint: Int? = null) {
    /** The calendar opens on one section, named by the row's id. */
    val route: SchoolRoute get() = SchoolRoute(tab.page, relatedId = tab.id.takeIf { tab.page == SchoolPage.Calendar })
}

internal data class AdminGroup(@StringRes val label: Int, val rows: List<AdminRow>)

private fun row(id: String, page: SchoolPage, @StringRes label: Int, @DrawableRes icon: Int, @StringRes hint: Int? = null) =
    AdminRow(tab(id, page, label), icon, hint)

private val ADMIN = listOf(
    AdminGroup(
        R.string.nav_school,
        listOf(
            row("settings", SchoolPage.Settings, R.string.place_settings, R.drawable.ic_school, R.string.place_settings_hint),
            row("campuses", SchoolPage.Campuses, R.string.admin_nav_campuses, R.drawable.ic_house, R.string.place_campuses_hint),
            row("inventory", SchoolPage.Inventory, R.string.inventory_title, R.drawable.ic_layout_grid, R.string.place_inventory_hint),
        ),
    ),
    AdminGroup(
        R.string.place_group_year,
        listOf(
            row("years", SchoolPage.Calendar, R.string.calendar_tab_years, R.drawable.ic_calendar),
            row("programmes", SchoolPage.Calendar, R.string.calendar_tab_programmes, R.drawable.ic_book_open),
            row("rooms", SchoolPage.Calendar, R.string.calendar_tab_rooms, R.drawable.ic_list),
        ),
    ),
    AdminGroup(
        R.string.place_group_accounts,
        listOf(
            row("people", SchoolPage.PeopleAdmin, R.string.place_people, R.drawable.ic_user_plus, R.string.place_people_hint),
            row("grants", SchoolPage.Grants, R.string.admin_nav_grants, R.drawable.ic_shield_check, R.string.place_grants_hint),
            row("support", SchoolPage.Support, R.string.admin_nav_support, R.drawable.ic_circle_help),
            row("audit", SchoolPage.Audit, R.string.admin_nav_audit, R.drawable.ic_file_text),
        ),
    ),
    AdminGroup(
        R.string.place_group_rules,
        listOf(
            row("attendance-settings", SchoolPage.AttendanceSettings, R.string.attendance_settings_title, R.drawable.ic_clipboard_check, R.string.place_attendance_hint),
        ),
    ),
)

private fun visible(access: SchoolAccess, page: SchoolPage) = access.allows(page) &&
    (page != SchoolPage.BehaviourNotes || access.role == "director") // 040: the feed is the direction's
    && (page != SchoolPage.Suggestions || suggestionsOffered(access))

/** The entries of the role with the tabs the person may open; an entry without one is dropped. */
internal fun places(access: SchoolAccess): List<Place> = when (access.role) {
    "director", "administrator" -> OFFICE_PLACES
    "teacher" -> TEACHER_PLACES
    "finance_officer" -> FINANCE_PLACES
    else -> emptyList()
}.map { p -> p.copy(tabs = p.tabs.filter { visible(access, it.page) }) }
    .filter { it.tabs.isNotEmpty() && (it.id != "paper" || access.paperTeachers) }

/** A view of a tab counts as the tab's page. */
internal fun viewOwner(page: SchoolPage): SchoolPage = when (page) {
    SchoolPage.ExtraSessions -> SchoolPage.Today
    SchoolPage.OfficeAbsences -> SchoolPage.CoverDesk
    SchoolPage.Changes -> SchoolPage.Timetables
    else -> page
}

/** The entry of the side sheet a page belongs to. */
internal fun sheetOwner(access: SchoolAccess, page: SchoolPage): SchoolPage {
    val owner = viewOwner(drawerOwner(page))
    places(access).firstOrNull { p -> p.tabs.any { it.page == owner } }?.let { return it.tabs.first().page }
    return if (adminGroups(access).any { g -> g.rows.any { it.tab.page == owner } }) SchoolPage.Admin else owner
}

/** The tabs shown on [page]: empty when it is not a tab or its entry has only one. */
internal fun placeTabs(access: SchoolAccess, page: SchoolPage): List<PlaceTab> {
    val owner = viewOwner(page)
    return places(access).firstOrNull { p -> p.tabs.any { it.page == owner } }?.tabs?.takeIf { it.size > 1 }.orEmpty()
}

/** «إدارة المدرسة» (FR-008): the groups with a row the person may open. */
internal fun adminGroups(access: SchoolAccess): List<AdminGroup> =
    if (access.role !in OFFICE_ROLES) emptyList()
    else ADMIN.map { g -> g.copy(rows = g.rows.filter { access.allows(it.tab.page) }) }.filter { it.rows.isNotEmpty() }

private fun e(page: SchoolPage, @StringRes label: Int, @DrawableRes icon: Int) = DrawerEntry(page, label, icon)

/** The office's «المدرسة» (FR-018): the entries the bar has no room for, then «إدارة المدرسة», each with a line. */
internal fun schoolList(access: SchoolAccess): List<Pair<Place, Int>> {
    if (access.role !in OFFICE_ROLES) return emptyList()
    val admin = place("admin", R.string.nav_administration, R.drawable.ic_settings, tab("admin", SchoolPage.Admin, R.string.nav_administration))
    return (places(access) + admin).mapNotNull { p ->
        val line = when (p.id) {
            "week" -> R.string.school_line_week
            "students" -> if (access.role == "director") R.string.school_line_students else R.string.school_line_students_admin
            "groups" -> R.string.school_line_groups
            "staff" -> R.string.school_line_staff
            "paper" -> R.string.school_line_paper
            "employees" -> R.string.school_line_employees
            "tuition" -> R.string.school_line_tuition
            "admin" -> R.string.school_line_admin
            else -> return@mapNotNull null
        }
        p to line
    }
}

/** The wide-screen side sheet: the same entries, flat, with Home and Messages (022 FR-014). */
internal fun sheetEntries(access: SchoolAccess): List<DrawerEntry> =
    (
        listOf(e(SchoolPage.Home, R.string.nav_home, R.drawable.ic_house)) +
            places(access).map { e(it.tabs.first().page, it.label, it.icon) } +
            barEntry(messagesRoot(access)) +
            e(SchoolPage.Admin, R.string.nav_administration, R.drawable.ic_settings)
        ).filter { access.allows(it.page) }

/** What waits behind a bar item: its entry's figure, or for «المدرسة» nothing. */
internal fun barBadge(access: SchoolAccess, page: SchoolPage, counts: com.manbitna.app.api.MenuCounts): Int? =
    places(access).firstOrNull { p -> p.tabs.first().page == page }?.let { p -> counts.entry(p.tabs.map { it.id }) }?.takeIf { it > 0 }

/** The counts on screen: read by the bar, «المدرسة», the tabs and the home's bell. */
internal val LocalMenuCounts = androidx.compose.runtime.compositionLocalOf { com.manbitna.app.api.MenuCounts() }

/** The bottom bar item of a page (label and icon); the bar's pages come from [barPages]. */
internal fun barEntry(page: SchoolPage): DrawerEntry = when (page) {
    SchoolPage.Home -> e(page, R.string.nav_home, R.drawable.ic_house)
    SchoolPage.Today -> e(page, R.string.place_today, R.drawable.ic_sun)
    SchoolPage.Week -> e(page, R.string.schedule_teacher_title, R.drawable.ic_calendar_days)
    SchoolPage.Groups -> e(page, R.string.groups_teacher_title, R.drawable.ic_users)
    SchoolPage.Tuition -> e(page, R.string.nav_section_finance, R.drawable.ic_wallet)
    SchoolPage.Students -> e(page, R.string.students_directory_title, R.drawable.ic_graduation_cap)
    SchoolPage.Scan -> e(page, R.string.nav_scan, R.drawable.ic_camera)
    SchoolPage.Conversations -> e(page, R.string.nav_messages, R.drawable.ic_message_circle)
    // a role without chat (student) has the announcements as its tab
    SchoolPage.Inbox -> e(page, R.string.inbox_title, R.drawable.ic_inbox)
    SchoolPage.School -> e(page, R.string.nav_school, R.drawable.ic_layout_grid)
    SchoolPage.FamilyAttendance -> e(page, R.string.nav_attendance, R.drawable.ic_clipboard_check)
    SchoolPage.FamilyWeek -> e(page, R.string.nav_week, R.drawable.ic_calendar_days)
    else -> error("Not a bar page: $page")
}
