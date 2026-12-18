package com.manbitna.app.home

/** 032: the layout is chosen by the selected role, never by grants. Grants only remove pages inside it. */
internal enum class LayoutKind { Hub, Simple }

/** Roles that get the School tab. Anything else, including an unknown role, gets the Simple layout (FR-019). */
internal val HUB_ROLES = setOf("director", "administrator", "teacher", "finance_officer")

internal fun layoutKind(role: String): LayoutKind = if (role in HUB_ROLES) LayoutKind.Hub else LayoutKind.Simple

/**
 * The bottom bar, first item on the right in Arabic. The Hub layout is Home, the role's working page,
 * the scanner, Messages (the Inbox page) and the School tab; a page the person may not open is left out,
 * so the scanner hides without its grant and a finance officer has no working page.
 */
/** The Messages tab opens the chat list; a role without chat (student, operator) opens the announcements. */
internal fun messagesRoot(access: SchoolAccess): SchoolPage =
    if (access.allows(SchoolPage.Conversations)) SchoolPage.Conversations else SchoolPage.Inbox

internal fun barPages(access: SchoolAccess): List<SchoolPage> = when (layoutKind(access.role)) {
    LayoutKind.Hub -> listOf(
        SchoolPage.Home,
        if (access.role == "teacher") SchoolPage.Registers else SchoolPage.Week,
        SchoolPage.Scan,
        messagesRoot(access),
        SchoolPage.School,
    ).filter(access::allows)
    LayoutKind.Simple -> listOf(SchoolPage.Home, SchoolPage.FamilyAttendance, SchoolPage.FamilyWeek, messagesRoot(access))
        .filter(access::allows)
}

/** Up to three fixed (one row of tiles) shortcuts for the School tab (FR-008); a page the person may not open is skipped. */
internal fun favourites(access: SchoolAccess): List<SchoolPage> {
    val wanted = when (access.role) {
        "director", "administrator" -> listOf(SchoolPage.Students, SchoolPage.Outstanding, SchoolPage.Tuition)
        "finance_officer" -> listOf(SchoolPage.Tuition, SchoolPage.Students, SchoolPage.Search)
        else -> emptyList()
    }
    return wanted.filter(access::allows).take(3)
}
