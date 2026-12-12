package com.manbitna.app.api

/** The printable office directories (018 FR-007): the same RTL document the web prints, for the system print sheet. */
interface DirectoryPrintApi {
    suspend fun students(): String
    suspend fun staff(directory: String): String
}

class HttpDirectoryPrintApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : DirectoryPrintApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun students(): String = http.getHtml("/students/print")

    override suspend fun staff(directory: String): String = http.getHtml("/staff/print", "directory" to directory)
}
