package com.manbitna.app.api

/**
 * The hand-written scheduling (003) and attendance (004) clients for one membership and session.
 * They append `/api/v1` themselves, so the base URL loses it here.
 */
class SchoolClients(apiBaseUrl: String, membershipId: String, token: String) {
    private val root = apiBaseUrl.trimEnd('/').removeSuffix("/api/v1")
    val attendance: AttendanceApi = HttpAttendanceApi(root, membershipId, token)
    val scheduling: SchedulingApi = HttpSchedulingApi(root, membershipId, token)
}
