package com.manbitna.app.reading

import com.manbitna.app.api.PaperEntry
import com.manbitna.app.api.PaperPupil
import com.manbitna.app.api.PaperSession
import com.manbitna.app.api.PaperSheet
import com.manbitna.app.obs.TelemetryScrub
import io.sentry.Breadcrumb
import io.sentry.SentryEvent
import io.sentry.protocol.Message
import io.sentry.protocol.Request
import io.sentry.protocol.SentryException
import io.sentry.protocol.User
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import javax.imageio.ImageIO

/**
 * 060 T019 (SC-006, FR-021, FR-022): verifies zero disk image writes during reading,
 * strict in-memory session clearing, review/roster-drift/blocking rules, and Sentry scrubbing.
 */
class ReadingPrivacyTest {
    private fun repoRoot(): File {
        for (rel in listOf("../..", "..", ".")) {
            val f = File(rel).canonicalFile
            if (File(f, "tests/fixtures/sheet-reading/manifest.json").isFile) return f
        }
        error("Could not locate repo root from ${File(".").canonicalPath}")
    }

    private fun loadSpec(): LayoutSpec =
        LayoutSpec.fromJson(File(repoRoot(), "specs/060-sheet-photo-reading/contracts/layout_v1.json").readText())

    private fun loadLuma(file: File): LumaFrame {
        val img = ImageIO.read(file) ?: error("Failed to read image: $file")
        val w = img.width
        val h = img.height
        val pixels = IntArray(w * h)
        img.getRGB(0, 0, w, h, pixels, 0, w)
        val y = ByteArray(w * h) { i ->
            val rgb = pixels[i]
            val r = (rgb shr 16) and 0xFF
            val g = (rgb shr 8) and 0xFF
            val b = rgb and 0xFF
            ((r * 299 + g * 587 + b * 114) / 1000).toByte()
        }
        return LumaFrame(w, h, y)
    }

    private fun fixtureEntry(sheetId: String, students: List<PaperPupil>, sessions: List<PaperSession>): PaperEntry {
        val sheet = PaperSheet(sheetId, 412, "الحضور · الثالثة أ", "سعيد قدّور", "الثلاثاء", "returned", "waiting", "بانتظار", null)
        return PaperEntry(sheet, students, sessions, pageSize = 20, printedStudents = students.map { it.id })
    }

    @Test
    fun zeroImageFilesWrittenDuringReadingAndLifecycle() {
        val root = repoRoot()
        val fixturesDir = File(root, "tests/fixtures/sheet-reading")
        val spec = loadSpec()
        val tmpDir = File(System.getProperty("java.io.tmpdir"))
        val before = tmpDir.listFiles()?.map { it.name }?.toSet() ?: emptySet()

        val session = SheetReadingSession()
        session.start("s1", 412, "attendance", 1, 1, 1000L)

        for (fixtureName in listOf("attendance_underlined", "attendance_folded")) {
            val exp = JSONObject(File(fixturesDir, "$fixtureName.expected.json").readText())
            val frame = loadLuma(File(fixturesDir, "$fixtureName.png"))
            val qrArr = exp.getJSONArray("qr_corners")
            val qrCorners = (0 until qrArr.length()).map { idx ->
                val p = qrArr.getJSONArray(idx)
                Point2D(p.getDouble(0), p.getDouble(1))
            }
            val pupilCount = exp.getInt("pupil_count")
            val dayCount = exp.getInt("day_count")
            val pupils = (0 until pupilCount).map { PaperPupil("p$it", "Pupil $it") }
            val sessionIds = (0 until dayCount).map { "d$it" }
            val outcome = SheetReader.readAttendance(
                frame = frame,
                qrCorners = qrCorners,
                spec = spec,
                dayCount = dayCount,
                pupilCount = pupilCount,
                pageNumber = 1,
                printedStudents = pupils.map { it.id },
                sessionIds = sessionIds,
                extractCrops = true,
            )
            assertTrue("expected success for $fixtureName", outcome is ReadOutcome.Success)
            val page = (outcome as ReadOutcome.Success).page
            session.putPage(page, mergeUnreadOnly = fixtureName == "attendance_folded")

            val entry = fixtureEntry(
                "s1",
                pupils,
                sessionIds.mapIndexed { idx, id -> PaperSession(id, "Day $idx", "open", false, idx == 0, pupils.map { it.id }) },
            )
            val review = ReadingRules.buildDayReview(entry, session.current!!, 0, emptyMap())
            assertTrue(review != null)
            ReadingRules.exceptionMarksForDay(entry, session.current!!, 0, emptyMap())
        }

        session.clear()
        assertNull(session.current)

        val after = tmpDir.listFiles()?.map { it.name }?.toSet() ?: emptySet()
        assertEquals("no files may be created in temp dir during sheet reading", emptySet<String>(), after - before)
    }

    @Test
    fun sessionClearsOnSwitchAndEnforcesReviewDriftAndBlockingRules() {
        val session = SheetReadingSession()
        session.start("s1", 412, "attendance", 1, 1, 1000L)
        val aPresent = AnswerReading(0, 1, "p0", "attendance:d1", AnswerStatus.Clear, "present", "present", true, null)
        val aExcused = AnswerReading(1, 1, "p1", "attendance:d1", AnswerStatus.Clear, "excused", "excused", true, null)
        val aLate = AnswerReading(2, 1, "p2", "attendance:d1", AnswerStatus.Clear, "late", "late", true, null)
        val aAbsent = AnswerReading(3, 1, "p3", "attendance:d1", AnswerStatus.Clear, "absent", "absent", true, null)
        val aDeparted = AnswerReading(4, 1, "p_gone", "attendance:d1", AnswerStatus.Doubtful, null, null, false, DoubtReason.Faint)
        val aUnderlined = AnswerReading(5, 1, "p5", "attendance:d1", AnswerStatus.Doubtful, "absent", null, false, DoubtReason.MultipleUnderlined)
        val aUnread = AnswerReading(6, 1, "p6", "attendance:d1", AnswerStatus.Unread, null, null, false, DoubtReason.Unread)
        session.putPage(
            PageReading(
                pageNumber = 1,
                answers = listOf(aPresent, aExcused, aLate, aAbsent, aDeparted, aUnderlined, aUnread),
                takenProposed = mapOf(0 to true, 1 to true),
                handwritingCrops = emptyMap(),
                doubtfulRatio = 3.0 / 7.0,
                exceedsDoubtCutoff = true,
            ),
        )

        val pupils = listOf(
            PaperPupil("p0", "A"), PaperPupil("p1", "B"), PaperPupil("p2", "C"),
            PaperPupil("p3", "D"), PaperPupil("p5", "E"), PaperPupil("p6", "F"),
            PaperPupil("p_joined", "Joined"),
        )
        val activeIds = pupils.map { it.id }
        val entry = fixtureEntry(
            "s1",
            pupils,
            listOf(
                PaperSession("d0", "Sun", "sent", false, true, activeIds),
                PaperSession("d1", "Mon", "open", false, false, activeIds),
            ),
        )

        // Sent day is skipped when picking the initial open day (US2.9).
        assertEquals(1, ReadingRules.pickInitialDayIndex(entry.sessions, session.current!!))

        val initial = ReadingRules.buildDayReview(entry, session.current!!, 1, emptyMap())!!
        // Departed pupil excluded; joined pupil surfaced; clear sorted absent -> late -> excused -> present.
        assertEquals(listOf("p3", "p2", "p1", "p0"), initial.clear.map { it.answer.studentId })
        assertEquals(listOf("p5"), initial.doubtful.map { it.answer.studentId })
        assertEquals(listOf("p6"), initial.unread.map { it.answer.studentId })
        assertEquals(listOf("p_joined"), initial.joined.map { it.id })
        assertEquals(3, initial.remaining)
        assertFalse(ReadingRules.canSendDay(entry, session.current!!, 1, emptyMap(), takenConfirmed = true))

        // Settle underlined and unread answers; still blocked on joined pupil and taken checkbox.
        var updated = ReadingRules.settleAnswer(session.current!!, 1, 5, 1, "absent")
        updated = ReadingRules.settleAnswer(updated, 1, 6, 1, "present")
        session.replace(updated)
        assertFalse(ReadingRules.canSendDay(entry, session.current!!, 1, emptyMap(), takenConfirmed = true))
        assertFalse(ReadingRules.canSendDay(entry, session.current!!, 1, mapOf("p_joined" to "late"), takenConfirmed = false))
        assertTrue(ReadingRules.canSendDay(entry, session.current!!, 1, mapOf("p_joined" to "late"), takenConfirmed = true))

        // Exception marks exclude present and departed pupils.
        val exceptions = ReadingRules.exceptionMarksForDay(entry, session.current!!, 1, mapOf("p_joined" to "late"))
        assertEquals(mapOf("p1" to "excused", "p2" to "late", "p3" to "absent", "p5" to "absent", "p_joined" to "late"), exceptions)

        // Switching sheet immediately clears prior sheet's pages (FR-022).
        session.start("s2", 413, "attendance", 1, 1, 2000L)
        assertEquals("s2", session.current?.sheetId)
        assertTrue(session.current?.pages?.isEmpty() == true)
        session.clear()
        assertNull(session.current)
    }

    @Test
    fun sentryScrubberStripsReadingCropAndMarkPayload() {
        val cropMarker = "CROP-BASE64-GRAYSCALE-0xFFAA"
        val markMarker = "PUPIL-MARK-ABSENT-ZAKARIA"
        val dirty = SentryEvent().apply {
            exceptions = listOf(SentryException().apply { type = "SheetReaderException"; value = "$cropMarker $markMarker" })
            message = Message().apply { formatted = cropMarker }
            user = User().apply { id = "u1"; data = mapOf("crop" to cropMarker) }
            request = Request().apply { url = "https://example.test/paper/$markMarker" }
            setExtra("row_context_crop", cropMarker)
            setExtra("answer_marks", markMarker)
            setTag("sheet_photo", cropMarker)
            setTag("school", "sidr")
            breadcrumbs = listOf(
                Breadcrumb().apply { category = "screen"; message = markMarker; setData("screen", "Scan"); setData("crop", cropMarker) },
                Breadcrumb().apply { category = "omr"; message = cropMarker },
            )
        }

        val out = TelemetryScrub.event(dirty)
        val flat = buildString {
            append(out.toString())
            out.tags?.forEach { append(it.key).append(it.value) }
            out.breadcrumbs?.forEach { append(it.message).append(it.data) }
            append(out.extras)
        }
        assertFalse(flat.contains(cropMarker))
        assertFalse(flat.contains(markMarker))
        assertEquals(mapOf("school" to "sidr"), out.tags)
    }

    @Test
    fun pileQueueSequentialSaveFailureIsolationAndAppCloseClearing() {
        val queue = PileQueue()
        val s1 = PaperSheet("s1", 412, "الحضور · الثالثة أ", "سعيد قدّور", "الثلاثاء", "returned", "waiting", "بانتظار", null)
        val s2 = PaperSheet("s2", 413, "الحضور · الأولى ب", "رشيد أمين", "الثلاثاء", "returned", "waiting", "بانتظار", null)
        val s3 = PaperSheet("s3", 414, "الحفظ · حلقة القرآن", "رشيد أمين", "الثلاثاء", "returned", "waiting", "بانتظار", null)
        val r1 = SheetReading("s1", 412, "attendance", 1, 1, emptyMap(), 1000L)
        val r2 = SheetReading("s2", 413, "attendance", 1, 1, emptyMap(), 1000L)

        // 2 full-page sheets (1 Ready, 1 NeedsConfirm) + 1 code-only sheet (reading == null)
        queue.addOrUpdate(QueuedSheetReading(s1, r1, pendingCount = 0, handwritingCount = 0, state = queue.stateFor(0, 0)))
        queue.addOrUpdate(QueuedSheetReading(s2, r2, pendingCount = 2, handwritingCount = 0, state = queue.stateFor(2, 0)))
        queue.addOrUpdate(QueuedSheetReading(s3, null, pendingCount = 0, handwritingCount = 0, state = QueuedState.Ready))

        // Code-only sheet stays checked in without entering confirmation queue (FR-019).
        assertEquals(listOf("s1", "s2"), queue.readableItems.map { it.sheet.id })
        assertEquals(QueuedState.Ready, queue.find("s1")?.state)
        assertEquals(QueuedState.NeedsConfirm, queue.find("s2")?.state)
        assertEquals(QueuedState.NeedsTyping, queue.stateFor(pendingCount = 2, handwritingCount = 1))

        // Saving s1 wipes its reading immediately (FR-022) and offers s2 next.
        queue.markSaved("s1")
        assertEquals(QueuedState.Saved, queue.find("s1")?.state)
        assertNull(queue.find("s1")?.reading)
        assertEquals("s2", queue.nextUnconfirmed(afterSheetId = "s1")?.sheet?.id)

        // Failing s2 does not block offering s4 (FR-020).
        val s4 = PaperSheet("s4", 415, "الحضور · الثانية ج", "أمينة علي", "الثلاثاء", "returned", "waiting", "بانتظار", null)
        val r4 = SheetReading("s4", 415, "attendance", 1, 1, emptyMap(), 1000L)
        queue.addOrUpdate(QueuedSheetReading(s4, r4, pendingCount = 0, handwritingCount = 0, state = QueuedState.Ready))
        queue.markFailed("s2")
        assertEquals("s4", queue.nextUnconfirmed(afterSheetId = "s1")?.sheet?.id)

        // Removing an undone sheet drops it cleanly.
        queue.remove("s3")
        assertNull(queue.find("s3"))

        // Closing the app clears all unconfirmed readings (FR-022, US5.4).
        queue.clear()
        assertTrue(queue.items.isEmpty())
        assertTrue(queue.readableItems.isEmpty())
    }
}
