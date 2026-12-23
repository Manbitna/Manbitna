package com.manbitna.app.api

/** The printable lists (046 FR-023): the PDF of the selected rows of a list, or of every result of its state. */
fun interface DirectoryPrintApi {
    /** `POST /{path}` of a list's print. */
    suspend fun list(path: String, state: org.json.JSONObject): ByteArray
}

class HttpDirectoryPrintApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : DirectoryPrintApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun list(path: String, state: org.json.JSONObject): ByteArray =
        http.request("POST", "/$path", state, pdf = true).toByteArray(Charsets.ISO_8859_1)
}
