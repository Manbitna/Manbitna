package com.manbitna.app.api

import org.json.JSONObject

data class InventoryRoom(val id: String, val name: String, val campus: String?)

data class InventoryItem(
    val id: String,
    val number: Int,
    val type: String,
    val roomId: String?,
    val roomName: String?,
    val condition: String,
    val note: String?,
    val retired: Boolean,
)

data class InventoryPage(val items: List<InventoryItem>, val total: Int, val nextCursor: String?)

data class InventoryOptions(val nextNumber: Int, val types: List<String>, val rooms: List<InventoryRoom>)

data class InventoryChange(val field: String, val from: String?, val to: String?)

data class InventoryHistory(val at: String, val actorName: String?, val action: String, val reason: String?, val changes: List<InventoryChange>)

data class InventoryDetail(val item: InventoryItem, val history: List<InventoryHistory>)

/** The fields of an item as the form sends them (021 `ItemFields`; `quantity` only when adding). */
data class InventoryFields(val number: Int?, val type: String, val roomId: String?, val condition: String, val note: String?, val quantity: Int = 1)

/** The inventory endpoints (021 FR-010 to FR-012): the office's numbered list, add, change, retire and restore. */
interface InventoryApi {
    suspend fun list(retired: Boolean, number: Int?, cursor: String?): InventoryPage
    suspend fun options(): InventoryOptions
    suspend fun detail(id: String): InventoryDetail
    suspend fun add(fields: InventoryFields): List<InventoryItem>
    suspend fun update(id: String, fields: InventoryFields): InventoryItem
    suspend fun retire(id: String, reason: String): InventoryItem
    suspend fun restore(id: String, reason: String): InventoryItem
}

class HttpInventoryApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : InventoryApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun list(retired: Boolean, number: Int?, cursor: String?): InventoryPage =
        http.get("/inventory", "retired" to retired.toString(), "number" to number?.toString(), "cursor" to cursor).let {
            InventoryPage(it.list("items").mapJson(::parseItem), it.optInt("total"), it.str("nextCursor"))
        }

    override suspend fun options(): InventoryOptions = http.get("/inventory/options").let { o ->
        InventoryOptions(
            o.optInt("nextNumber", 1),
            o.list("types").strings(),
            o.list("rooms").mapJson { InventoryRoom(it.getString("id"), it.optString("name"), it.str("campus")) },
        )
    }

    override suspend fun detail(id: String): InventoryDetail = http.get("/inventory/$id").let { o ->
        InventoryDetail(
            parseItem(o.getJSONObject("item")),
            o.list("history").mapJson { h ->
                InventoryHistory(
                    h.optString("at"), h.str("actorName"), h.optString("action"), h.str("reason"),
                    h.list("changes").mapJson { c -> InventoryChange(c.optString("field"), c.opt("from")?.takeIf { it != JSONObject.NULL }?.toString(), c.opt("to")?.takeIf { it != JSONObject.NULL }?.toString()) },
                )
            },
        )
    }

    private fun body(f: InventoryFields, adding: Boolean) = JSONObject()
        .put("type", f.type).put("condition", f.condition)
        .put("roomId", f.roomId ?: JSONObject.NULL).put("note", f.note ?: JSONObject.NULL)
        .also { b ->
            f.number?.let { b.put("number", it) }
            if (adding) b.put("quantity", f.quantity)
        }

    override suspend fun add(fields: InventoryFields): List<InventoryItem> =
        JSONObject(http.request("POST", "/inventory", body(fields, true))).list("items").mapJson(::parseItem)

    override suspend fun update(id: String, fields: InventoryFields): InventoryItem {
        require(fields.number != null)
        return parseItem(JSONObject(http.request("PUT", "/inventory/$id", body(fields, false))))
    }

    override suspend fun retire(id: String, reason: String): InventoryItem =
        parseItem(JSONObject(http.request("POST", "/inventory/$id/retire", JSONObject().put("reason", reason))))

    override suspend fun restore(id: String, reason: String): InventoryItem =
        parseItem(JSONObject(http.request("POST", "/inventory/$id/restore", JSONObject().put("reason", reason))))
}

internal fun parseItem(o: JSONObject) = InventoryItem(
    o.getString("id"), o.optInt("number"), o.optString("type"), o.str("roomId"), o.str("roomName"),
    o.optString("condition"), o.str("note"), o.optBoolean("retired"),
)
