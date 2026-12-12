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

    override suspend fun students(filters: PrintFilters): String = allPages { cursor ->
        http.getHtml("/students/print", "q" to filters.q.trim(), "status" to filters.status, "attention" to filters.attention, "cursor" to cursor)
    }

    override suspend fun staff(directory: String, filters: PrintFilters): String = allPages { cursor ->
        http.getHtml("/staff/print", "directory" to directory, "q" to filters.q.trim(), "kind" to filters.kind, "cursor" to cursor)
    }
}

private val NEXT_CURSOR = Regex("""name="cursor" value="([^"]+)"""")
private val ROWS = Regex("""<tbody>(.*?)</tbody>""", RegexOption.DOT_MATCHES_ALL)

/** At most this many documents of 100 rows are joined, so one print never fetches without bound. */
internal const val MAX_PRINT_PAGES = 20

/**
 * A document holds 100 rows and a hidden `cursor` field for the next batch (018 FR-007). The next batches' rows
 * are appended to the first document's table, so the system print sheet shows one list.
 */
internal suspend fun allPages(fetch: suspend (String?) -> String): String {
    val first = fetch(null)
    var html = first
    var cursor = NEXT_CURSOR.find(first)?.groupValues?.get(1)
    var pages = 1
    while (cursor != null && pages < MAX_PRINT_PAGES) {
        val next = fetch(cursor)
        val rows = ROWS.find(next)?.groupValues?.get(1) ?: break
        html = html.replace("</tbody>", rows + "</tbody>")
        cursor = NEXT_CURSOR.find(next)?.groupValues?.get(1)?.takeIf { it != cursor }
        pages++
    }
    return html
}
