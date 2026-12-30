import Foundation

/// Parsed geometry from bundled `layout_v1.json` (060 R3).
struct LayoutSpec: Decodable, Sendable {
    struct CornerMarks: Decodable, Sendable {
        let size_mm: Double
        let inset_mm: Double
        let center_from_edge_mm: Double
    }

    struct AttendanceTable: Decodable, Sendable {
        let top_mm: Double
        let right_mm: Double
        let left_mm: Double
        let width_mm: Double
        let header_height_mm: Double
        let row_height_mm: Double
        let rows_per_page: Int
        let taken_row_height_mm: Double
        let day_area_width_mm: Double
        let day_area_right_mm: Double
        let subcolumns_rtl: [String]
        let circle_diameter_mm: Double
    }

    struct AttendanceSheet: Decodable, Sendable {
        let page_width_mm: Double
        let page_height_mm: Double
        let canonical_width_px: Int
        let canonical_height_px: Int
        let table: AttendanceTable
    }

    struct ColumnSpec: Decodable, Sendable {
        let key: String
        let kind: String
        let group: String?
        let width_mm: Double
    }

    struct PixelRect: Equatable, Sendable {
        let x0: Int
        let y0: Int
        let x1: Int
        let y1: Int
    }

    struct HandwritingBoxSpec: Decodable, Sendable {
        let key: String
        let left_mm: Double
        let top_mm: Double
        let width_mm: Double
        let height_mm: Double

        func rectPx(pxPerMm: Double) -> PixelRect {
            PixelRect(
                x0: Int(left_mm * pxPerMm),
                y0: Int(top_mm * pxPerMm),
                x1: Int((left_mm + width_mm) * pxPerMm),
                y1: Int((top_mm + height_mm) * pxPerMm)
            )
        }
    }

    struct GridTable: Decodable, Sendable {
        let top_mm: Double
        let right_mm: Double
        let left_mm: Double
        let width_mm: Double
        let header_height_mm: Double
        let row_height_mm: Double
        let rows_per_page: Int
        let circle_diameter_mm: Double
        let columns_rtl: [ColumnSpec]
        let bottom_handwriting_box: HandwritingBoxSpec?
    }

    struct GridSheet: Decodable, Sendable {
        let page_width_mm: Double
        let page_height_mm: Double
        let canonical_width_px: Int
        let canonical_height_px: Int
        let table: GridTable

        func columnSpanPx(colIndex: Int, pxPerMm: Double) -> (Double, Double) {
            var right = table.right_mm
            for i in 0..<colIndex { right -= table.columns_rtl[i].width_mm }
            let left = right - table.columns_rtl[colIndex].width_mm
            return (left * pxPerMm, right * pxPerMm)
        }

        func cellCenterPx(colIndex: Int, rowIndex: Int, pxPerMm: Double) -> Point2D {
            let (l, r) = columnSpanPx(colIndex: colIndex, pxPerMm: pxPerMm)
            let cyMm = table.top_mm + table.header_height_mm + (Double(rowIndex) + 0.5) * table.row_height_mm
            return Point2D(x: (l + r) * 0.5, y: cyMm * pxPerMm)
        }

        func cellRectPx(colIndex: Int, rowIndex: Int, pxPerMm: Double) -> PixelRect {
            let (l, r) = columnSpanPx(colIndex: colIndex, pxPerMm: pxPerMm)
            let y0 = (table.top_mm + table.header_height_mm + Double(rowIndex) * table.row_height_mm) * pxPerMm
            let y1 = y0 + table.row_height_mm * pxPerMm
            return PixelRect(x0: Int(l), y0: Int(y0), x1: Int(r), y1: Int(y1))
        }

        func rowTopPx(rowIndex: Int, pxPerMm: Double) -> Double {
            (table.top_mm + table.header_height_mm + Double(rowIndex) * table.row_height_mm) * pxPerMm
        }

        func rowHeightPx(pxPerMm: Double) -> Double { table.row_height_mm * pxPerMm }
        func circleRadiusPx(pxPerMm: Double) -> Double { (table.circle_diameter_mm / 2.0) * pxPerMm }

        func canonicalCornerCenters(cornerMarks: CornerMarks, pxPerMm: Double) -> [Point2D] {
            let c = cornerMarks.center_from_edge_mm * pxPerMm
            let w = Double(canonical_width_px)
            let h = Double(canonical_height_px)
            return [Point2D(x: c, y: c), Point2D(x: w - c, y: c), Point2D(x: w - c, y: h - c), Point2D(x: c, y: h - c)]
        }
    }

    struct Sheets: Decodable, Sendable {
        let attendance: AttendanceSheet
        let recitation: GridSheet
        let start: GridSheet
        let exercises: GridSheet
        let term: GridSheet
        let availability: GridSheet
    }

    let version: Int
    let canonical_px_per_mm: Double
    let qr_corner_rtl: String
    let corner_marks: CornerMarks
    let sheets: Sheets

    var attendance: AttendanceSheet { sheets.attendance }
    var recitation: GridSheet { sheets.recitation }
    var start: GridSheet { sheets.start }
    var exercises: GridSheet { sheets.exercises }
    var term: GridSheet { sheets.term }
    var availability: GridSheet { sheets.availability }

    func circleCenterPx(dayIndex: Int, subIndex: Int, rowIndex: Int, dayCount: Int) -> Point2D {
        let t = attendance.table
        let dayW = t.day_area_width_mm / Double(dayCount)
        let subW = dayW / 3.0
        let cxMm = t.day_area_right_mm - Double(dayIndex) * dayW - (Double(subIndex) + 0.5) * subW
        let cyMm = t.top_mm + t.header_height_mm + (Double(rowIndex) + 0.5) * t.row_height_mm
        return Point2D(x: cxMm * canonical_px_per_mm, y: cyMm * canonical_px_per_mm)
    }

    func takenCenterPx(dayIndex: Int, dayCount: Int) -> Point2D {
        let t = attendance.table
        let dayW = t.day_area_width_mm / Double(dayCount)
        let cxMm = t.day_area_right_mm - (Double(dayIndex) + 0.5) * dayW
        let cyMm = t.top_mm + t.header_height_mm + (Double(t.rows_per_page) + 0.5) * t.row_height_mm
        return Point2D(x: cxMm * canonical_px_per_mm, y: cyMm * canonical_px_per_mm)
    }

    func rowTopPx(rowIndex: Int) -> Double {
        let t = attendance.table
        return (t.top_mm + t.header_height_mm + Double(rowIndex) * t.row_height_mm) * canonical_px_per_mm
    }

    func rowHeightPx() -> Double { attendance.table.row_height_mm * canonical_px_per_mm }
    func circleRadiusPx() -> Double { (attendance.table.circle_diameter_mm / 2.0) * canonical_px_per_mm }

    func canonicalCornerCenters() -> [Point2D] {
        let c = corner_marks.center_from_edge_mm * canonical_px_per_mm
        let w = Double(attendance.canonical_width_px)
        let h = Double(attendance.canonical_height_px)
        return [Point2D(x: c, y: c), Point2D(x: w - c, y: c), Point2D(x: w - c, y: h - c), Point2D(x: c, y: h - c)]
    }

    static func fromData(_ data: Data) throws -> LayoutSpec {
        try JSONDecoder().decode(LayoutSpec.self, from: data)
    }

    static func loadBundled() -> LayoutSpec? {
        guard let url = Bundle.main.url(forResource: "layout_v1", withExtension: "json"),
              let data = try? Data(contentsOf: url)
        else { return nil }
        return try? fromData(data)
    }
}
