package com.manbitna.app.api

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Test

class DirectoryPrintPagingTest {
    private fun doc(rows: List<String>, next: String?) =
        "<table><tbody>" + rows.joinToString("") { "<tr><td>$it</td></tr>" } + "</tbody></table>" +
            (next?.let { """<form><input type="hidden" name="cursor" value="$it"></form>""" } ?: "")

    @Test fun joinsEveryBatchIntoTheFirstTable() = runBlocking {
        val pages = mapOf(null to doc(listOf("a", "b"), "2"), "2" to doc(listOf("c"), "3"), "3" to doc(listOf("d"), null))
        val html = allPages { pages.getValue(it) }
        assertEquals(listOf("a", "b", "c", "d"), Regex("<td>(.*?)</td>").findAll(html).map { it.groupValues[1] }.toList())
    }

    @Test fun stopsWhenTheCursorRepeats() = runBlocking {
        var calls = 0
        allPages { calls++; doc(listOf("x"), "7") }
        assertEquals(2, calls)
    }
}
