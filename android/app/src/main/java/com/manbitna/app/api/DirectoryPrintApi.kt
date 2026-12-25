package com.manbitna.app.api

/** The printable lists (046 FR-023): the PDF of the selected rows of a list, or of every result of its state. */
fun interface DirectoryPrintApi {
    /** `POST /{path}` of a list's print. */
    suspend fun list(path: String, state: org.json.JSONObject): ByteArray

    /** 049: `POST /{path}/insurance`; the path may carry a query. */
    suspend fun insure(path: String, body: org.json.JSONObject) {}
}

class HttpDirectoryPrintApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : DirectoryPrintApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun list(path: String, state: org.json.JSONObject): ByteArray =
        http.request("POST", "/$path", state, pdf = true).toByteArray(Charsets.ISO_8859_1)

    override suspend fun insure(path: String, body: org.json.JSONObject) {
        val (base, query) = path.split("?", limit = 2).let { it[0] to it.getOrNull(1) }
        http.request("POST", "/$base/insurance" + query?.let { "?$it" }.orEmpty(), body)
    }
}
