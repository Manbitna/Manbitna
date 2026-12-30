import Foundation

/// Tracks corner stability across consecutive frames on the 640 px grid (omr-algorithm.md step 2).
final class SteadinessTracker {
    private var previous: [Point2D]?

    func isSteady(corners640: [Point2D], frameDurationMs: Int64) -> Bool {
        if frameDurationMs > 400 {
            previous = corners640
            return true
        }
        let prev = previous
        previous = corners640
        guard let prev, prev.count == 4, corners640.count == 4 else { return false }
        let maxDelta = (0..<4).map { hypot(corners640[$0].x - prev[$0].x, corners640[$0].y - prev[$0].y) }.max() ?? .infinity
        return maxDelta < 4.0
    }

    func reset() {
        previous = nil
    }
}

/// Deterministic zero-dependency on-device OMR engine matching `contracts/omr-algorithm.md` (060 R4).
/// Full frames and warped canonical buffers are never retained after returning `ReadOutcome`.
enum SheetReader {
    private struct Blob {
        let cx: Double; let cy: Double; let area: Int
        let minX: Int; let maxX: Int; let minY: Int; let maxY: Int
    }

    private struct Quad {
        let corners: [Point2D]; let area: Double; let cx: Double; let cy: Double
    }

    private enum CircleState { case empty, faint, marked }

    static func readAttendance(
        frame: LumaFrame,
        qrCorners: [Point2D],
        spec: LayoutSpec,
        dayCount: Int,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: [String] = [],
        sessionIds: [String] = [],
        extractCrops: Bool = true
    ) -> ReadOutcome {
        // Step 2: Quality gates on central 60% crop.
        if centralMeanBrightness(frame) < 55.0 { return .failure(.tooDark) }
        if centralLaplacianVariance(frame) < 80.0 { return .failure(.blurry) }

        // Step 3: Downsample to 640 px long edge, Bradley-Roth adaptive threshold, find square corner marks.
        let scale = 640.0 / Double(max(frame.width, frame.height))
        let dw = max(1, Int((Double(frame.width) * scale).rounded()))
        let dh = max(1, Int((Double(frame.height) * scale).rounded()))
        let small = downsampleBilinear(frame, dw: dw, dh: dh)
        let binary = adaptiveThreshold(small, w: dw, h: dh)

        let qrPts = qrCorners.isEmpty ? [Point2D(x: 0, y: 0)] : qrCorners
        let qrCx = qrPts.reduce(0.0) { $0 + $1.x } / Double(qrPts.count)
        let qrCy = qrPts.reduce(0.0) { $0 + $1.y } / Double(qrPts.count)
        let qrMinX = (qrPts.map(\.x).min() ?? 0) * scale - 6.0
        let qrMaxX = (qrPts.map(\.x).max() ?? 0) * scale + 6.0
        let qrMinY = (qrPts.map(\.y).min() ?? 0) * scale - 6.0
        let qrMaxY = (qrPts.map(\.y).max() ?? 0) * scale + 6.0

        let filtered = findSquareBlobs(binary, w: dw, h: dh).filter {
            !($0.cx >= qrMinX && $0.cx <= qrMaxX && $0.cy >= qrMinY && $0.cy <= qrMaxY)
        }
        let quads = findValidQuads(filtered, dw: dw, dh: dh)
        guard !quads.isEmpty else { return .failure(.missingCorners) }

        if hasTwoDisjointQuads(quads) { return .failure(.twoSheetsInView) }

        let qrCxSmall = qrCx * scale
        let qrCySmall = qrCy * scale
        let best = quads.first { pointInConvexQuad(qrCxSmall, qrCySmall, $0.corners) } ?? quads[0]

        let fullCorners = best.corners.map { Point2D(x: $0.x / scale, y: $0.y / scale) }
        let ordered = orientCorners(fullCorners, qrCenter: Point2D(x: qrCx, y: qrCy), qrIsTopLeft: spec.qr_corner_rtl == "top_left")

        // Step 5: Homography warp to canonical 4 px/mm grid.
        let cw = spec.attendance.canonical_width_px
        let ch = spec.attendance.canonical_height_px
        let dstCorners = spec.canonicalCornerCenters()
        guard let hInv = solveHomography(src: dstCorners, dst: ordered) else { return .failure(.missingCorners) }
        let warped = warpBilinear(frame, cw: cw, ch: ch, hInv: hInv)

        // Steps 6–10: Classify rows, circles, underlines, taken circles, and extract tiny crops.
        let r = spec.circleRadiusPx()
        let rowH = spec.rowHeightPx()
        let subNames = spec.attendance.table.subcolumns_rtl
        var answers: [AnswerReading] = []
        answers.reserveCapacity(pupilCount * dayCount)
        var unresolved = 0
        let pageOffset = (pageNumber - 1) * spec.attendance.table.rows_per_page

        for row in 0..<pupilCount {
            let rowTop = spec.rowTopPx(rowIndex: row)
            let folded = isRowFolded(warped, cw: cw, ch: ch, spec: spec, row: row, dayCount: dayCount, r: r, rowTop: rowTop, rowH: rowH)
            let studentIdx = pageOffset + row
            let studentId = studentIdx < printedStudents.count ? printedStudents[studentIdx] : nil
            let rowCtx = (extractCrops && !folded) ? extractRowContextCrop(warped, cw: cw, ch: ch, spec: spec, row: row) : nil

            for day in 0..<dayCount {
                let field = day < sessionIds.count ? "attendance:\(sessionIds[day])" : "attendance:d\(day)"
                if folded {
                    answers.append(AnswerReading(
                        row: row, day: day, studentId: studentId, field: field,
                        status: .unread, proposedValue: nil, settledValue: nil,
                        confirmed: false, doubtReason: .unread, circleCrops: [], rowContextCrop: nil
                    ))
                    unresolved += 1
                    continue
                }
                let centers = (0..<3).map { spec.circleCenterPx(dayIndex: day, subIndex: $0, rowIndex: row, dayCount: dayCount) }
                let states = centers.map { classifyCircle(warped, cw: cw, ch: ch, cx: $0.x, cy: $0.y, r: r) }
                let marked = states.indices.filter { states[$0] == .marked }
                let faint = states.indices.filter { states[$0] == .faint }

                let status: AnswerStatus
                let reason: DoubtReason?
                let proposed: String?
                if marked.isEmpty && faint.isEmpty {
                    status = .clear; reason = nil; proposed = "present"
                } else if marked.count == 1 && faint.isEmpty {
                    status = .clear; reason = nil; proposed = subNames[marked[0]]
                } else if marked.count >= 2 {
                    let underlined = marked.filter {
                        isUnderlined(warped, cw: cw, ch: ch, cx: centers[$0].x, cy: centers[$0].y, r: r, rowBottom: rowTop + rowH)
                    }
                    if underlined.count == 1 {
                        status = .doubtful; reason = .multipleUnderlined; proposed = subNames[underlined[0]]
                    } else {
                        status = .doubtful; reason = .multiple; proposed = nil
                    }
                } else {
                    status = .doubtful; reason = .faint; proposed = nil
                }

                let isClear = status == .clear
                if !isClear { unresolved += 1 }
                let needsVisual = extractCrops && (!isClear || proposed != "present")
                let crops = needsVisual ? centers.map { extractCrop(warped, cw: cw, ch: ch, cx: $0.x, cy: $0.y, w: 40, h: 40) } : []
                answers.append(AnswerReading(
                    row: row, day: day, studentId: studentId, field: field,
                    status: status, proposedValue: proposed,
                    settledValue: isClear ? proposed : nil,
                    confirmed: isClear, doubtReason: reason,
                    circleCrops: crops, rowContextCrop: needsVisual ? rowCtx : nil
                ))
            }
        }

        var takenProposed: [Int: Bool] = [:]
        for day in 0..<dayCount {
            let pt = spec.takenCenterPx(dayIndex: day, dayCount: dayCount)
            takenProposed[day] = classifyCircle(warped, cw: cw, ch: ch, cx: pt.x, cy: pt.y, r: r) == .marked
        }

        let total = answers.count
        let ratio = total == 0 ? 0.0 : Double(unresolved) / Double(total)
        let cornersNorm = ordered.map { Point2D(x: $0.x / Double(frame.width), y: $0.y / Double(frame.height)) }
        return .success(
            PageReading(
                pageNumber: pageNumber,
                answers: answers,
                takenProposed: takenProposed,
                handwritingCrops: [:],
                doubtfulRatio: ratio,
                exceedsDoubtCutoff: unresolved * 4 > total
            ),
            cornersNormalized: cornersNorm
        )
    }

    private static let memoValueMap: [String: String] = [
        "owed_all": "all", "owed_half": "half",
        "new_mastered": "mastered", "new_memorized": "memorized", "new_revision": "revision",
        "review_mastered": "mastered", "review_memorized": "memorized", "review_revision": "revision",
        "next_5": "5", "next_10": "10", "next_20": "20",
        "unit_surah": "surah", "unit_verses": "verses", "unit_page": "page",
        "unit_eighth": "eighth", "unit_quarter": "quarter", "unit_half": "half", "unit_hizb": "hizb",
    ]

    /// Reads a landscape recitation sheet: circles proposed, handwritten `other_passage` cropped only (FR-008).
    static func readRecitation(
        frame: LumaFrame,
        qrCorners: [Point2D],
        spec: LayoutSpec,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: [String] = [],
        extractCrops: Bool = true
    ) -> ReadOutcome {
        readGridSheet(frame: frame, qrCorners: qrCorners, spec: spec, grid: spec.recitation, pupilCount: pupilCount, pageNumber: pageNumber, printedStudents: printedStudents, extractCrops: extractCrops)
    }

    /// Reads a landscape start sheet: `unit` circles proposed, handwritten boxes cropped only (FR-008).
    static func readStart(
        frame: LumaFrame,
        qrCorners: [Point2D],
        spec: LayoutSpec,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: [String] = [],
        extractCrops: Bool = true
    ) -> ReadOutcome {
        readGridSheet(frame: frame, qrCorners: qrCorners, spec: spec, grid: spec.start, pupilCount: pupilCount, pageNumber: pageNumber, printedStudents: printedStudents, extractCrops: extractCrops)
    }

    /// Reads a landscape exercises sheet: hand-in circles proposed, `new_exercises` box cropped only (FR-008).
    static func readExercises(
        frame: LumaFrame,
        qrCorners: [Point2D],
        spec: LayoutSpec,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: [String] = [],
        extractCrops: Bool = true
    ) -> ReadOutcome {
        readGridSheet(frame: frame, qrCorners: qrCorners, spec: spec, grid: spec.exercises, pupilCount: pupilCount, pageNumber: pageNumber, printedStudents: printedStudents, extractCrops: extractCrops)
    }

    /// Reads a portrait end-of-term sheet: choice & back_note circles proposed, goal boxes cropped only (FR-008).
    static func readTerm(
        frame: LumaFrame,
        qrCorners: [Point2D],
        spec: LayoutSpec,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: [String] = [],
        extractCrops: Bool = true
    ) -> ReadOutcome {
        readGridSheet(frame: frame, qrCorners: qrCorners, spec: spec, grid: spec.term, pupilCount: pupilCount, pageNumber: pageNumber, printedStudents: printedStudents, extractCrops: extractCrops)
    }

    /// Reads a portrait availability sheet (7 weekday rows × 12 hourly circles).
    static func readAvailability(
        frame: LumaFrame,
        qrCorners: [Point2D],
        spec: LayoutSpec,
        pageNumber: Int = 1,
        extractCrops: Bool = true
    ) -> ReadOutcome {
        readGridSheet(frame: frame, qrCorners: qrCorners, spec: spec, grid: spec.availability, pupilCount: 7, pageNumber: pageNumber, printedStudents: [], extractCrops: extractCrops)
    }

    private static func readGridSheet(
        frame: LumaFrame,
        qrCorners: [Point2D],
        spec: LayoutSpec,
        grid: LayoutSpec.GridSheet,
        pupilCount: Int,
        pageNumber: Int,
        printedStudents: [String],
        extractCrops: Bool
    ) -> ReadOutcome {
        if centralMeanBrightness(frame) < 55.0 { return .failure(.tooDark) }
        if centralLaplacianVariance(frame) < 80.0 { return .failure(.blurry) }

        let scale = 640.0 / Double(max(frame.width, frame.height))
        let dw = max(1, Int((Double(frame.width) * scale).rounded()))
        let dh = max(1, Int((Double(frame.height) * scale).rounded()))
        let small = downsampleBilinear(frame, dw: dw, dh: dh)
        let binary = adaptiveThreshold(small, w: dw, h: dh)

        let qrPts = qrCorners.isEmpty ? [Point2D(x: 0, y: 0)] : qrCorners
        let qrCx = qrPts.reduce(0.0) { $0 + $1.x } / Double(qrPts.count)
        let qrCy = qrPts.reduce(0.0) { $0 + $1.y } / Double(qrPts.count)
        let qrMinX = (qrPts.map(\.x).min() ?? 0) * scale - 6.0
        let qrMaxX = (qrPts.map(\.x).max() ?? 0) * scale + 6.0
        let qrMinY = (qrPts.map(\.y).min() ?? 0) * scale - 6.0
        let qrMaxY = (qrPts.map(\.y).max() ?? 0) * scale + 6.0

        let filtered = findSquareBlobs(binary, w: dw, h: dh).filter {
            !($0.cx >= qrMinX && $0.cx <= qrMaxX && $0.cy >= qrMinY && $0.cy <= qrMaxY)
        }
        let quads = findValidQuads(filtered, dw: dw, dh: dh)
        guard !quads.isEmpty else { return .failure(.missingCorners) }
        if hasTwoDisjointQuads(quads) { return .failure(.twoSheetsInView) }

        let qrCxSmall = qrCx * scale
        let qrCySmall = qrCy * scale
        let best = quads.first { pointInConvexQuad(qrCxSmall, qrCySmall, $0.corners) } ?? quads[0]

        let fullCorners = best.corners.map { Point2D(x: $0.x / scale, y: $0.y / scale) }
        let ordered = orientCorners(fullCorners, qrCenter: Point2D(x: qrCx, y: qrCy), qrIsTopLeft: spec.qr_corner_rtl == "top_left")

        let cw = grid.canonical_width_px
        let ch = grid.canonical_height_px
        let dstCorners = grid.canonicalCornerCenters(cornerMarks: spec.corner_marks, pxPerMm: spec.canonical_px_per_mm)
        guard let hInv = solveHomography(src: dstCorners, dst: ordered) else { return .failure(.missingCorners) }
        let warped = warpBilinear(frame, cw: cw, ch: ch, hInv: hInv)

        var groupOrder: [String] = []
        var groupCols: [String: [Int]] = [:]
        var handwritingCols: [(Int, String)] = []
        for (idx, col) in grid.table.columns_rtl.enumerated() {
            if col.kind == "circle", let group = col.group {
                if groupCols[group] == nil {
                    groupOrder.append(group)
                    groupCols[group] = []
                }
                groupCols[group]?.append(idx)
            } else if col.kind == "handwriting" {
                handwritingCols.append((idx, col.key))
            }
        }

        let pxPerMm = spec.canonical_px_per_mm
        let r = grid.circleRadiusPx(pxPerMm: pxPerMm)
        let rowH = grid.rowHeightPx(pxPerMm: pxPerMm)
        let pageOffset = (pageNumber - 1) * grid.table.rows_per_page
        var answers: [AnswerReading] = []
        var handwritingCrops: [String: ImageCrop] = [:]
        var unresolved = 0

        for row in 0..<pupilCount {
            let rowTop = grid.rowTopPx(rowIndex: row, pxPerMm: pxPerMm)
            let studentIdx = pageOffset + row
            let studentId = studentIdx < printedStudents.count ? printedStudents[studentIdx] : nil
            let rowCtx = extractCrops ? extractGridRowContextCrop(warped, cw: cw, ch: ch, grid: grid, pxPerMm: pxPerMm, row: row) : nil

            for group in groupOrder {
                let colIndices = groupCols[group] ?? []
                let centers = colIndices.map { grid.cellCenterPx(colIndex: $0, rowIndex: row, pxPerMm: pxPerMm) }
                let states = centers.map { classifyCircle(warped, cw: cw, ch: ch, cx: $0.x, cy: $0.y, r: r) }
                let marked = states.indices.filter { states[$0] == .marked }
                let faint = states.indices.filter { states[$0] == .faint }

                let status: AnswerStatus
                let reason: DoubtReason?
                let proposed: String?
                if marked.isEmpty && faint.isEmpty {
                    status = .clear; reason = nil; proposed = ""
                } else if marked.count == 1 && faint.isEmpty {
                    let key = grid.table.columns_rtl[colIndices[marked[0]]].key
                    status = .clear; reason = nil; proposed = memoValueMap[key] ?? "1"
                } else if marked.count >= 2 {
                    let underlined = marked.filter {
                        isUnderlined(warped, cw: cw, ch: ch, cx: centers[$0].x, cy: centers[$0].y, r: r, rowBottom: rowTop + rowH)
                    }
                    if underlined.count == 1 {
                        let key = grid.table.columns_rtl[colIndices[underlined[0]]].key
                        status = .doubtful; reason = .multipleUnderlined; proposed = memoValueMap[key] ?? "1"
                    } else {
                        status = .doubtful; reason = .multiple; proposed = nil
                    }
                } else {
                    status = .doubtful; reason = .faint; proposed = nil
                }

                let isClear = status == .clear
                if !isClear { unresolved += 1 }
                let crops = (extractCrops && !isClear) ? centers.map { extractCrop(warped, cw: cw, ch: ch, cx: $0.x, cy: $0.y, w: 40, h: 40) } : []
                answers.append(AnswerReading(
                    row: row, day: 0, studentId: studentId, field: group,
                    status: status, proposedValue: proposed,
                    settledValue: isClear ? proposed : nil,
                    confirmed: isClear, doubtReason: reason,
                    circleCrops: crops, rowContextCrop: isClear ? nil : rowCtx
                ))
            }

            if extractCrops {
                for (colIdx, colKey) in handwritingCols {
                    let rect = grid.cellRectPx(colIndex: colIdx, rowIndex: row, pxPerMm: pxPerMm)
                    if hasHandwritingInk(warped, cw: cw, ch: ch, rect: rect) {
                        handwritingCrops["\(row):\(colKey)"] = extractRectCrop(warped, cw: cw, ch: ch, rect: rect)
                    }
                }
            }
        }

        if extractCrops, let box = grid.table.bottom_handwriting_box {
            let rect = box.rectPx(pxPerMm: pxPerMm)
            if hasHandwritingInk(warped, cw: cw, ch: ch, rect: rect) {
                handwritingCrops["sheet:\(box.key)"] = extractRectCrop(warped, cw: cw, ch: ch, rect: rect)
            }
        }

        let total = answers.count
        let ratio = total == 0 ? 0.0 : Double(unresolved) / Double(total)
        let cornersNorm = ordered.map { Point2D(x: $0.x / Double(frame.width), y: $0.y / Double(frame.height)) }
        return .success(
            PageReading(
                pageNumber: pageNumber,
                answers: answers,
                takenProposed: [:],
                handwritingCrops: handwritingCrops,
                doubtfulRatio: ratio,
                exceedsDoubtCutoff: unresolved * 4 > total
            ),
            cornersNormalized: cornersNorm
        )
    }

    private static func hasHandwritingInk(_ img: [UInt8], cw: Int, ch: Int, rect: LayoutSpec.PixelRect) -> Bool {
        let x0 = max(0, min(cw - 1, rect.x0 + 6))
        let x1 = max(x0 + 1, min(cw, rect.x1 - 6))
        let y0 = max(0, min(ch - 1, rect.y0 + 5))
        let y1 = max(y0 + 1, min(ch, rect.y1 - 5))
        var dark = 0
        var total = 0
        for y in y0..<y1 {
            let rowOff = y * cw
            for x in x0..<x1 {
                if img[rowOff + x] < 165 { dark += 1 }
                total += 1
            }
        }
        return total > 0 && Double(dark) / Double(total) >= 0.015
    }

    private static func extractRectCrop(_ img: [UInt8], cw: Int, ch: Int, rect: LayoutSpec.PixelRect) -> ImageCrop {
        let x0 = max(0, min(cw - 1, rect.x0))
        let x1 = max(x0 + 1, min(cw, rect.x1))
        let y0 = max(0, min(ch - 1, rect.y0))
        let y1 = max(y0 + 1, min(ch, rect.y1))
        let w = x1 - x0
        let h = y1 - y0
        var out = [UInt8](repeating: 242, count: w * h)
        for y in 0..<h {
            let srcStart = (y0 + y) * cw + x0
            let dstStart = y * w
            out[dstStart..<(dstStart + w)] = img[srcStart..<(srcStart + w)]
        }
        return ImageCrop(width: w, height: h, pixels: out)
    }

    private static func extractGridRowContextCrop(_ img: [UInt8], cw: Int, ch: Int, grid: LayoutSpec.GridSheet, pxPerMm: Double, row: Int) -> ImageCrop {
        let x0 = max(0, min(cw - 1, Int((grid.table.left_mm * pxPerMm).rounded())))
        let x1 = max(x0 + 1, min(cw, Int((grid.table.right_mm * pxPerMm).rounded())))
        let top = max(0, min(ch - 1, Int(grid.rowTopPx(rowIndex: max(0, row - 1), pxPerMm: pxPerMm).rounded())))
        let bottom = max(top + 1, min(ch, Int(grid.rowTopPx(rowIndex: min(grid.table.rows_per_page, row + 2), pxPerMm: pxPerMm).rounded())))
        return extractRectCrop(img, cw: cw, ch: ch, rect: LayoutSpec.PixelRect(x0: x0, y0: top, x1: x1, y1: bottom))
    }

    private static func centralMeanBrightness(_ frame: LumaFrame) -> Double {
        let x0 = Int(Double(frame.width) * 0.2)
        let x1 = Int(Double(frame.width) * 0.8)
        let y0 = Int(Double(frame.height) * 0.2)
        let y1 = Int(Double(frame.height) * 0.8)
        var sum: Int64 = 0
        var count: Int64 = 0
        for y in y0..<y1 {
            let row = y * frame.width
            for x in x0..<x1 {
                sum += Int64(frame.y[row + x])
                count += 1
            }
        }
        return count == 0 ? 0.0 : Double(sum) / Double(count)
    }

    private static func centralLaplacianVariance(_ frame: LumaFrame) -> Double {
        let x0 = Int(Double(frame.width) * 0.2)
        let y0 = Int(Double(frame.height) * 0.2)
        let cw = max(3, Int(Double(frame.width) * 0.6))
        let ch = max(3, Int(Double(frame.height) * 0.6))
        let s = 320.0 / Double(max(cw, ch))
        let sw = max(3, Int((Double(cw) * s).rounded()))
        let sh = max(3, Int((Double(ch) * s).rounded()))
        var buf = [Double](repeating: 0, count: sw * sh)
        for y in 0..<sh {
            let sy = min(frame.height - 1, y0 + Int(Double(y) / s))
            let sRow = sy * frame.width
            for x in 0..<sw {
                let sx = min(frame.width - 1, x0 + Int(Double(x) / s))
                buf[y * sw + x] = Double(frame.y[sRow + sx])
            }
        }
        var sum = 0.0
        var sumSq = 0.0
        var n = 0
        for y in 1..<(sh - 1) {
            for x in 1..<(sw - 1) {
                let idx = y * sw + x
                let lap = buf[idx - sw] + buf[idx + sw] + buf[idx - 1] + buf[idx + 1] - 4.0 * buf[idx]
                sum += lap
                sumSq += lap * lap
                n += 1
            }
        }
        if n == 0 { return 0.0 }
        let mean = sum / Double(n)
        return sumSq / Double(n) - mean * mean
    }

    private static func downsampleBilinear(_ src: LumaFrame, dw: Int, dh: Int) -> [Int] {
        var out = [Int](repeating: 0, count: dw * dh)
        let sxMax = Double(src.width - 1)
        let syMax = Double(src.height - 1)
        let xr = Double(src.width) / Double(dw)
        let yr = Double(src.height) / Double(dh)
        for y in 0..<dh {
            let sy = max(0.0, min(syMax, (Double(y) + 0.5) * yr - 0.5))
            let iy = Int(sy)
            let iy1 = min(src.height - 1, iy + 1)
            let fy = sy - Double(iy)
            for x in 0..<dw {
                let sx = max(0.0, min(sxMax, (Double(x) + 0.5) * xr - 0.5))
                let ix = Int(sx)
                let ix1 = min(src.width - 1, ix + 1)
                let fx = sx - Double(ix)
                let p00 = Double(src.sample(ix, iy))
                let p10 = Double(src.sample(ix1, iy))
                let p01 = Double(src.sample(ix, iy1))
                let p11 = Double(src.sample(ix1, iy1))
                let v = (p00 * (1.0 - fx) + p10 * fx) * (1.0 - fy) + (p01 * (1.0 - fx) + p11 * fx) * fy
                out[y * dw + x] = Int(v.rounded())
            }
        }
        return out
    }

    private static func adaptiveThreshold(_ gray: [Int], w: Int, h: Int) -> [Bool] {
        let stride = w + 1
        var integral = [Int64](repeating: 0, count: stride * (h + 1))
        for y in 0..<h {
            var rowSum: Int64 = 0
            for x in 0..<w {
                rowSum += Int64(gray[y * w + x])
                integral[(y + 1) * stride + (x + 1)] = integral[y * stride + (x + 1)] + rowSum
            }
        }
        let win = max(15, (w / 16) | 1)
        let half = win / 2
        var black = [Bool](repeating: false, count: w * h)
        for y in 0..<h {
            let y0 = max(0, y - half)
            let y1 = min(h - 1, y + half)
            for x in 0..<w {
                let x0 = max(0, x - half)
                let x1 = min(w - 1, x + half)
                let area = Int64((x1 - x0 + 1) * (y1 - y0 + 1))
                let sum = integral[(y1 + 1) * stride + (x1 + 1)] - integral[y0 * stride + (x1 + 1)]
                    - integral[(y1 + 1) * stride + x0] + integral[y0 * stride + x0]
                black[y * w + x] = Int64(gray[y * w + x]) * area * 100 < sum * 85
            }
        }
        return black
    }

    private static func findSquareBlobs(_ black: [Bool], w: Int, h: Int) -> [Blob] {
        var visited = [Bool](repeating: false, count: w * h)
        var blobs: [Blob] = []
        var stack = [Int]()
        stack.reserveCapacity(1024)
        for i in 0..<(w * h) {
            guard black[i], !visited[i] else { continue }
            stack.append(i)
            visited[i] = true
            var area = 0
            var sumX: Int64 = 0
            var sumY: Int64 = 0
            var minX = w; var maxX = 0; var minY = h; var maxY = 0
            while let idx = stack.popLast() {
                let x = idx % w
                let y = idx / w
                area += 1
                sumX += Int64(x)
                sumY += Int64(y)
                if x < minX { minX = x }; if x > maxX { maxX = x }
                if y < minY { minY = y }; if y > maxY { maxY = y }
                if x > 0 && black[idx - 1] && !visited[idx - 1] { visited[idx - 1] = true; stack.append(idx - 1) }
                if x + 1 < w && black[idx + 1] && !visited[idx + 1] { visited[idx + 1] = true; stack.append(idx + 1) }
                if y > 0 && black[idx - w] && !visited[idx - w] { visited[idx - w] = true; stack.append(idx - w) }
                if y + 1 < h && black[idx + w] && !visited[idx + w] { visited[idx + w] = true; stack.append(idx + w) }
            }
            guard (15...4000).contains(area) else { continue }
            let bw = Double(maxX - minX + 1)
            let bh = Double(maxY - minY + 1)
            let solidity = Double(area) / (bw * bh)
            let aspect = bw / bh
            if solidity >= 0.65 && (0.65...1.50).contains(aspect) {
                blobs.append(Blob(cx: Double(sumX) / Double(area), cy: Double(sumY) / Double(area), area: area, minX: minX, maxX: maxX, minY: minY, maxY: maxY))
            }
        }
        return Array(blobs.sorted { $0.area > $1.area }.prefix(24))
    }

    private static func findValidQuads(_ blobs: [Blob], dw: Int, dh: Int) -> [Quad] {
        var quads: [Quad] = []
        let minArea = 0.08 * Double(dw) * Double(dh)
        let n = blobs.count
        guard n >= 4 else { return [] }
        for a in 0..<n {
            for b in (a + 1)..<n {
                for c in (b + 1)..<n {
                    for d in (c + 1)..<n {
                        let pts = [blobs[a], blobs[b], blobs[c], blobs[d]].map { Point2D(x: $0.cx, y: $0.cy) }
                        let cx = pts.reduce(0.0) { $0 + $1.x } / 4.0
                        let cy = pts.reduce(0.0) { $0 + $1.y } / 4.0
                        let ordered = pts.sorted { atan2($0.y - cy, $0.x - cx) < atan2($1.y - cy, $1.x - cx) }
                        guard isConvex(ordered) else { continue }
                        let s0 = dist(ordered[0], ordered[1])
                        let s1 = dist(ordered[1], ordered[2])
                        let s2 = dist(ordered[2], ordered[3])
                        let s3 = dist(ordered[3], ordered[0])
                        let minSide = min(min(s0, s1), min(s2, s3))
                        guard minSide >= 0.15 * Double(min(dw, dh)) else { continue }
                        if max(s0, s2) / min(s0, s2) > 1.45 || max(s1, s3) / min(s1, s3) > 1.45 { continue }
                        let avgA = (s0 + s2) / 2.0
                        let avgB = (s1 + s3) / 2.0
                        let ratio = max(avgA, avgB) / min(avgA, avgB)
                        guard (1.15...1.75).contains(ratio) else { continue }
                        let diag1 = dist(ordered[0], ordered[2])
                        let diag2 = dist(ordered[1], ordered[3])
                        if max(diag1, diag2) / min(diag1, diag2) > 1.40 { continue }
                        let area = polygonArea(ordered)
                        if area >= minArea { quads.append(Quad(corners: ordered, area: area, cx: cx, cy: cy)) }
                    }
                }
            }
        }
        return quads.sorted { $0.area > $1.area }
    }

    private static func hasTwoDisjointQuads(_ quads: [Quad]) -> Bool {
        for i in 0..<quads.count {
            let a = quads[i]
            let aMinX = a.corners.map(\.x).min()!; let aMaxX = a.corners.map(\.x).max()!
            let aMinY = a.corners.map(\.y).min()!; let aMaxY = a.corners.map(\.y).max()!
            for j in (i + 1)..<quads.count {
                let b = quads[j]
                let bMinX = b.corners.map(\.x).min()!; let bMaxX = b.corners.map(\.x).max()!
                let bMinY = b.corners.map(\.y).min()!; let bMaxY = b.corners.map(\.y).max()!
                let overlaps = aMinX < bMaxX && aMaxX > bMinX && aMinY < bMaxY && aMaxY > bMinY
                if !overlaps { return true }
            }
        }
        return false
    }

    private static func isConvex(_ pts: [Point2D]) -> Bool {
        var sign = 0.0
        for i in 0..<4 {
            let p0 = pts[i]; let p1 = pts[(i + 1) % 4]; let p2 = pts[(i + 2) % 4]
            let cross = (p1.x - p0.x) * (p2.y - p1.y) - (p1.y - p0.y) * (p2.x - p1.x)
            if abs(cross) < 1e-6 { return false }
            if sign == 0.0 { sign = cross } else if sign * cross < 0 { return false }
        }
        return true
    }

    private static func pointInConvexQuad(_ px: Double, _ py: Double, _ pts: [Point2D]) -> Bool {
        var sign = 0.0
        for i in 0..<4 {
            let p0 = pts[i]; let p1 = pts[(i + 1) % 4]
            let cross = (p1.x - p0.x) * (py - p0.y) - (p1.y - p0.y) * (px - p0.x)
            if sign == 0.0 { sign = cross } else if sign * cross < 0 { return false }
        }
        return true
    }

    private static func polygonArea(_ pts: [Point2D]) -> Double {
        var sum = 0.0
        for i in 0..<4 {
            let a = pts[i]; let b = pts[(i + 1) % 4]
            sum += a.x * b.y - b.x * a.y
        }
        return abs(sum) * 0.5
    }

    private static func orientCorners(_ corners: [Point2D], qrCenter: Point2D, qrIsTopLeft: Bool) -> [Point2D] {
        let cx = corners.reduce(0.0) { $0 + $1.x } / 4.0
        let cy = corners.reduce(0.0) { $0 + $1.y } / 4.0
        let cw = corners.sorted { atan2($0.y - cy, $0.x - cx) < atan2($1.y - cy, $1.x - cx) }
        let nearestIdx = cw.indices.min { dist(cw[$0], qrCenter) < dist(cw[$1], qrCenter) } ?? 0
        let shift = qrIsTopLeft ? nearestIdx : (nearestIdx + 3) % 4
        return (0..<4).map { cw[(shift + $0) % 4] }
    }

    private static func solveHomography(src: [Point2D], dst: [Point2D]) -> [Double]? {
        var a = Array(repeating: Array(repeating: 0.0, count: 9), count: 8)
        for i in 0..<4 {
            let sx = src[i].x; let sy = src[i].y
            let dx = dst[i].x; let dy = dst[i].y
            a[2 * i] = [sx, sy, 1, 0, 0, 0, -dx * sx, -dx * sy, dx]
            a[2 * i + 1] = [0, 0, 0, sx, sy, 1, -dy * sx, -dy * sy, dy]
        }
        for col in 0..<8 {
            var pivot = col
            for r in (col + 1)..<8 where abs(a[r][col]) > abs(a[pivot][col]) { pivot = r }
            if abs(a[pivot][col]) < 1e-12 { return nil }
            a.swapAt(col, pivot)
            let div = a[col][col]
            for j in col...8 { a[col][j] /= div }
            for r in 0..<8 where r != col {
                let f = a[r][col]
                for j in col...8 { a[r][j] -= f * a[col][j] }
            }
        }
        return (0..<8).map { a[$0][8] } + [1.0]
    }

    private static func warpBilinear(_ src: LumaFrame, cw: Int, ch: Int, hInv: [Double]) -> [UInt8] {
        var out = [UInt8](repeating: 242, count: cw * ch)
        let w = src.width
        let h = src.height
        for y in 0..<ch {
            let dy = Double(y)
            for x in 0..<cw {
                let dx = Double(x)
                let denom = hInv[6] * dx + hInv[7] * dy + hInv[8]
                let sx = (hInv[0] * dx + hInv[1] * dy + hInv[2]) / denom
                let sy = (hInv[3] * dx + hInv[4] * dy + hInv[5]) / denom
                if sx >= 0.0 && sx < Double(w - 1) && sy >= 0.0 && sy < Double(h - 1) {
                    let ix = Int(sx); let iy = Int(sy)
                    let fx = sx - Double(ix); let fy = sy - Double(iy)
                    let p00 = Double(src.y[iy * w + ix])
                    let p10 = Double(src.y[iy * w + ix + 1])
                    let p01 = Double(src.y[(iy + 1) * w + ix])
                    let p11 = Double(src.y[(iy + 1) * w + ix + 1])
                    let v = (p00 * (1.0 - fx) + p10 * fx) * (1.0 - fy) + (p01 * (1.0 - fx) + p11 * fx) * fy
                    out[y * cw + x] = UInt8(max(0, min(255, Int(v.rounded()))))
                }
            }
        }
        return out
    }

    private static func isRowFolded(
        _ img: [UInt8], cw: Int, ch: Int, spec: LayoutSpec, row: Int, dayCount: Int, r: Double, rowTop: Double, rowH: Double
    ) -> Bool {
        let bottomY = min(ch - 1, Int((rowTop + rowH).rounded()))
        let xStart = max(0, min(cw - 1, Int((spec.attendance.table.left_mm * spec.canonical_px_per_mm + 4.0).rounded())))
        let xEnd = max(0, min(cw - 1, Int((spec.attendance.table.day_area_right_mm * spec.canonical_px_per_mm - 4.0).rounded())))
        var darkBorder = 0
        var totalBorder = 0
        var x = xStart
        while x < xEnd {
            var localMin = 255
            for dy in -2...2 {
                let py = max(0, min(ch - 1, bottomY + dy))
                let v = Int(img[py * cw + x])
                if v < localMin { localMin = v }
            }
            if localMin < 180 { darkBorder += 1 }
            totalBorder += 1
            x += 4
        }
        if totalBorder > 0 && Double(darkBorder) / Double(totalBorder) < 0.50 { return true }

        var ringDark = 0
        var ringTotal = 0
        for d in 0..<dayCount {
            let pt = spec.circleCenterPx(dayIndex: d, subIndex: 0, rowIndex: row, dayCount: dayCount)
            for k in 0..<12 {
                let ang = Double(k) * (2.0 * Double.pi / 12.0)
                let rx = max(1, min(cw - 2, Int((pt.x + r * cos(ang)).rounded())))
                let ry = max(1, min(ch - 2, Int((pt.y + r * sin(ang)).rounded())))
                var minV = 255
                for oy in -1...1 {
                    for ox in -1...1 {
                        let v = Int(img[(ry + oy) * cw + (rx + ox)])
                        if v < minV { minV = v }
                    }
                }
                if minV < 180 { ringDark += 1 }
                ringTotal += 1
            }
        }
        return ringTotal > 0 && Double(ringDark) / Double(ringTotal) < 0.35
    }

    private static func localBackground(_ img: [UInt8], cw: Int, ch: Int, cx: Double, cy: Double, r: Double) -> Double {
        let rMin = 1.25 * r
        let rMax = 1.60 * r
        let x0 = max(0, Int(floor(cx - rMax)))
        let x1 = min(cw - 1, Int(ceil(cx + rMax)))
        let y0 = max(0, Int(floor(cy - rMax)))
        let y1 = min(ch - 1, Int(ceil(cy + rMax)))
        var hist = [Int](repeating: 0, count: 256)
        var count = 0
        for y in y0...y1 {
            let dy = Double(y) - cy
            for x in x0...x1 {
                let d = hypot(Double(x) - cx, dy)
                if d >= rMin && d <= rMax {
                    hist[Int(img[y * cw + x])] += 1
                    count += 1
                }
            }
        }
        if count == 0 { return 242.0 }
        let target = (count * 8) / 10
        var acc = 0
        for v in 0...255 {
            acc += hist[v]
            if acc >= target { return Double(v) }
        }
        return 242.0
    }

    private static func classifyCircle(_ img: [UInt8], cw: Int, ch: Int, cx: Double, cy: Double, r: Double) -> CircleState {
        let bg = localBackground(img, cw: cw, ch: ch, cx: cx, cy: cy, r: r)
        let thresh = bg - max(28.0, 0.18 * bg)
        let rIn = 0.72 * r
        let x0 = max(0, Int(floor(cx - rIn)))
        let x1 = min(cw - 1, Int(ceil(cx + rIn)))
        let y0 = max(0, Int(floor(cy - rIn)))
        let y1 = min(ch - 1, Int(ceil(cy + rIn)))
        var dark = 0
        var total = 0
        for y in y0...y1 {
            let dy = Double(y) - cy
            for x in x0...x1 where hypot(Double(x) - cx, dy) <= rIn {
                if Double(img[y * cw + x]) < thresh { dark += 1 }
                total += 1
            }
        }
        if total == 0 { return .empty }
        let fill = Double(dark) / Double(total)
        if fill < 0.06 { return .empty }
        if fill >= 0.18 { return .marked }
        return .faint
    }

    private static func isUnderlined(_ img: [UInt8], cw: Int, ch: Int, cx: Double, cy: Double, r: Double, rowBottom: Double) -> Bool {
        let bg = localBackground(img, cw: cw, ch: ch, cx: cx, cy: cy, r: r)
        let thresh = bg - max(28.0, 0.18 * bg)
        let y0 = max(0, Int((cy + 1.05 * r).rounded()))
        let y1 = min(ch - 1, min(Int((cy + 1.55 * r).rounded()), Int(rowBottom - 2.0)))
        let x0 = max(0, Int((cx - 0.80 * r).rounded()))
        let x1 = min(cw - 1, Int((cx + 0.80 * r).rounded()))
        guard y1 >= y0, x1 >= x0 else { return false }
        var bestRun = 0
        var run = 0
        for x in x0...x1 {
            var hasDark = false
            for y in y0...y1 where Double(img[y * cw + x]) < thresh {
                hasDark = true
                break
            }
            if hasDark {
                run += 1
                if run > bestRun { bestRun = run }
            } else {
                run = 0
            }
        }
        return Double(bestRun) >= 0.65 * (2.0 * r)
    }

    private static func extractCrop(_ img: [UInt8], cw: Int, ch: Int, cx: Double, cy: Double, w: Int, h: Int) -> ImageCrop {
        var out = [UInt8](repeating: 242, count: w * h)
        let ox = Int((cx - Double(w) / 2.0).rounded())
        let oy = Int((cy - Double(h) / 2.0).rounded())
        for y in 0..<h {
            let sy = max(0, min(ch - 1, oy + y))
            for x in 0..<w {
                let sx = max(0, min(cw - 1, ox + x))
                out[y * w + x] = img[sy * cw + sx]
            }
        }
        return ImageCrop(width: w, height: h, pixels: out)
    }

    private static func extractRowContextCrop(_ img: [UInt8], cw: Int, ch: Int, spec: LayoutSpec, row: Int) -> ImageCrop {
        let x0 = max(0, min(cw - 1, Int((spec.attendance.table.left_mm * spec.canonical_px_per_mm).rounded())))
        let x1 = max(x0 + 1, min(cw, Int((spec.attendance.table.day_area_right_mm * spec.canonical_px_per_mm).rounded())))
        let top = max(0, min(ch - 1, Int(spec.rowTopPx(rowIndex: max(0, row - 1)).rounded())))
        let bottom = max(top + 1, min(ch, Int(spec.rowTopPx(rowIndex: min(spec.attendance.table.rows_per_page, row + 2)).rounded())))
        let w = x1 - x0
        let h = bottom - top
        var out = [UInt8](repeating: 242, count: w * h)
        for y in 0..<h {
            let srcStart = (top + y) * cw + x0
            let dstStart = y * w
            out[dstStart..<(dstStart + w)] = img[srcStart..<(srcStart + w)]
        }
        return ImageCrop(width: w, height: h, pixels: out)
    }

    private static func dist(_ a: Point2D, _ b: Point2D) -> Double {
        hypot(a.x - b.x, a.y - b.y)
    }
}
