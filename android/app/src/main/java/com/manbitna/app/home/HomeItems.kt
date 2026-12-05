package com.manbitna.app.home

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** One row of a home section as people read it, never as the object the server sent (015 FR-039). */
internal sealed interface HomeItem {
    /** A class: its group, when, where and with whom. */
    data class Session(
        val group: String,
        val date: String?,
        val start: String,
        val end: String,
        val room: String?,
        val teacher: String?,
        val cancelled: Boolean,
    ) : HomeItem

    /** A person: a child, or a student on the enrolment queue. */
    data class Person(val name: String, val detail: String?) : HomeItem
}

/** The readable rows of a section, and how many items could not be understood (never printed). */
internal data class ReadItems(val items: List<HomeItem>, val unreadable: Int)

private fun JsonObject.text(key: String): String? =
    (this[key] as? JsonPrimitive)?.takeIf { it.isString }?.content?.trim()?.takeIf { it.isNotEmpty() }

private fun JsonObject.child(key: String): JsonObject? = this[key] as? JsonObject

/**
 * Maps the server's home items to typed rows. A session needs its group and both times; a person
 * needs a name. Anything else (an unknown shape, a missing field) is counted as unreadable so the
 * screen can say so in words instead of printing the object.
 */
internal fun readHomeItems(items: List<JsonObject>): ReadItems {
    val read = ArrayList<HomeItem>(items.size)
    var unreadable = 0
    for (item in items) {
        val group = item.child("group")?.text("label")
        val start = item.text("start_time")
        val end = item.text("end_time")
        val name = item.text("name") ?: item.text("name_ar") ?: item.text("name_latin")
        when {
            group != null && start != null && end != null -> read += HomeItem.Session(
                group = group,
                date = item.text("session_date"),
                start = start,
                end = end,
                room = item.child("room")?.text("name"),
                teacher = item.child("teacher")?.text("name"),
                cancelled = item.text("status") == "cancelled",
            )
            name != null -> read += HomeItem.Person(name, item.text("school_number"))
            else -> unreadable++
        }
    }
    return ReadItems(read, unreadable)
}
