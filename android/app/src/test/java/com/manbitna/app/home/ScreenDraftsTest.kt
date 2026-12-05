package com.manbitna.app.home

import org.junit.Assert.assertEquals
import org.junit.Test

class ScreenDraftsTest {
    @Test
    fun `a recreated form keeps text only for the same entry and scope`() {
        val drafts = ScopedEntryDrafts()
        assertEquals("typed draft", drafts.remember("session-a/school-a/teacher", 1, "absence") { "typed draft" })
        assertEquals("typed draft", drafts.remember("session-a/school-a/teacher", 1, "absence") { "" })
        assertEquals("", drafts.remember("session-a/school-a/teacher", 2, "absence") { "" })
        assertEquals("", drafts.remember("session-a/school-b/teacher", 1, "absence") { "" })
        assertEquals("", drafts.remember("session-a/school-a/teacher", 1, "absence") { "" })
    }

    @Test
    fun `a popped entry cannot leak its draft into a new form`() {
        val drafts = ScopedEntryDrafts()
        drafts.remember("one-school", 2, "enrol") { "first" }
        drafts.drop(2)
        assertEquals("new", drafts.remember("one-school", 2, "enrol") { "new" })
    }
}
