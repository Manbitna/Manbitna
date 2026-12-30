package com.manbitna.app.api

import com.manbitna.app.home.DataPage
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

data class InventoryOptions(val nextNumber: Int, val types: List<String>, val rooms: List<InventoryRoom>)

data class InventoryChange(val field: String, val from: String?, val to: String?)

data class InventoryHistory(val at: String, val actorName: String?, val action: String, val reason: String?, val changes: List<InventoryChange>)

data class InventoryDetail(val item: InventoryItem, val history: List<InventoryHistory>)

/** The fields of an item as the form sends them (021 `ItemFields`; `quantity` only when adding). */
data class InventoryFields(val number: Int?, val type: String, val roomId: String?, val condition: String, val note: String?, val quantity: Int = 1)

/** The inventory endpoints (021 FR-010 to FR-012): the office's numbered list, add, change, retire and restore. */
interface InventoryApi {
    /** The numbered list on the data view (046): `view`, `q` (a number), `room` (`none` or an id), `type`. */
    suspend fun browse(query: Map<String, String>, cursor: String?): DataPage<InventoryItem>
    suspend fun options(): InventoryOptions
    suspend fun detail(id: String): InventoryDetail
    suspend fun add(fields: InventoryFields): List<InventoryItem>
    suspend fun update(id: String, fields: InventoryFields): InventoryItem
    suspend fun retire(id: String, reason: String): InventoryItem
    suspend fun restore(id: String, reason: String): InventoryItem

    /** 021 FR-013: changes the selected items, all or none; returns how many changed. */
    suspend fun changeMany(change: InventoryBulk, selection: JSONObject): Int = error("not supported")
}

/** What a selection of items goes through (021 `InventoryBulk`). */
sealed interface InventoryBulk {
    /** [roomId] null takes the items out of their room. */
    data class Move(val roomId: String?) : InventoryBulk
    data class Condition(val condition: String) : InventoryBulk
    data class Retire(val reason: String) : InventoryBulk
}

/** The body of `POST /inventory/bulk`: [selection] is what the list prints (`ids`, or `all` with the list's state). */
internal fun bulkBody(change: InventoryBulk, selection: JSONObject): JSONObject = JSONObject().apply {
    for (key in listOf("ids", "all", "view", "q", "filters")) selection.opt(key)?.let { put(key, it) }
    when (change) {
        is InventoryBulk.Move -> put("change", "move").put("roomId", change.roomId ?: JSONObject.NULL)
        is InventoryBulk.Condition -> put("change", "condition").put("condition", change.condition)
        is InventoryBulk.Retire -> put("change", "retire").put("reason", change.reason)
    }
}

class HttpInventoryApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : InventoryApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun browse(query: Map<String, String>, cursor: String?): DataPage<InventoryItem> {
        val room = query["room"]
        val answer = http.get(
            "/inventory", "view" to query["view"], "number" to query["q"], "type" to query["type"],
            "roomId" to room?.takeIf { it != "none" }, "noRoom" to "true".takeIf { room == "none" }, "cursor" to cursor,
        )
        return DataPage(
            answer.list("items").mapJson(::parseItem), answer.str("nextCursor"),
            answer.list("views").mapJson { it.getString("key") to it.getInt("count") }, answer.optInt("total"),
        )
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

    override suspend fun changeMany(change: InventoryBulk, selection: JSONObject): Int =
        JSONObject(http.request("POST", "/inventory/bulk", bulkBody(change, selection))).optInt("changed")
}

internal fun parseItem(o: JSONObject) = InventoryItem(
    o.getString("id"), o.optInt("number"), o.optString("type"), o.str("roomId"), o.str("roomName"),
    o.optString("condition"), o.str("note"), o.optBoolean("retired"),
)
