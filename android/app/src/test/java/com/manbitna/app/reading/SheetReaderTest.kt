package com.manbitna.app.reading

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

internal fun loadFixtureLuma(file: File): LumaFrame {
    // AGP compiles Android unit tests without java.desktop on the compile classpath,
    // though javax.imageio.ImageIO is present on the host JVM at test runtime.
    // Read single-band grayscale PNGs directly from the raster because BufferedImage.getRGB
    // applies a linear-gray to sRGB gamma curve that washes out dark strokes.
    val imageIo = Class.forName("javax.imageio.ImageIO")
    val img = imageIo.getMethod("read", File::class.java).invoke(null, file)
        ?: error("Failed to read image: $file")
    val cls = img.javaClass
    val w = cls.getMethod("getWidth").invoke(img) as Int
    val h = cls.getMethod("getHeight").invoke(img) as Int
    val raster = cls.getMethod("getRaster").invoke(img)
    val rasterCls = Class.forName("java.awt.image.Raster")
    val numBands = rasterCls.getMethod("getNumBands").invoke(raster) as Int
    val y = if (numBands == 1) {
        val getSample = rasterCls.getMethod(
            "getSample",
            Int::class.javaPrimitiveType,
            Int::class.javaPrimitiveType,
            Int::class.javaPrimitiveType,
        )
        ByteArray(w * h) { i ->
            (getSample.invoke(raster, i % w, i / w, 0) as Int).toByte()
        }
    } else {
        val pixels = IntArray(w * h)
        cls.getMethod(
            "getRGB",
            Int::class.javaPrimitiveType,
            Int::class.javaPrimitiveType,
            Int::class.javaPrimitiveType,
            Int::class.javaPrimitiveType,
            IntArray::class.java,
            Int::class.javaPrimitiveType,
            Int::class.javaPrimitiveType,
        ).invoke(img, 0, 0, w, h, pixels, 0, w)
        ByteArray(w * h) { i ->
            val rgb = pixels[i]
            val r = (rgb shr 16) and 0xFF
            val g = (rgb shr 8) and 0xFF
            val b = rgb and 0xFF
            ((r * 299 + g * 587 + b * 114) / 1000).toByte()
        }
    }
    return LumaFrame(w, h, y)
}

class SheetReaderTest {
    private fun repoRoot(): File {
        for (rel in listOf("../..", "..", ".")) {
            val f = File(rel).canonicalFile
            if (File(f, "tests/fixtures/sheet-reading/manifest.json").isFile) return f
        }
        error("Could not locate repo root from ${File(".").canonicalPath}")
    }

    private fun loadSpec(): LayoutSpec =
        LayoutSpec.fromJson(File(repoRoot(), "specs/060-sheet-photo-reading/contracts/layout_v1.json").readText())

    private fun loadLuma(file: File): LumaFrame = loadFixtureLuma(file)

    @Test
    fun readsAllThirteenSharedFixturesMatchingGroundTruth() {
        val root = repoRoot()
        val fixturesDir = File(root, "tests/fixtures/sheet-reading")
        val spec = loadSpec()
        val manifest = JSONObject(File(fixturesDir, "manifest.json").readText()).getJSONArray("fixtures")
        assertEquals(13, manifest.length())

        for (i in 0 until manifest.length()) {
            val item = manifest.getJSONObject(i)
            val name = item.getString("name")
            val exp = JSONObject(File(fixturesDir, item.getString("expected")).readText())
            val frame = loadLuma(File(fixturesDir, item.getString("image")))
            val qrArr = exp.getJSONArray("qr_corners")
            val qrCorners = (0 until qrArr.length()).map { idx ->
                val p = qrArr.getJSONArray(idx)
                Point2D(p.getDouble(0), p.getDouble(1))
            }
            val outcome = SheetReader.readAttendance(
                frame = frame,
                qrCorners = qrCorners,
                spec = spec,
                dayCount = exp.getInt("day_count"),
                pupilCount = exp.getInt("pupil_count"),
                pageNumber = exp.optInt("page", 1),
            )
            if (exp.has("expected_error") && !exp.isNull("expected_error")) {
                val expectedErr = exp.getString("expected_error")
                val actual = (outcome as? ReadOutcome.Failure)?.error
                val mapped = when (expectedErr) {
                    "too_dark" -> ReadingError.TooDark
                    "blurry" -> ReadingError.Blurry
                    "two_sheets" -> ReadingError.TwoSheetsInView
                    else -> null
                }
                assertEquals("fixture $name error mismatch", mapped, actual)
                continue
            }

            assertTrue("fixture $name expected success, got $outcome", outcome is ReadOutcome.Success)
            val page = (outcome as ReadOutcome.Success).page
            assertEquals("fixture $name cutoff", exp.getBoolean("exceeds_doubt_cutoff"), page.exceedsDoubtCutoff)

            val takenExp = exp.getJSONObject("taken")
            for (k in takenExp.keys()) {
                assertEquals("fixture $name taken day $k", takenExp.getBoolean(k), page.takenProposed[k.toInt()])
            }

            val answersExp = exp.getJSONArray("answers")
            assertEquals("fixture $name answer count", answersExp.length(), page.answers.size)
            val byKey = page.answers.associateBy { it.row to it.day }
            for (j in 0 until answersExp.length()) {
                val ae = answersExp.getJSONObject(j)
                val row = ae.getInt("row")
                val day = ae.getInt("day")
                val got = byKey[row to day] ?: error("missing ($row, $day) in $name")
                val wantStatus = when (ae.getString("status")) {
                    "clear" -> AnswerStatus.Clear
                    "doubtful" -> AnswerStatus.Doubtful
                    else -> AnswerStatus.Unread
                }
                val wantReason = if (ae.isNull("doubt_reason")) null else when (ae.getString("doubt_reason")) {
                    "faint" -> DoubtReason.Faint
                    "multiple" -> DoubtReason.Multiple
                    "multiple_underlined" -> DoubtReason.MultipleUnderlined
                    else -> DoubtReason.Unread
                }
                val wantProposed = if (ae.isNull("proposed_value")) null else ae.getString("proposed_value")
                assertEquals("$name ($row,$day) status", wantStatus, got.status)
                assertEquals("$name ($row,$day) reason", wantReason, got.doubtReason)
                assertEquals("$name ($row,$day) proposed", wantProposed, got.proposedValue)
                if (wantStatus == AnswerStatus.Doubtful) {
                    assertEquals("$name ($row,$day) crops", 3, got.circleCrops.size)
                    assertNotNull("$name ($row,$day) zoom crop", got.rowContextCrop)
                }
            }
        }
    }

    @Test
    fun rulesBlockSendMergeOnlyUnreadAndClearSession() {
        val session = SheetReadingSession()
        session.start("s1", 412, "attendance", 1, 1, 1000L)
        val a0 = AnswerReading(0, 0, "p0", "attendance:d0", AnswerStatus.Unread, null, null, false, DoubtReason.Unread)
        val a1 = AnswerReading(1, 0, "p1", "attendance:d0", AnswerStatus.Clear, "absent", "late", true, null)
        session.putPage(PageReading(1, listOf(a0, a1), mapOf(0 to true), emptyMap(), 0.5, true))

        assertFalse(ReadingRules.canSend(session.current!!, 0, takenConfirmed = true))
        val fresh0 = a0.copy(status = AnswerStatus.Clear, proposedValue = "present", settledValue = "present", confirmed = true, doubtReason = null)
        val fresh1 = a1.copy(proposedValue = "present", settledValue = "present")
        session.putPage(PageReading(1, listOf(fresh0, fresh1), mapOf(0 to true), emptyMap(), 0.0, false), mergeUnreadOnly = true)

        val merged = session.current!!.pages.getValue(1).answers
        assertEquals("present", merged[0].settledValue)
        assertEquals("late", merged[1].settledValue)
        assertFalse(ReadingRules.canSend(session.current!!, 0, takenConfirmed = false))
        assertTrue(ReadingRules.canSend(session.current!!, 0, takenConfirmed = true))

        session.clear()
        assertEquals(null, session.current)
    }

    /** Optional FR-027 trial hook: runs only when `MANBITNA_TRIAL_DIR` points to an external sheet directory. */
    @Test
    fun optionalExternalTrialDirectory() {
        val dirPath = System.getenv("MANBITNA_TRIAL_DIR")?.takeIf { it.isNotBlank() } ?: return
        val trialDir = File(dirPath)
        assertTrue("MANBITNA_TRIAL_DIR does not exist: $dirPath", trialDir.isDirectory)
        val spec = loadSpec()
        val manifestFile = File(trialDir, "manifest.json")
        val items = if (manifestFile.isFile) {
            val arr = JSONObject(manifestFile.readText()).getJSONArray("fixtures")
            (0 until arr.length()).map { arr.getJSONObject(it) }
        } else {
            trialDir.listFiles().orEmpty()
                .filter { it.name.endsWith(".expected.json") }
                .sortedBy { it.name }
                .mapNotNull { expFile ->
                    val stem = expFile.name.removeSuffix(".expected.json")
                    val img = listOf(".png", ".jpg", ".jpeg").map { File(trialDir, stem + it) }.firstOrNull { it.isFile }
                    img?.let { JSONObject().put("name", stem).put("image", it.name).put("expected", expFile.name) }
                }
        }
        var clearTotal = 0
        var clearRight = 0
        var doubtfulTotal = 0
        var circleTotal = 0
        val clearMap = JSONObject()
        for (item in items) {
            val name = item.getString("name")
            val exp = JSONObject(File(trialDir, item.getString("expected")).readText())
            val frame = loadLuma(File(trialDir, item.getString("image")))
            val qrArr = exp.getJSONArray("qr_corners")
            val qrCorners = (0 until qrArr.length()).map { idx ->
                val p = qrArr.getJSONArray(idx)
                Point2D(p.getDouble(0), p.getDouble(1))
            }
            val outcome = SheetReader.readAttendance(
                frame = frame, qrCorners = qrCorners, spec = spec,
                dayCount = exp.getInt("day_count"), pupilCount = exp.getInt("pupil_count"),
                pageNumber = exp.optInt("page", 1), extractCrops = false,
            )
            if (exp.has("expected_error") && !exp.isNull("expected_error")) continue
            val page = (outcome as? ReadOutcome.Success)?.page ?: continue
            val gt = mutableMapOf<Pair<Int, Int>, String?>()
            val arr = exp.optJSONArray("answers")
            if (arr != null) {
                for (j in 0 until arr.length()) {
                    val ae = arr.getJSONObject(j)
                    gt[ae.getInt("row") to ae.getInt("day")] = if (ae.isNull("proposed_value")) null else ae.getString("proposed_value")
                }
            }
            for (a in page.answers) {
                circleTotal++
                if (a.status == AnswerStatus.Clear) {
                    clearTotal++
                    a.proposedValue?.let { clearMap.put("$name:${a.row}:${a.day}", it) }
                    if (gt[a.row to a.day] == a.proposedValue) clearRight++
                } else {
                    doubtfulTotal++
                }
            }
        }
        val outPath = System.getenv("MANBITNA_TRIAL_OUT")?.takeIf { it.isNotBlank() }
        if (outPath != null) File(outPath).writeText(clearMap.toString(2))
        val acc = if (clearTotal == 0) 0.0 else clearRight * 100.0 / clearTotal
        val doubt = if (circleTotal == 0) 0.0 else doubtfulTotal * 100.0 / circleTotal
        println("FR-027 Android trial: sheets=${items.size} circles=$circleTotal clear=$clearTotal acc=${"%.2f".format(acc)}% doubtful=${"%.2f".format(doubt)}%")
    }

    @Test
    fun readsRecitationAndStartFixturesWithHandwritingCropsAndEmptyHandwrittenFields() {
        val root = repoRoot()
        val fixturesDir = File(root, "tests/fixtures/sheet-reading")
        val spec = loadSpec()
        val manifest = JSONObject(File(fixturesDir, "memo_manifest.json").readText()).getJSONArray("fixtures")
        assertEquals(3, manifest.length())

        for (i in 0 until manifest.length()) {
            val item = manifest.getJSONObject(i)
            val name = item.getString("name")
            val exp = JSONObject(File(fixturesDir, item.getString("expected")).readText())
            val frame = loadLuma(File(fixturesDir, item.getString("image")))
            val qrArr = exp.getJSONArray("qr_corners")
            val qrCorners = (0 until qrArr.length()).map { idx ->
                val p = qrArr.getJSONArray(idx)
                Point2D(p.getDouble(0), p.getDouble(1))
            }
            val kind = exp.getString("kind")
            val pupilCount = exp.getInt("pupil_count")
            val studentIds = (0 until pupilCount).map { "p$it" }
            val outcome = if (kind == "start") {
                SheetReader.readStart(frame, qrCorners, spec, pupilCount, exp.getInt("page"), studentIds)
            } else {
                SheetReader.readRecitation(frame, qrCorners, spec, pupilCount, exp.getInt("page"), studentIds)
            }
            assertTrue("fixture $name expected success, got $outcome", outcome is ReadOutcome.Success)
            val page = (outcome as ReadOutcome.Success).page
            val byKey = page.answers.associateBy { it.row to it.field }
            val ansExp = exp.getJSONArray("answers")
            for (j in 0 until ansExp.length()) {
                val ae = ansExp.getJSONObject(j)
                val got = byKey[ae.getInt("row") to ae.getString("field")] ?: error("missing answer in $name")
                val wantStatus = if (ae.getString("status") == "clear") AnswerStatus.Clear else AnswerStatus.Doubtful
                val wantReason = if (ae.isNull("doubt_reason")) null else when (ae.getString("doubt_reason")) {
                    "faint" -> DoubtReason.Faint
                    "multiple" -> DoubtReason.Multiple
                    "multiple_underlined" -> DoubtReason.MultipleUnderlined
                    else -> DoubtReason.Unread
                }
                val wantProposed = if (ae.isNull("proposed_value")) null else ae.getString("proposed_value")
                assertEquals("$name status", wantStatus, got.status)
                assertEquals("$name reason", wantReason, got.doubtReason)
                assertEquals("$name proposed", wantProposed, got.proposedValue)
            }
            val hwExp = exp.getJSONArray("handwriting_keys")
            val wantHw = (0 until hwExp.length()).map(hwExp::getString).sorted()
            assertEquals("$name handwriting crops", wantHw, page.handwritingCrops.keys.sorted())

            // Prefill leaves every handwritten field empty (FR-008).
            val reading = SheetReading("s1", 415, kind, 1, 1, mapOf(1 to page), 1000L)
            val prefill = ReadingRules.buildMemoPrefill(reading, mapOf("p0" to 10, "p1" to 10), isStart = kind == "start")
            prefill.values.forEach { fields ->
                assertFalse("size never guessed", fields.containsKey("size"))
                assertFalse("surah never guessed", fields.containsKey("surah"))
                assertFalse("verse never guessed", fields.containsKey("verse"))
                assertFalse("other passage never guessed", fields.containsKey("other_passage"))
            }
        }
    }

    @Test
    fun readsExtrasFixturesWithHandwritingCropsAndPrefill() {
        val root = repoRoot()
        val fixturesDir = File(root, "tests/fixtures/sheet-reading")
        val spec = loadSpec()
        val manifest = JSONObject(File(fixturesDir, "extras_manifest.json").readText()).getJSONArray("fixtures")
        assertEquals(3, manifest.length())

        for (i in 0 until manifest.length()) {
            val item = manifest.getJSONObject(i)
            val name = item.getString("name")
            val exp = JSONObject(File(fixturesDir, item.getString("expected")).readText())
            val frame = loadLuma(File(fixturesDir, item.getString("image")))
            val qrArr = exp.getJSONArray("qr_corners")
            val qrCorners = (0 until qrArr.length()).map { idx ->
                val p = qrArr.getJSONArray(idx)
                Point2D(p.getDouble(0), p.getDouble(1))
            }
            val kind = exp.getString("kind")
            val pupilCount = exp.getInt("pupil_count")
            val studentIds = (0 until pupilCount).map { "p$it" }
            val outcome = when (kind) {
                "exercises" -> SheetReader.readExercises(frame, qrCorners, spec, pupilCount, exp.getInt("page"), studentIds)
                "term" -> SheetReader.readTerm(frame, qrCorners, spec, pupilCount, exp.getInt("page"), studentIds)
                else -> SheetReader.readAvailability(frame, qrCorners, spec, exp.getInt("page"))
            }
            assertTrue("fixture $name expected success, got $outcome", outcome is ReadOutcome.Success)
            val page = (outcome as ReadOutcome.Success).page
            val byKey = page.answers.associateBy { it.row to it.field }
            val ansExp = exp.getJSONArray("answers")
            for (j in 0 until ansExp.length()) {
                val ae = ansExp.getJSONObject(j)
                val got = byKey[ae.getInt("row") to ae.getString("field")] ?: error("missing answer in $name")
                val wantStatus = if (ae.getString("status") == "clear") AnswerStatus.Clear else AnswerStatus.Doubtful
                val wantReason = if (ae.isNull("doubt_reason")) null else when (ae.getString("doubt_reason")) {
                    "faint" -> DoubtReason.Faint
                    "multiple" -> DoubtReason.Multiple
                    "multiple_underlined" -> DoubtReason.MultipleUnderlined
                    else -> DoubtReason.Unread
                }
                val wantProposed = if (ae.isNull("proposed_value")) null else ae.getString("proposed_value")
                assertEquals("$name status (${got.row},${got.field})", wantStatus, got.status)
                assertEquals("$name reason (${got.row},${got.field})", wantReason, got.doubtReason)
                assertEquals("$name proposed (${got.row},${got.field})", wantProposed, got.proposedValue)
            }
            val wantCrops = exp.getJSONArray("handwriting_keys").let { arr -> (0 until arr.length()).map(arr::getString).sorted() }
            assertEquals("$name handwriting crops", wantCrops, page.handwritingCrops.keys.sorted())

            val reading = SheetReading("s1", 416, kind, 1, 1, mapOf(1 to page), 1000L)
            when (kind) {
                "exercises" -> {
                    val pre = ReadingRules.buildExercisesPrefill(reading, listOf("e0", "e1", "e2", "e3", "e4"))
                    assertEquals(setOf("e0", "e2"), pre["p0"])
                    assertEquals(null, pre["p2"]) // faint mark must not prefill
                }
                "term" -> {
                    val (choices, back) = ReadingRules.buildTermPrefill(reading)
                    assertEquals(setOf(0, 3, 6), choices["p0"])
                    assertEquals(setOf("p1"), back)
                }
                "availability" -> {
                    val slots = ReadingRules.buildAvailabilityPrefill(reading)
                    assertTrue(slots.contains(7 to 8))
                    assertTrue(slots.contains(1 to 14))
                    assertFalse(slots.contains(2 to 10)) // faint mark must not prefill
                }
            }
        }
    }
}
