package com.manbitna.app.api

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * One HTTP exchange against `/api/v1/m/{membershipId}`: the 2xx JSON text, or the server's problem as a
 * [ProblemException]. Offline, timeouts and non-JSON answers fail as a transport problem (015 FR-030).
 * The 022 clients (home, search, tuition, inventory) share it.
 */
internal class MembershipHttp(
    baseUrl: String,
    private val membershipId: String,
    private val bearerToken: String,
    private val language: () -> String? = { null },
) {
    private val root = schoolApiRoot(baseUrl)

    /** [body] is a JSONObject or a JSONArray. */
    suspend fun request(method: String, path: String, body: Any? = null, pdf: Boolean = false): String =
        withContext(Dispatchers.IO) {
            translatingTransport {
                val conn = (URL("$root/api/v1/m/$membershipId$path").openConnection() as HttpURLConnection).apply {
                    requestMethod = method
                    connectTimeout = CONNECT_TIMEOUT_MS
                    readTimeout = READ_TIMEOUT_MS
                    setRequestProperty("Accept", if (pdf) "application/pdf" else "application/json")
                    setRequestProperty("Authorization", "Bearer $bearerToken")
                    language()?.takeIf { it.isNotBlank() }?.let { setRequestProperty("Accept-Language", it) }
                    if (body != null) {
                        doOutput = true
                        setRequestProperty("Content-Type", "application/json")
                    }
                }
                try {
                    if (body != null) conn.outputStream.use { it.write(body.toString().toByteArray(Charsets.UTF_8)) }
                    val code = conn.responseCode
                    com.manbitna.api.DataRevision.record(method, code)
                    val stream = if (code in 200..299) conn.inputStream else conn.errorStream
                    // A PDF is bytes: Latin-1 keeps every one through the String.
                    val charset = if (pdf && code in 200..299) Charsets.ISO_8859_1 else Charsets.UTF_8
                    val text = stream?.bufferedReader(charset)?.use { it.readText() }.orEmpty()
                    if (code !in 200..299) throw ProblemException(parseProblem(code, text))
                    if (pdf) text else requireJsonBody(text)
                } finally {
                    conn.disconnect()
                }
            }
        }

    suspend fun get(path: String, vararg query: Pair<String, String?>): JSONObject =
        JSONObject(request("GET", path + queryString(query)))

    /** A printable document, answered as a PDF (045). */
    suspend fun getPdf(path: String, vararg query: Pair<String, String?>): ByteArray =
        request("GET", path + queryString(query), pdf = true).toByteArray(Charsets.ISO_8859_1)

    suspend fun getArray(path: String, vararg query: Pair<String, String?>): JSONArray =
        JSONArray(request("GET", path + queryString(query)))

    private fun queryString(query: Array<out Pair<String, String?>>): String =
        query.filter { !it.second.isNullOrEmpty() }
            .joinToString("&") { (k, v) -> "$k=${URLEncoder.encode(v!!, "UTF-8")}" }
            .let { if (it.isEmpty()) "" else "?$it" }
}

internal fun JSONObject.str(key: String): String? = if (isNull(key) || !has(key)) null else optString(key).ifEmpty { null }
internal fun JSONObject.int(key: String): Int? = if (isNull(key) || !has(key)) null else optInt(key)
internal fun JSONObject.long(key: String): Long? = if (isNull(key) || !has(key)) null else optLong(key)
internal fun JSONObject.obj(key: String): JSONObject? = if (isNull(key) || !has(key)) null else optJSONObject(key)
internal fun JSONObject.list(key: String): JSONArray = optJSONArray(key) ?: JSONArray()
internal fun <T> JSONArray.mapJson(transform: (JSONObject) -> T): List<T> =
    List(length()) { i -> transform(getJSONObject(i)) }
internal fun JSONArray.strings(): List<String> = List(length()) { i -> getString(i) }
