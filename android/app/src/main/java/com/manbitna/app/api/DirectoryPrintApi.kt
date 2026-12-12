package com.manbitna.app.api

/** What the list on screen is filtered by, carried into the printed document so it prints what was seen (018 FR-007). */
class PrintFilters(var q: String = "", var status: String? = null, var attention: String? = null, var kind: String? = null)

/** The printable office directories (018 FR-007): the same RTL document the web prints, for the system print sheet. */
interface DirectoryPrintApi {
    suspend fun students(filters: PrintFilters = PrintFilters()): String
    suspend fun staff(directory: String, filters: PrintFilters = PrintFilters()): String
}

class HttpDirectoryPrintApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : DirectoryPrintApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun students(filters: PrintFilters): String =
        http.getHtml("/students/print", "q" to filters.q.trim(), "status" to filters.status, "attention" to filters.attention)

    override suspend fun staff(directory: String, filters: PrintFilters): String =
        http.getHtml("/staff/print", "directory" to directory, "q" to filters.q.trim(), "kind" to filters.kind)
}
