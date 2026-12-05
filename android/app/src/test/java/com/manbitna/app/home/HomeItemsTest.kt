package com.manbitna.app.home

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 015 FR-039: home sessions show group, time and room; an item that cannot be read is counted, never printed. */
class HomeItemsTest {
    private fun obj(json: String): JsonObject = Json.parseToJsonElement(json) as JsonObject

    @Test
    fun aSessionReadsAsGroupDayTimeRoomAndTeacher() {
        val read = readHomeItems(
            listOf(
                obj(
                    """{"id":"s-1","group":{"id":"g-1","label":"الأولى أ"},"session_date":"2026-12-06",
                        "start_time":"08:00","end_time":"09:00","status":"scheduled",
                        "room":{"id":"r-1","name":"غرفة ٣"},"teacher":{"id":"t-1","name":"أمينة بوزيد"}}""",
                ),
            ),
        )

        val session = read.items.single() as HomeItem.Session
        assertEquals("الأولى أ", session.group)
        assertEquals("2026-12-06", session.date)
        assertEquals("08:00", session.start)
        assertEquals("09:00", session.end)
        assertEquals("غرفة ٣", session.room)
        assertEquals("أمينة بوزيد", session.teacher)
        assertFalse(session.cancelled)
        assertEquals(0, read.unreadable)
    }

    @Test
    fun aCancelledSessionIsMarkedAndAPersonReadsByName() {
        val read = readHomeItems(
            listOf(
                obj("""{"group":{"label":"الثانية ب"},"start_time":"10:00","end_time":"11:00","status":"cancelled"}"""),
                obj("""{"name":"سلمى بن علي","school_number":"2026-014"}"""),
            ),
        )

        assertTrue((read.items[0] as HomeItem.Session).cancelled)
        val person = read.items[1] as HomeItem.Person
        assertEquals("سلمى بن علي", person.name)
        assertEquals("2026-014", person.detail)
    }

    @Test
    fun anItemOfAnUnknownShapeIsCountedAndNeverBecomesText() {
        val read = readHomeItems(
            listOf(
                obj("""{"id":"x","kind":"something_new","payload":{"a":1}}"""),
                obj("""{"group":{"label":"الأولى أ"},"start_time":"08:00"}"""),
            ),
        )

        assertTrue(read.items.isEmpty())
        assertEquals("both could not be read", 2, read.unreadable)
    }
}
