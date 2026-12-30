package com.manbitna.app.reading

import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** Tracks corner stability across consecutive frames on the 640 px grid (omr-algorithm.md step 2). */
class SteadinessTracker {
    private var previous: List<Point2D>? = null

    fun isSteady(corners640: List<Point2D>, frameDurationMs: Long): Boolean {
        if (frameDurationMs > 400L) {
            previous = corners640
            return true
        }
        val prev = previous
        previous = corners640
        if (prev == null || prev.size != 4 || corners640.size != 4) return false
        val maxDelta = (0 until 4).maxOf { hypot(corners640[it].x - prev[it].x, corners640[it].y - prev[it].y) }
        return maxDelta < 4.0
    }

    fun reset() {
        previous = null
    }
}

/**
 * Deterministic zero-dependency on-device OMR engine matching `contracts/omr-algorithm.md` (060 R4).
 * Full frames and warped canonical buffers are never retained after returning [ReadOutcome].
 */
object SheetReader {
    private data class Blob(val cx: Double, val cy: Double, val area: Int, val minX: Int, val maxX: Int, val minY: Int, val maxY: Int)

    private data class Quad(val corners: List<Point2D>, val area: Double, val cx: Double, val cy: Double)

    private enum class CircleState { Empty, Faint, Marked }

    fun readAttendance(
        frame: LumaFrame,
        qrCorners: List<Point2D>,
        spec: LayoutSpec,
        dayCount: Int,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: List<String> = emptyList(),
        sessionIds: List<String> = emptyList(),
        extractCrops: Boolean = true,
    ): ReadOutcome {
        // Step 2: Quality gates on central 60% crop.
        if (centralMeanBrightness(frame) < 55.0) return ReadOutcome.Failure(ReadingError.TooDark)
        if (centralLaplacianVariance(frame) < 80.0) return ReadOutcome.Failure(ReadingError.Blurry)

        // Step 3: Downsample to 640 px long edge, Bradley-Roth adaptive threshold, find square corner marks.
        val scale = 640.0 / max(frame.width, frame.height).toDouble()
        val dw = max(1, (frame.width * scale).roundToInt())
        val dh = max(1, (frame.height * scale).roundToInt())
        val small = downsampleBilinear(frame, dw, dh)
        val binary = adaptiveThreshold(small, dw, dh)

        val qrPts = if (qrCorners.isNotEmpty()) qrCorners else listOf(Point2D(0.0, 0.0))
        val qrCx = qrPts.sumOf { it.x } / qrPts.size
        val qrCy = qrPts.sumOf { it.y } / qrPts.size
        val qrMinX = qrPts.minOf { it.x } * scale - 6.0
        val qrMaxX = qrPts.maxOf { it.x } * scale + 6.0
        val qrMinY = qrPts.minOf { it.y } * scale - 6.0
        val qrMaxY = qrPts.maxOf { it.y } * scale + 6.0

        val allBlobs = findSquareBlobs(binary, dw, dh)
        val filtered = allBlobs.filterNot { it.cx in qrMinX..qrMaxX && it.cy in qrMinY..qrMaxY }
        val quads = findValidQuads(filtered, dw, dh)
        if (quads.isEmpty()) return ReadOutcome.Failure(ReadingError.MissingCorners)

        // Detect >= 2 disjoint valid A4 quads (two sheets in view edge case).
        if (hasTwoDisjointQuads(quads)) return ReadOutcome.Failure(ReadingError.TwoSheetsInView)

        val qrCxSmall = qrCx * scale
        val qrCySmall = qrCy * scale
        val best = quads.firstOrNull { pointInConvexQuad(qrCxSmall, qrCySmall, it.corners) } ?: quads.maxBy { it.area }

        // Map centroids back to full-res coordinates.
        val fullCorners = best.corners.map { Point2D(it.x / scale, it.y / scale) }
        val ordered = orientCorners(fullCorners, Point2D(qrCx, qrCy), spec.qrCornerRtl == "top_left")

        // Step 5: Homography warp to canonical 4 px/mm grid.
        val cw = spec.attendance.canonicalWidthPx
        val ch = spec.attendance.canonicalHeightPx
        val dstCorners = spec.canonicalCornerCenters()
        val hInv = solveHomography(dstCorners, ordered) ?: return ReadOutcome.Failure(ReadingError.MissingCorners)
        val warped = warpBilinear(frame, cw, ch, hInv)

        // Steps 6–10: Classify rows, circles, underlines, taken circles, and extract tiny crops.
        val r = spec.circleRadiusPx()
        val rowH = spec.rowHeightPx()
        val subNames = spec.attendance.table.subcolumnsRtl
        val answers = ArrayList<AnswerReading>(pupilCount * dayCount)
        var unresolved = 0
        val pageOffset = (pageNumber - 1) * spec.attendance.table.rowsPerPage

        for (row in 0 until pupilCount) {
            val rowTop = spec.rowTopPx(row)
            val folded = isRowFolded(warped, cw, ch, spec, row, dayCount, r, rowTop, rowH)
            val studentIdx = pageOffset + row
            val studentId = printedStudents.getOrNull(studentIdx)
            val rowCtx = if (extractCrops && !folded) extractRowContextCrop(warped, cw, ch, spec, row) else null

            for (day in 0 until dayCount) {
                val field = sessionIds.getOrNull(day)?.let { "attendance:$it" } ?: "attendance:d$day"
                if (folded) {
                    answers.add(AnswerReading(row, day, studentId, field, AnswerStatus.Unread, null, null, false, DoubtReason.Unread))
                    unresolved++
                    continue
                }
                val centers = (0 until 3).map { si -> spec.circleCenterPx(day, si, row, dayCount) }
                val states = centers.map { pt -> classifyCircle(warped, cw, ch, pt.x, pt.y, r) }
                val marked = states.indices.filter { states[it] == CircleState.Marked }
                val faint = states.indices.filter { states[it] == CircleState.Faint }

                val (status, reason, proposed) = when {
                    marked.isEmpty() && faint.isEmpty() -> Triple(AnswerStatus.Clear, null, "present")
                    marked.size == 1 && faint.isEmpty() -> Triple(AnswerStatus.Clear, null, subNames[marked[0]])
                    marked.size >= 2 -> {
                        val underlined = marked.filter { idx ->
                            val pt = centers[idx]
                            isUnderlined(warped, cw, ch, pt.x, pt.y, r, rowTop + rowH)
                        }
                        if (underlined.size == 1) {
                            Triple(AnswerStatus.Doubtful, DoubtReason.MultipleUnderlined, subNames[underlined[0]])
                        } else {
                            Triple(AnswerStatus.Doubtful, DoubtReason.Multiple, null)
                        }
                    }
                    else -> Triple(AnswerStatus.Doubtful, DoubtReason.Faint, null)
                }

                val isClear = status == AnswerStatus.Clear
                if (!isClear) unresolved++
                val needsVisual = extractCrops && (!isClear || proposed != "present")
                val crops = if (needsVisual) centers.map { pt -> extractCrop(warped, cw, ch, pt.x, pt.y, 40, 40) } else emptyList()
                answers.add(
                    AnswerReading(
                        row = row, day = day, studentId = studentId, field = field,
                        status = status, proposedValue = proposed,
                        settledValue = if (isClear) proposed else null,
                        confirmed = isClear, doubtReason = reason,
                        circleCrops = crops, rowContextCrop = if (needsVisual) rowCtx else null,
                    )
                )
            }
        }

        val takenProposed = HashMap<Int, Boolean>(dayCount)
        for (day in 0 until dayCount) {
            val pt = spec.takenCenterPx(day, dayCount)
            takenProposed[day] = classifyCircle(warped, cw, ch, pt.x, pt.y, r) == CircleState.Marked
        }

        val total = answers.size
        val ratio = if (total == 0) 0.0 else unresolved.toDouble() / total.toDouble()
        val cornersNorm = ordered.map { Point2D(it.x / frame.width.toDouble(), it.y / frame.height.toDouble()) }
        return ReadOutcome.Success(
            PageReading(
                pageNumber = pageNumber,
                answers = answers,
                takenProposed = takenProposed,
                doubtfulRatio = ratio,
                exceedsDoubtCutoff = unresolved * 4 > total,
            ),
            cornersNorm,
        )
    }

    private val MEMO_VALUE_MAP = mapOf(
        "owed_all" to "all", "owed_half" to "half",
        "new_mastered" to "mastered", "new_memorized" to "memorized", "new_revision" to "revision",
        "review_mastered" to "mastered", "review_memorized" to "memorized", "review_revision" to "revision",
        "next_5" to "5", "next_10" to "10", "next_20" to "20",
        "unit_surah" to "surah", "unit_verses" to "verses", "unit_page" to "page",
        "unit_eighth" to "eighth", "unit_quarter" to "quarter", "unit_half" to "half", "unit_hizb" to "hizb",
    )

    /** Reads a landscape recitation sheet: circles proposed, handwritten `other_passage` cropped only (FR-008). */
    fun readRecitation(
        frame: LumaFrame,
        qrCorners: List<Point2D>,
        spec: LayoutSpec,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: List<String> = emptyList(),
        extractCrops: Boolean = true,
    ): ReadOutcome = readGridSheet(frame, qrCorners, spec, spec.recitation, pupilCount, pageNumber, printedStudents, extractCrops)

    /** Reads a landscape start sheet: `unit` circles proposed, handwritten boxes cropped only (FR-008). */
    fun readStart(
        frame: LumaFrame,
        qrCorners: List<Point2D>,
        spec: LayoutSpec,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: List<String> = emptyList(),
        extractCrops: Boolean = true,
    ): ReadOutcome = readGridSheet(frame, qrCorners, spec, spec.start, pupilCount, pageNumber, printedStudents, extractCrops)

    /** Reads a landscape exercises sheet: hand-in circles proposed, `new_exercises` box cropped only (FR-008). */
    fun readExercises(
        frame: LumaFrame,
        qrCorners: List<Point2D>,
        spec: LayoutSpec,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: List<String> = emptyList(),
        extractCrops: Boolean = true,
    ): ReadOutcome = readGridSheet(frame, qrCorners, spec, spec.exercises, pupilCount, pageNumber, printedStudents, extractCrops)

    /** Reads a portrait end-of-term sheet: choice & back_note circles proposed, goal boxes cropped only (FR-008). */
    fun readTerm(
        frame: LumaFrame,
        qrCorners: List<Point2D>,
        spec: LayoutSpec,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: List<String> = emptyList(),
        extractCrops: Boolean = true,
    ): ReadOutcome = readGridSheet(frame, qrCorners, spec, spec.term, pupilCount, pageNumber, printedStudents, extractCrops)

    /** Reads a portrait availability sheet (7 weekday rows × 12 hourly circles). */
    fun readAvailability(
        frame: LumaFrame,
        qrCorners: List<Point2D>,
        spec: LayoutSpec,
        pageNumber: Int = 1,
        extractCrops: Boolean = true,
    ): ReadOutcome = readGridSheet(frame, qrCorners, spec, spec.availability, 7, pageNumber, emptyList(), extractCrops)

    private fun readGridSheet(
        frame: LumaFrame,
        qrCorners: List<Point2D>,
        spec: LayoutSpec,
        grid: GridLayout,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: List<String>,
        extractCrops: Boolean,
    ): ReadOutcome {
        if (centralMeanBrightness(frame) < 55.0) return ReadOutcome.Failure(ReadingError.TooDark)
        if (centralLaplacianVariance(frame) < 80.0) return ReadOutcome.Failure(ReadingError.Blurry)

        val scale = 640.0 / max(frame.width, frame.height).toDouble()
        val dw = max(1, (frame.width * scale).roundToInt())
        val dh = max(1, (frame.height * scale).roundToInt())
        val small = downsampleBilinear(frame, dw, dh)
        val binary = adaptiveThreshold(small, dw, dh)

        val qrPts = if (qrCorners.isNotEmpty()) qrCorners else listOf(Point2D(0.0, 0.0))
        val qrCx = qrPts.sumOf { it.x } / qrPts.size
        val qrCy = qrPts.sumOf { it.y } / qrPts.size
        val qrMinX = qrPts.minOf { it.x } * scale - 6.0
        val qrMaxX = qrPts.maxOf { it.x } * scale + 6.0
        val qrMinY = qrPts.minOf { it.y } * scale - 6.0
        val qrMaxY = qrPts.maxOf { it.y } * scale + 6.0

        val filtered = findSquareBlobs(binary, dw, dh).filterNot { it.cx in qrMinX..qrMaxX && it.cy in qrMinY..qrMaxY }
        val quads = findValidQuads(filtered, dw, dh)
        if (quads.isEmpty()) return ReadOutcome.Failure(ReadingError.MissingCorners)
        if (hasTwoDisjointQuads(quads)) return ReadOutcome.Failure(ReadingError.TwoSheetsInView)

        val qrCxSmall = qrCx * scale
        val qrCySmall = qrCy * scale
        val best = quads.firstOrNull { pointInConvexQuad(qrCxSmall, qrCySmall, it.corners) } ?: quads.maxBy { it.area }

        val fullCorners = best.corners.map { Point2D(it.x / scale, it.y / scale) }
        val ordered = orientCorners(fullCorners, Point2D(qrCx, qrCy), spec.qrCornerRtl == "top_left")

        val cw = grid.canonicalWidthPx
        val ch = grid.canonicalHeightPx
        val dstCorners = grid.canonicalCornerCenters(spec.cornerMarks, spec.pxPerMm)
        val hInv = solveHomography(dstCorners, ordered) ?: return ReadOutcome.Failure(ReadingError.MissingCorners)
        val warped = warpBilinear(frame, cw, ch, hInv)

        // Group circle columns in RTL appearance order.
        val groupOrder = ArrayList<String>()
        val groupCols = LinkedHashMap<String, MutableList<Int>>()
        val handwritingCols = ArrayList<Pair<Int, String>>()
        grid.columnsRtl.forEachIndexed { idx, col ->
            if (col.kind == "circle" && col.group != null) {
                if (col.group !in groupCols) {
                    groupOrder.add(col.group)
                    groupCols[col.group] = ArrayList()
                }
                groupCols.getValue(col.group).add(idx)
            } else if (col.kind == "handwriting") {
                handwritingCols.add(idx to col.key)
            }
        }

        val r = grid.circleRadiusPx(spec.pxPerMm)
        val rowH = grid.rowHeightPx(spec.pxPerMm)
        val pageOffset = (pageNumber - 1) * grid.rowsPerPage
        val answers = ArrayList<AnswerReading>()
        val handwritingCrops = LinkedHashMap<String, ImageCrop>()
        var unresolved = 0

        for (row in 0 until pupilCount) {
            val rowTop = grid.rowTopPx(row, spec.pxPerMm)
            val studentId = printedStudents.getOrNull(pageOffset + row)
            val rowCtx = if (extractCrops) extractGridRowContextCrop(warped, cw, ch, grid, spec.pxPerMm, row) else null

            for (group in groupOrder) {
                val colIndices = groupCols.getValue(group)
                val centers = colIndices.map { grid.cellCenterPx(it, row, spec.pxPerMm) }
                val states = centers.map { classifyCircle(warped, cw, ch, it.x, it.y, r) }
                val marked = states.indices.filter { states[it] == CircleState.Marked }
                val faint = states.indices.filter { states[it] == CircleState.Faint }

                val (status, reason, proposed) = when {
                    marked.isEmpty() && faint.isEmpty() -> Triple(AnswerStatus.Clear, null, "")
                    marked.size == 1 && faint.isEmpty() -> {
                        val key = grid.columnsRtl[colIndices[marked[0]]].key
                        Triple(AnswerStatus.Clear, null, MEMO_VALUE_MAP[key] ?: "1")
                    }
                    marked.size >= 2 -> {
                        val underlined = marked.filter { idx ->
                            val pt = centers[idx]
                            isUnderlined(warped, cw, ch, pt.x, pt.y, r, rowTop + rowH)
                        }
                        if (underlined.size == 1) {
                            val key = grid.columnsRtl[colIndices[underlined[0]]].key
                            Triple(AnswerStatus.Doubtful, DoubtReason.MultipleUnderlined, MEMO_VALUE_MAP[key] ?: "1")
                        } else {
                            Triple(AnswerStatus.Doubtful, DoubtReason.Multiple, null)
                        }
                    }
                    else -> Triple(AnswerStatus.Doubtful, DoubtReason.Faint, null)
                }

                val isClear = status == AnswerStatus.Clear
                if (!isClear) unresolved++
                val crops = if (extractCrops && !isClear) centers.map { extractCrop(warped, cw, ch, it.x, it.y, 40, 40) } else emptyList()
                answers.add(
                    AnswerReading(
                        row = row, day = 0, studentId = studentId, field = group,
                        status = status, proposedValue = proposed,
                        settledValue = if (isClear) proposed else null,
                        confirmed = isClear, doubtReason = reason,
                        circleCrops = crops, rowContextCrop = if (!isClear) rowCtx else null,
                    ),
                )
            }

            if (extractCrops) {
                for ((colIdx, colKey) in handwritingCols) {
                    val rect = grid.cellRectPx(colIdx, row, spec.pxPerMm)
                    if (hasHandwritingInk(warped, cw, ch, rect)) {
                        handwritingCrops["$row:$colKey"] = extractRectCrop(warped, cw, ch, rect)
                    }
                }
            }
        }

        if (extractCrops && grid.bottomHandwritingBox != null) {
            val box = grid.bottomHandwritingBox
            val rect = box.rectPx(spec.pxPerMm)
            if (hasHandwritingInk(warped, cw, ch, rect)) {
                handwritingCrops["sheet:${box.key}"] = extractRectCrop(warped, cw, ch, rect)
            }
        }

        val total = answers.size
        val ratio = if (total == 0) 0.0 else unresolved.toDouble() / total.toDouble()
        val cornersNorm = ordered.map { Point2D(it.x / frame.width.toDouble(), it.y / frame.height.toDouble()) }
        return ReadOutcome.Success(
            PageReading(
                pageNumber = pageNumber,
                answers = answers,
                takenProposed = emptyMap(),
                handwritingCrops = handwritingCrops,
                doubtfulRatio = ratio,
                exceedsDoubtCutoff = unresolved * 4 > total,
            ),
            cornersNorm,
        )
    }

    private fun hasHandwritingInk(img: ByteArray, cw: Int, ch: Int, rect: PixelRect): Boolean {
        val x0 = (rect.x0 + 6).coerceIn(0, cw - 1)
        val x1 = (rect.x1 - 6).coerceIn(x0 + 1, cw)
        val y0 = (rect.y0 + 5).coerceIn(0, ch - 1)
        val y1 = (rect.y1 - 5).coerceIn(y0 + 1, ch)
        var dark = 0
        var total = 0
        for (y in y0 until y1) {
            val rowOff = y * cw
            for (x in x0 until x1) {
                if ((img[rowOff + x].toInt() and 0xFF) < 165) dark++
                total++
            }
        }
        return total > 0 && dark.toDouble() / total.toDouble() >= 0.015
    }

    private fun extractRectCrop(img: ByteArray, cw: Int, ch: Int, rect: PixelRect): ImageCrop {
        val x0 = rect.x0.coerceIn(0, cw - 1)
        val x1 = rect.x1.coerceIn(x0 + 1, cw)
        val y0 = rect.y0.coerceIn(0, ch - 1)
        val y1 = rect.y1.coerceIn(y0 + 1, ch)
        val w = x1 - x0
        val h = y1 - y0
        val out = ByteArray(w * h)
        for (y in 0 until h) {
            System.arraycopy(img, (y0 + y) * cw + x0, out, y * w, w)
        }
        return ImageCrop(w, h, out)
    }

    private fun extractGridRowContextCrop(img: ByteArray, cw: Int, ch: Int, grid: GridLayout, pxPerMm: Double, row: Int): ImageCrop {
        val x0 = (grid.leftMm * pxPerMm).roundToInt().coerceIn(0, cw - 1)
        val x1 = (grid.rightMm * pxPerMm).roundToInt().coerceIn(x0 + 1, cw)
        val top = grid.rowTopPx(max(0, row - 1), pxPerMm).roundToInt().coerceIn(0, ch - 1)
        val bottom = grid.rowTopPx(min(grid.rowsPerPage, row + 2), pxPerMm).roundToInt().coerceIn(top + 1, ch)
        return extractRectCrop(img, cw, ch, PixelRect(x0, top, x1, bottom))
    }

    private fun centralMeanBrightness(frame: LumaFrame): Double {
        val x0 = (frame.width * 0.2).toInt()
        val x1 = (frame.width * 0.8).toInt()
        val y0 = (frame.height * 0.2).toInt()
        val y1 = (frame.height * 0.8).toInt()
        var sum = 0L
        var count = 0L
        val yArr = frame.y
        val w = frame.width
        for (y in y0 until y1) {
            val row = y * w
            for (x in x0 until x1) {
                sum += yArr[row + x].toInt() and 0xFF
                count++
            }
        }
        return if (count == 0L) 0.0 else sum.toDouble() / count.toDouble()
    }

    private fun centralLaplacianVariance(frame: LumaFrame): Double {
        val x0 = (frame.width * 0.2).toInt()
        val y0 = (frame.height * 0.2).toInt()
        val cw = max(3, (frame.width * 0.6).toInt())
        val ch = max(3, (frame.height * 0.6).toInt())
        val s = 320.0 / max(cw, ch).toDouble()
        val sw = max(3, (cw * s).roundToInt())
        val sh = max(3, (ch * s).roundToInt())
        val buf = DoubleArray(sw * sh)
        for (y in 0 until sh) {
            val sy = min(frame.height - 1, y0 + (y / s).toInt())
            val sRow = sy * frame.width
            for (x in 0 until sw) {
                val sx = min(frame.width - 1, x0 + (x / s).toInt())
                buf[y * sw + x] = (frame.y[sRow + sx].toInt() and 0xFF).toDouble()
            }
        }
        var sum = 0.0
        var sumSq = 0.0
        var n = 0
        for (y in 1 until sh - 1) {
            for (x in 1 until sw - 1) {
                val idx = y * sw + x
                val lap = buf[idx - sw] + buf[idx + sw] + buf[idx - 1] + buf[idx + 1] - 4.0 * buf[idx]
                sum += lap
                sumSq += lap * lap
                n++
            }
        }
        if (n == 0) return 0.0
        val mean = sum / n
        return sumSq / n - mean * mean
    }

    private fun downsampleBilinear(src: LumaFrame, dw: Int, dh: Int): IntArray {
        val out = IntArray(dw * dh)
        val sxMax = (src.width - 1).toDouble()
        val syMax = (src.height - 1).toDouble()
        val xr = src.width.toDouble() / dw.toDouble()
        val yr = src.height.toDouble() / dh.toDouble()
        for (y in 0 until dh) {
            val sy = min(syMax, (y + 0.5) * yr - 0.5).coerceAtLeast(0.0)
            val iy = sy.toInt()
            val iy1 = min(src.height - 1, iy + 1)
            val fy = sy - iy
            for (x in 0 until dw) {
                val sx = min(sxMax, (x + 0.5) * xr - 0.5).coerceAtLeast(0.0)
                val ix = sx.toInt()
                val ix1 = min(src.width - 1, ix + 1)
                val fx = sx - ix
                val p00 = src.sample(ix, iy)
                val p10 = src.sample(ix1, iy)
                val p01 = src.sample(ix, iy1)
                val p11 = src.sample(ix1, iy1)
                val v = (p00 * (1.0 - fx) + p10 * fx) * (1.0 - fy) + (p01 * (1.0 - fx) + p11 * fx) * fy
                out[y * dw + x] = v.roundToInt()
            }
        }
        return out
    }

    private fun adaptiveThreshold(gray: IntArray, w: Int, h: Int): BooleanArray {
        val integral = LongArray((w + 1) * (h + 1))
        val stride = w + 1
        for (y in 0 until h) {
            var rowSum = 0L
            for (x in 0 until w) {
                rowSum += gray[y * w + x]
                integral[(y + 1) * stride + (x + 1)] = integral[y * stride + (x + 1)] + rowSum
            }
        }
        val win = max(15, (w / 16) or 1)
        val half = win / 2
        val black = BooleanArray(w * h)
        for (y in 0 until h) {
            val y0 = max(0, y - half)
            val y1 = min(h - 1, y + half)
            for (x in 0 until w) {
                val x0 = max(0, x - half)
                val x1 = min(w - 1, x + half)
                val area = (x1 - x0 + 1).toLong() * (y1 - y0 + 1).toLong()
                val sum = integral[(y1 + 1) * stride + (x1 + 1)] - integral[y0 * stride + (x1 + 1)] -
                    integral[(y1 + 1) * stride + x0] + integral[y0 * stride + x0]
                black[y * w + x] = gray[y * w + x].toLong() * area * 100L < sum * 85L
            }
        }
        return black
    }

    private fun findSquareBlobs(black: BooleanArray, w: Int, h: Int): List<Blob> {
        val visited = BooleanArray(w * h)
        val blobs = ArrayList<Blob>()
        val stack = IntArray(w * h)
        for (i in 0 until w * h) {
            if (!black[i] || visited[i]) continue
            var top = 0
            stack[top++] = i
            visited[i] = true
            var area = 0
            var sumX = 0L
            var sumY = 0L
            var minX = w
            var maxX = 0
            var minY = h
            var maxY = 0
            while (top > 0) {
                val idx = stack[--top]
                val x = idx % w
                val y = idx / w
                area++
                sumX += x
                sumY += y
                if (x < minX) minX = x
                if (x > maxX) maxX = x
                if (y < minY) minY = y
                if (y > maxY) maxY = y
                if (x > 0 && black[idx - 1] && !visited[idx - 1]) { visited[idx - 1] = true; stack[top++] = idx - 1 }
                if (x + 1 < w && black[idx + 1] && !visited[idx + 1]) { visited[idx + 1] = true; stack[top++] = idx + 1 }
                if (y > 0 && black[idx - w] && !visited[idx - w]) { visited[idx - w] = true; stack[top++] = idx - w }
                if (y + 1 < h && black[idx + w] && !visited[idx + w]) { visited[idx + w] = true; stack[top++] = idx + w }
            }
            if (area !in 15..4000) continue
            val bw = (maxX - minX + 1).toDouble()
            val bh = (maxY - minY + 1).toDouble()
            val solidity = area.toDouble() / (bw * bh)
            val aspect = bw / bh
            if (solidity >= 0.65 && aspect in 0.65..1.50) {
                blobs.add(Blob(sumX.toDouble() / area, sumY.toDouble() / area, area, minX, maxX, minY, maxY))
            }
        }
        return blobs.sortedByDescending { it.area }.take(24)
    }

    private fun findValidQuads(blobs: List<Blob>, dw: Int, dh: Int): List<Quad> {
        val quads = ArrayList<Quad>()
        val minArea = 0.08 * dw.toDouble() * dh.toDouble()
        val n = blobs.size
        for (a in 0 until n) for (b in a + 1 until n) for (c in b + 1 until n) for (d in c + 1 until n) {
            val pts = listOf(blobs[a], blobs[b], blobs[c], blobs[d]).map { Point2D(it.cx, it.cy) }
            val cx = pts.sumOf { it.x } / 4.0
            val cy = pts.sumOf { it.y } / 4.0
            val ordered = pts.sortedBy { kotlin.math.atan2(it.y - cy, it.x - cx) }
            if (!isConvex(ordered)) continue
            val s0 = dist(ordered[0], ordered[1])
            val s1 = dist(ordered[1], ordered[2])
            val s2 = dist(ordered[2], ordered[3])
            val s3 = dist(ordered[3], ordered[0])
            val minSide = minOf(s0, s1, s2, s3)
            if (minSide < 0.15 * min(dw, dh)) continue
            val opp1 = max(s0, s2) / min(s0, s2)
            val opp2 = max(s1, s3) / min(s1, s3)
            if (opp1 > 1.45 || opp2 > 1.45) continue
            val avgA = (s0 + s2) / 2.0
            val avgB = (s1 + s3) / 2.0
            val ratio = max(avgA, avgB) / min(avgA, avgB)
            if (ratio !in 1.15..1.75) continue
            val diag1 = dist(ordered[0], ordered[2])
            val diag2 = dist(ordered[1], ordered[3])
            if (max(diag1, diag2) / min(diag1, diag2) > 1.40) continue
            val area = polygonArea(ordered)
            if (area >= minArea) quads.add(Quad(ordered, area, cx, cy))
        }
        return quads.sortedByDescending { it.area }
    }

    private fun hasTwoDisjointQuads(quads: List<Quad>): Boolean {
        for (i in quads.indices) {
            val a = quads[i]
            val aMinX = a.corners.minOf { it.x }; val aMaxX = a.corners.maxOf { it.x }
            val aMinY = a.corners.minOf { it.y }; val aMaxY = a.corners.maxOf { it.y }
            for (j in i + 1 until quads.size) {
                val b = quads[j]
                val bMinX = b.corners.minOf { it.x }; val bMaxX = b.corners.maxOf { it.x }
                val bMinY = b.corners.minOf { it.y }; val bMaxY = b.corners.maxOf { it.y }
                val overlaps = aMinX < bMaxX && aMaxX > bMinX && aMinY < bMaxY && aMaxY > bMinY
                if (!overlaps) return true
            }
        }
        return false
    }

    private fun isConvex(pts: List<Point2D>): Boolean {
        var sign = 0.0
        for (i in 0 until 4) {
            val p0 = pts[i]
            val p1 = pts[(i + 1) % 4]
            val p2 = pts[(i + 2) % 4]
            val cross = (p1.x - p0.x) * (p2.y - p1.y) - (p1.y - p0.y) * (p2.x - p1.x)
            if (abs(cross) < 1e-6) return false
            if (sign == 0.0) sign = cross else if (sign * cross < 0) return false
        }
        return true
    }

    private fun pointInConvexQuad(px: Double, py: Double, pts: List<Point2D>): Boolean {
        var sign = 0.0
        for (i in 0 until 4) {
            val p0 = pts[i]
            val p1 = pts[(i + 1) % 4]
            val cross = (p1.x - p0.x) * (py - p0.y) - (p1.y - p0.y) * (px - p0.x)
            if (sign == 0.0) sign = cross else if (sign * cross < 0) return false
        }
        return true
    }

    private fun polygonArea(pts: List<Point2D>): Double {
        var sum = 0.0
        for (i in 0 until 4) {
            val a = pts[i]
            val b = pts[(i + 1) % 4]
            sum += a.x * b.y - b.x * a.y
        }
        return abs(sum) * 0.5
    }

    private fun orientCorners(corners: List<Point2D>, qrCenter: Point2D, qrIsTopLeft: Boolean): List<Point2D> {
        val cx = corners.sumOf { it.x } / 4.0
        val cy = corners.sumOf { it.y } / 4.0
        val cw = corners.sortedBy { kotlin.math.atan2(it.y - cy, it.x - cx) }
        val nearestIdx = cw.indices.minBy { dist(cw[it], qrCenter) }
        val shift = if (qrIsTopLeft) nearestIdx else (nearestIdx + 3) % 4
        return (0 until 4).map { cw[(shift + it) % 4] }
    }

    private fun solveHomography(src: List<Point2D>, dst: List<Point2D>): DoubleArray? {
        val a = Array(8) { DoubleArray(9) }
        for (i in 0 until 4) {
            val sx = src[i].x; val sy = src[i].y
            val dx = dst[i].x; val dy = dst[i].y
            a[2 * i] = doubleArrayOf(sx, sy, 1.0, 0.0, 0.0, 0.0, -dx * sx, -dx * sy, dx)
            a[2 * i + 1] = doubleArrayOf(0.0, 0.0, 0.0, sx, sy, 1.0, -dy * sx, -dy * sy, dy)
        }
        for (col in 0 until 8) {
            var pivot = col
            for (r in col + 1 until 8) if (abs(a[r][col]) > abs(a[pivot][col])) pivot = r
            if (abs(a[pivot][col]) < 1e-12) return null
            val tmp = a[col]; a[col] = a[pivot]; a[pivot] = tmp
            val div = a[col][col]
            for (j in col..8) a[col][j] /= div
            for (r in 0 until 8) {
                if (r == col) continue
                val f = a[r][col]
                for (j in col..8) a[r][j] -= f * a[col][j]
            }
        }
        return DoubleArray(9) { if (it < 8) a[it][8] else 1.0 }
    }

    private fun warpBilinear(src: LumaFrame, cw: Int, ch: Int, hInv: DoubleArray): ByteArray {
        val out = ByteArray(cw * ch)
        val w = src.width
        val h = src.height
        val yArr = src.y
        for (y in 0 until ch) {
            for (x in 0 until cw) {
                val denom = hInv[6] * x + hInv[7] * y + hInv[8]
                val sx = (hInv[0] * x + hInv[1] * y + hInv[2]) / denom
                val sy = (hInv[3] * x + hInv[4] * y + hInv[5]) / denom
                if (sx >= 0.0 && sx < w - 1 && sy >= 0.0 && sy < h - 1) {
                    val ix = sx.toInt(); val iy = sy.toInt()
                    val fx = sx - ix; val fy = sy - iy
                    val p00 = yArr[iy * w + ix].toInt() and 0xFF
                    val p10 = yArr[iy * w + ix + 1].toInt() and 0xFF
                    val p01 = yArr[(iy + 1) * w + ix].toInt() and 0xFF
                    val p11 = yArr[(iy + 1) * w + ix + 1].toInt() and 0xFF
                    val v = (p00 * (1.0 - fx) + p10 * fx) * (1.0 - fy) + (p01 * (1.0 - fx) + p11 * fx) * fy
                    out[y * cw + x] = v.roundToInt().coerceIn(0, 255).toByte()
                } else {
                    out[y * cw + x] = 242.toByte()
                }
            }
        }
        return out
    }

    private fun isRowFolded(
        img: ByteArray, cw: Int, ch: Int, spec: LayoutSpec, row: Int, dayCount: Int, r: Double, rowTop: Double, rowH: Double,
    ): Boolean {
        val bottomY = min(ch - 1, (rowTop + rowH).roundToInt())
        val xStart = (spec.attendance.table.leftMm * spec.pxPerMm + 4.0).roundToInt().coerceIn(0, cw - 1)
        val xEnd = (spec.attendance.table.dayAreaRightMm * spec.pxPerMm - 4.0).roundToInt().coerceIn(0, cw - 1)
        var darkBorder = 0
        var totalBorder = 0
        var x = xStart
        while (x < xEnd) {
            var localMin = 255
            for (dy in -2..2) {
                val py = (bottomY + dy).coerceIn(0, ch - 1)
                val v = img[py * cw + x].toInt() and 0xFF
                if (v < localMin) localMin = v
            }
            if (localMin < 180) darkBorder++
            totalBorder++
            x += 4
        }
        if (totalBorder > 0 && darkBorder.toDouble() / totalBorder.toDouble() < 0.50) return true

        // Check that expected printed circle rings actually have dark strokes.
        var ringDark = 0
        var ringTotal = 0
        for (d in 0 until dayCount) {
            val pt = spec.circleCenterPx(d, 0, row, dayCount)
            for (k in 0 until 12) {
                val ang = k * (2.0 * Math.PI / 12.0)
                val rx = (pt.x + r * kotlin.math.cos(ang)).roundToInt().coerceIn(1, cw - 2)
                val ry = (pt.y + r * kotlin.math.sin(ang)).roundToInt().coerceIn(1, ch - 2)
                var minV = 255
                for (oy in -1..1) for (ox in -1..1) {
                    val v = img[(ry + oy) * cw + (rx + ox)].toInt() and 0xFF
                    if (v < minV) minV = v
                }
                if (minV < 180) ringDark++
                ringTotal++
            }
        }
        return ringTotal > 0 && ringDark.toDouble() / ringTotal.toDouble() < 0.35
    }

    private fun localBackground(img: ByteArray, cw: Int, ch: Int, cx: Double, cy: Double, r: Double): Double {
        val rMin = 1.25 * r
        val rMax = 1.60 * r
        val x0 = max(0, floor(cx - rMax).toInt())
        val x1 = min(cw - 1, ceil(cx + rMax).toInt())
        val y0 = max(0, floor(cy - rMax).toInt())
        val y1 = min(ch - 1, ceil(cy + rMax).toInt())
        val hist = IntArray(256)
        var count = 0
        for (y in y0..y1) {
            val dy = y - cy
            for (x in x0..x1) {
                val d = hypot(x - cx, dy)
                if (d in rMin..rMax) {
                    hist[img[y * cw + x].toInt() and 0xFF]++
                    count++
                }
            }
        }
        if (count == 0) return 242.0
        val target = (count * 8) / 10
        var acc = 0
        for (v in 0..255) {
            acc += hist[v]
            if (acc >= target) return v.toDouble()
        }
        return 242.0
    }

    private fun classifyCircle(img: ByteArray, cw: Int, ch: Int, cx: Double, cy: Double, r: Double): CircleState {
        val bg = localBackground(img, cw, ch, cx, cy, r)
        val thresh = bg - max(28.0, 0.18 * bg)
        val rIn = 0.72 * r
        val x0 = max(0, floor(cx - rIn).toInt())
        val x1 = min(cw - 1, ceil(cx + rIn).toInt())
        val y0 = max(0, floor(cy - rIn).toInt())
        val y1 = min(ch - 1, ceil(cy + rIn).toInt())
        var dark = 0
        var total = 0
        for (y in y0..y1) {
            val dy = y - cy
            for (x in x0..x1) {
                if (hypot(x - cx, dy) <= rIn) {
                    if ((img[y * cw + x].toInt() and 0xFF).toDouble() < thresh) dark++
                    total++
                }
            }
        }
        if (total == 0) return CircleState.Empty
        val fill = dark.toDouble() / total.toDouble()
        return when {
            fill < 0.06 -> CircleState.Empty
            fill >= 0.18 -> CircleState.Marked
            else -> CircleState.Faint
        }
    }

    private fun isUnderlined(img: ByteArray, cw: Int, ch: Int, cx: Double, cy: Double, r: Double, rowBottom: Double): Boolean {
        val bg = localBackground(img, cw, ch, cx, cy, r)
        val thresh = bg - max(28.0, 0.18 * bg)
        val y0 = max(0, (cy + 1.05 * r).roundToInt())
        val y1 = min(ch - 1, min((cy + 1.55 * r).roundToInt(), (rowBottom - 2.0).toInt()))
        val x0 = max(0, (cx - 0.80 * r).roundToInt())
        val x1 = min(cw - 1, (cx + 0.80 * r).roundToInt())
        if (y1 < y0 || x1 < x0) return false
        var bestRun = 0
        var run = 0
        for (x in x0..x1) {
            var hasDark = false
            for (y in y0..y1) {
                if ((img[y * cw + x].toInt() and 0xFF).toDouble() < thresh) { hasDark = true; break }
            }
            if (hasDark) {
                run++
                if (run > bestRun) bestRun = run
            } else {
                run = 0
            }
        }
        return bestRun.toDouble() >= 0.65 * (2.0 * r)
    }

    private fun extractCrop(img: ByteArray, cw: Int, ch: Int, cx: Double, cy: Double, w: Int, h: Int): ImageCrop {
        val out = ByteArray(w * h)
        val ox = (cx - w / 2.0).roundToInt()
        val oy = (cy - h / 2.0).roundToInt()
        for (y in 0 until h) {
            val sy = (oy + y).coerceIn(0, ch - 1)
            for (x in 0 until w) {
                val sx = (ox + x).coerceIn(0, cw - 1)
                out[y * w + x] = img[sy * cw + sx]
            }
        }
        return ImageCrop(w, h, out)
    }

    private fun extractRowContextCrop(img: ByteArray, cw: Int, ch: Int, spec: LayoutSpec, row: Int): ImageCrop {
        val x0 = (spec.attendance.table.leftMm * spec.pxPerMm).roundToInt().coerceIn(0, cw - 1)
        val x1 = (spec.attendance.table.dayAreaRightMm * spec.pxPerMm).roundToInt().coerceIn(x0 + 1, cw)
        val top = spec.rowTopPx(max(0, row - 1)).roundToInt().coerceIn(0, ch - 1)
        val bottom = (spec.rowTopPx(min(spec.attendance.table.rowsPerPage, row + 2))).roundToInt().coerceIn(top + 1, ch)
        val w = x1 - x0
        val h = bottom - top
        val out = ByteArray(w * h)
        for (y in 0 until h) {
            System.arraycopy(img, (top + y) * cw + x0, out, y * w, w)
        }
        return ImageCrop(w, h, out)
    }

    private fun dist(a: Point2D, b: Point2D): Double = hypot(a.x - b.x, a.y - b.y)
}
