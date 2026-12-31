package com.manbitna.app.home.family

import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.FamilyCard
import com.manbitna.app.api.FamilyCardItem
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.api.familyDismissJson
import com.manbitna.app.api.parseFamilyCard
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 066 T063 (FR-032 to FR-032b): one card for each child, hidden by «فهمت». Fictional data. */
@RunWith(RobolectricTestRunner::class) // org.json
@Config(sdk = [34])
class FamilyChangeCardsTest {

    private val card = FamilyCard(
        "st-1", "آدم", listOf(FamilyCardItem("timetable_change", "c-1", "الأولى أ", "10:30", "once", before = "08:00")), more = 0,
    )

    private inner class Api : FakeSchedulingApi() {
        val dismissed = mutableListOf<FamilyCard>()
        var offline = false
        override suspend fun listFamilyChangeCards() = listOf(card)
        override suspend fun dismissFamilyChangeCard(card: FamilyCard) {
            if (offline) throw ProblemException(TransportFailure.Offline.problem())
            dismissed.add(card)
        }
    }

    @Test
    fun gotItHidesTheCardOnceTheSchoolHasIt() = runBlocking {
        val api = Api()
        val model = FamilyChangeCardsModel(api)
        model.load()
        assertEquals(listOf(card), model.cards)

        api.offline = true
        model.dismiss(card)
        assertEquals("a lost answer keeps the card", listOf(card), model.cards)
        assertEquals(0, model.problem?.status)

        api.offline = false
        model.dismiss(card)
        assertTrue(model.cards.isEmpty())
        assertEquals(listOf(card), api.dismissed)
    }

    @Test
    fun readsAndAnswersTheContract() {
        val read = parseFamilyCard(
            JSONObject(
                """{"studentId":"st-1","childName":"آدم","more":2,"items":[
                {"source":"extra_session","id":"e-1","group":"الأولى أ","now":"السبت 10:00","scope":"once"},
                {"source":"timetable_change","id":"c-1","group":"الأولى أ","before":"08:00","now":"10:30","room":"غرفة ٢","scope":"weekly","from":"2027-01-12"}]}""",
            ),
        )
        assertEquals(2, read.more)
        assertNull(read.items[0].before)
        assertEquals("2027-01-12", read.items[1].from)
        val sent = familyDismissJson(read)
        assertEquals("st-1", sent.getString("studentId"))
        assertEquals("e-1", sent.getJSONArray("items").getJSONObject(0).getString("id"))
        assertEquals("timetable_change", sent.getJSONArray("items").getJSONObject(1).getString("source"))
    }
}
