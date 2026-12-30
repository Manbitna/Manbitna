package com.manbitna.app.api

/**
 * The hand-written scheduling (003) and attendance (004) clients for one membership and session.
 * They append `/api/v1` themselves, so the base URL loses it here. [language] is sent as
 * `Accept-Language` so the school's problem titles match the app's language; null leaves it out.
 */
class SchoolClients(
    apiBaseUrl: String,
    membershipId: String,
    token: String,
    language: () -> String? = { null },
) {
    private val root = schoolApiRoot(apiBaseUrl)
    val attendance: AttendanceApi = HttpAttendanceApi(root, membershipId, token, language)
    val scheduling: SchedulingApi = HttpSchedulingApi(root, membershipId, token, language)
    val office: OfficeApi = HttpOfficeApi(apiBaseUrl, membershipId, token, language)
    val tuition: TuitionApi = HttpTuitionApi(apiBaseUrl, membershipId, token, language)
    val inventory: InventoryApi = HttpInventoryApi(apiBaseUrl, membershipId, token, language)
    val activities: ActivitiesApi = HttpActivitiesApi(apiBaseUrl, membershipId, token, language)
    val suggestions: SuggestionsApi = HttpSuggestionsApi(apiBaseUrl, membershipId, token, language)
    val conversations: ConversationsApi = HttpConversationsApi(apiBaseUrl, membershipId, token, language)
    val directories: DirectoryPrintApi = HttpDirectoryPrintApi(apiBaseUrl, membershipId, token, language)
    val progress: ProgressApi = HttpProgressApi(apiBaseUrl, membershipId, token, language)
    val presence: com.manbitna.app.presence.PresenceApi = com.manbitna.app.presence.HttpPresenceApi(apiBaseUrl, membershipId, token, language)
    val sessionCancel: com.manbitna.app.sessioncancel.SessionCancelApi = com.manbitna.app.sessioncancel.HttpSessionCancelApi(apiBaseUrl, membershipId, token, language)
    // 061 teachers on paper
    val paper: PaperApi = HttpPaperApi(apiBaseUrl, membershipId, token, language)
    val absenceNotices: AbsenceNoticesApi = HttpAbsenceNoticesApi(apiBaseUrl, membershipId, token, language)
    // 040 behaviour notes
    val behaviour: BehaviourNotesApi = HttpBehaviourNotesApi(apiBaseUrl, membershipId, token, language)
}

/** The host root the hand-written clients extend with `/api/v1/m/{membershipId}`. */
internal fun schoolApiRoot(apiBaseUrl: String): String = apiBaseUrl.trimEnd('/').removeSuffix("/api/v1")
