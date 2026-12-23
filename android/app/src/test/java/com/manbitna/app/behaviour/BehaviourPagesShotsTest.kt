package com.manbitna.app.behaviour

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.Paparazzi
import com.android.ide.common.rendering.api.SessionParams
import com.manbitna.app.api.BehaviourEvent
import com.manbitna.app.api.BehaviourFamilyCopy
import com.manbitna.app.api.BehaviourForwardPreview
import com.manbitna.app.api.BehaviourNote
import com.manbitna.app.api.BehaviourNoteDetail
import com.manbitna.app.api.BehaviourRecipient
import com.manbitna.app.api.BehaviourStaffMessage
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.followup.RowsScreen
import kotlinx.coroutines.awaitCancellation
import org.json.JSONObject
import com.manbitna.app.api.BehaviourTermCounts
import com.manbitna.app.api.BehaviourTimeline
import com.manbitna.app.api.BehaviourVersion
import com.manbitna.app.behaviour.BehaviourShots.shot
import org.junit.Rule
import org.junit.Test

/** 040 T037, T048, T060, T066: feed, detail, forward, the family's note and the student tab. Arabic, RTL; fictional data. */
class BehaviourPagesShotsTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = BehaviourShots.phone,
        renderingMode = SessionParams.RenderingMode.SHRINK,
        maxPercentDifference = 1.5,
    )

    private val zone = "Africa/Algiers"

    private fun note(id: String, pupil: String, kind: String, motives: List<String>, status: String, unread: Boolean = false, followUp: String? = null) =
        BehaviourNote(id, "s-$id", pupil, "أمينة بوزيد", kind, motives, "direction", "2026-12-15T09:40:00Z", unread, followUp, status)

    private val notes = listOf(
        note("1", "آدم منصور", "incident", listOf("شجار بسيط مع زميل"), "sent", unread = true),
        note("2", "سلمى ناصر", "praise", listOf("ساعدت زميلتها", "شاركت بفاعلية", "أتقنت الحفظ"), "acknowledged"),
        note("3", "يوسف بن صالح", "concern", listOf("الكلام أثناء الدرس"), "read_by_direction", followUp = "2026-12-22"),
    )

    private object NoSource : QueueSource {
        override suspend fun page(path: String, query: List<Pair<String, String>>) = awaitCancellation()
        override suspend fun print(path: String, body: JSONObject) = ByteArray(0)
        override suspend fun act(path: String, body: JSONObject) = Unit
    }

    private val feed = """{"items":[
        {"id":"1","title":"آدم منصور","second":"حادث · 15 ديسمبر · جديدة","chip_kind":null,"chip_label":null},
        {"id":"2","title":"سلمى ناصر","second":"إشادة · 15 ديسمبر","chip_kind":null,"chip_label":null},
        {"id":"3","title":"يوسف بن صالح","second":"تنبيه · 14 ديسمبر","chip_kind":null,"chip_label":null}],
        "views":[{"key":"","label":"الكل","count":null},{"key":"unread","label":"غير مقروءة","count":null}],
        "filters":[{"name":"kind","label":"النوع","date":false,"choices":[]}],"search":null,"total":3,"truncated":false,"next_cursor":null}"""

    @Composable
    private fun Feed() = RowsScreen(NoSource, "behaviour-notes", "/print", "ملاحظات السلوك", "", preview = JSONObject(feed), onOpen = {})

    private val detail = BehaviourNoteDetail(
        note = note("1", "آدم منصور", "concern", listOf("الكلام أثناء الدرس"), "corrected", followUp = "2026-12-22"),
        versions = listOf(
            BehaviourVersion(1, "incident", listOf("شجار بسيط مع زميل"), null, null, "2026-12-15T09:40:00Z"),
            BehaviourVersion(2, "concern", listOf("الكلام أثناء الدرس"), "تحدّث كثيرًا أثناء التلاوة.", "خطأ في النوع", "2026-12-15T10:05:00Z"),
        ),
        events = listOf(
            BehaviourEvent("sent", "أمينة بوزيد", "2026-12-15T09:40:00Z", null),
            BehaviourEvent("corrected", "أمينة بوزيد", "2026-12-15T10:05:00Z", "خطأ في النوع"),
            BehaviourEvent("direction_read", "نبيلة حداد", "2026-12-15T11:00:00Z", null),
            BehaviourEvent("direction_acknowledged", "نبيلة حداد", "2026-12-15T11:01:00Z", null, actorGender = "female"),
        ),
        canCorrect = true,
        canWithdraw = true,
        familyThreadId = null,
    )

    @Composable
    private fun Detail(director: Boolean) = NoteDetailContent(
        detail, listOf(BehaviourStaffMessage("m1", "نبيلة حداد", "شكرًا، سأتابع مع الأسرة.", "2026-12-15T11:02:00Z")),
        director, zone, null, canCall = director, draft = "", onDraft = {}, onSendMessage = {},
        onAcknowledge = {}, onForward = {}, onCall = {}, onFollowUp = {}, onClearFollowUp = {}, onCorrect = {}, onWithdraw = {},
    )

    private val copy = BehaviourFamilyCopy(
        "سلمى ناصر", "praise", "إشادة", listOf("ساعدت زميلتها", "شاركت بفاعلية"), "مشاركة متميّزة في حلقة اليوم.",
        "أمينة بوزيد", null, "2026-12-15T09:40:00Z", true,
        listOf(
            BehaviourVersion(1, "praise", listOf("ساعدت زميلتها"), null, null, "2026-12-15T09:40:00Z"),
            BehaviourVersion(2, "praise", listOf("ساعدت زميلتها", "شاركت بفاعلية"), "مشاركة متميّزة في حلقة اليوم.", null, "2026-12-15T10:00:00Z"),
        ),
        null,
        authorGender = "female",
    )

    @Test fun feedPhone() = with(BehaviourShots) { paparazzi.shot("feed_390_ar", phone) { Feed() } }
    @Test fun feedLarge() = with(BehaviourShots) { paparazzi.shot("feed_200pct_ar", large) { Feed() } }
    @Test fun feedSmallest() = with(BehaviourShots) { paparazzi.shot("feed_320_ar", smallest) { Feed() } }

    @Test fun detailDirector() = with(BehaviourShots) { paparazzi.shot("detail_director_390_ar", phone) { Detail(true) } }
    @Test fun detailAuthorLarge() = with(BehaviourShots) { paparazzi.shot("detail_author_200pct_ar", large) { Detail(false) } }
    @Test fun detailSmallest() = with(BehaviourShots) { paparazzi.shot("detail_director_320_ar", smallest) { Detail(true) } }

    @Test fun forward() = with(BehaviourShots) {
        paparazzi.shot("forward_390_ar", phone) {
            val preview = BehaviourForwardPreview(
                listOf(BehaviourRecipient("g1", "كريم منصور", "الأب", true), BehaviourRecipient("g2", "ليلى منصور", "الأم", true)),
                copy.copy(studentName = "آدم منصور", kind = "concern", kindLabel = "تنبيه", motiveLabels = listOf("الكلام أثناء الدرس"), corrected = false),
            )
            ForwardSheetContent(preview, ForwardChoice(preview).apply { word = "نرجو المتابعة في البيت." }, null, false, zone) {}
        }
    }

    @Test fun familyCorrected() = with(BehaviourShots) {
        paparazzi.shot("family_note_corrected_390_ar", phone) { FamilyNoteContent(copy, zone, Modifier.padding(16.dp)) }
    }
    @Test fun familyLarge() = with(BehaviourShots) {
        paparazzi.shot("family_note_200pct_ar", large) { FamilyNoteContent(copy.copy(corrected = false), zone, Modifier.padding(16.dp)) }
    }
    @Test fun familyWithdrawn() = with(BehaviourShots) {
        paparazzi.shot("family_note_withdrawn_320_ar", smallest) { FamilyNoteContent(copy.copy(withdrawnReason = "أُرسلت عن التلميذة الخطأ."), zone, Modifier.padding(16.dp)) }
    }

    @Test fun studentTab() = with(BehaviourShots) {
        paparazzi.shot("student_tab_director_390_ar", phone) {
            StudentBehaviourContent(BehaviourTimeline(notes.take(2), BehaviourTermCounts(3, 1, 1, termLabel = "الفصل الأول")), null, director = true, zone, {}, onExport = {})
        }
    }
}
