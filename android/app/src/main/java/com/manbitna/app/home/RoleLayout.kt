package com.manbitna.app.home

/** 050 FR-017: the bar is chosen by the selected role, never by grants. Grants only remove pages inside it. */
internal val OFFICE_ROLES = setOf("director", "administrator")

/** The Messages tab opens the chat list; a role without chat (student, operator) opens the announcements. */
internal fun messagesRoot(access: SchoolAccess): SchoolPage =
    if (access.allows(SchoolPage.Conversations)) SchoolPage.Conversations else SchoolPage.Inbox

/**
 * The bottom bar, first item on the right in Arabic (contracts/navigation.md "Phone bars"). A page the
 * person may not open is left out, so the scanner hides without its grant.
 */
internal fun barPages(access: SchoolAccess): List<SchoolPage> = when (access.role) {
    "director", "administrator" -> listOf(SchoolPage.Home, SchoolPage.Today, SchoolPage.Scan, messagesRoot(access), SchoolPage.School)
    "teacher" -> listOf(SchoolPage.Home, SchoolPage.Week, SchoolPage.Scan, SchoolPage.Groups, messagesRoot(access))
    "finance_officer" -> listOf(SchoolPage.Home, SchoolPage.Tuition, SchoolPage.Students, messagesRoot(access))
    else -> listOf(SchoolPage.Home, SchoolPage.FamilyAttendance, SchoolPage.FamilyWeek, messagesRoot(access))
}.filter(access::allows)
