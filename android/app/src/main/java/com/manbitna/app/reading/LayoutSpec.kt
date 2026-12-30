package com.manbitna.app.reading

import android.content.Context
import org.json.JSONObject

data class CornerMarkSpec(val sizeMm: Double, val insetMm: Double, val centerFromEdgeMm: Double)

data class AttendanceTableSpec(
    val topMm: Double,
    val rightMm: Double,
    val leftMm: Double,
    val widthMm: Double,
    val headerHeightMm: Double,
    val rowHeightMm: Double,
    val rowsPerPage: Int,
    val takenRowHeightMm: Double,
    val dayAreaWidthMm: Double,
    val dayAreaRightMm: Double,
    val subcolumnsRtl: List<String>,
    val circleDiameterMm: Double,
)

data class AttendanceLayout(
    val pageWidthMm: Double,
    val pageHeightMm: Double,
    val canonicalWidthPx: Int,
    val canonicalHeightPx: Int,
    val table: AttendanceTableSpec,
)

data class ColumnSpec(val key: String, val kind: String, val group: String?, val widthMm: Double)

data class PixelRect(val x0: Int, val y0: Int, val x1: Int, val y1: Int)

data class HandwritingBoxSpec(
    val key: String,
    val leftMm: Double,
    val topMm: Double,
    val widthMm: Double,
    val heightMm: Double,
) {
    fun rectPx(pxPerMm: Double): PixelRect = PixelRect(
        (leftMm * pxPerMm).toInt(),
        (topMm * pxPerMm).toInt(),
        ((leftMm + widthMm) * pxPerMm).toInt(),
        ((topMm + heightMm) * pxPerMm).toInt(),
    )
}

/** Parsed geometry for a fixed-column sheet (`recitation`, `start`, `exercises`, `term`, `availability`). */
data class GridLayout(
    val pageWidthMm: Double,
    val pageHeightMm: Double,
    val canonicalWidthPx: Int,
    val canonicalHeightPx: Int,
    val topMm: Double,
    val rightMm: Double,
    val leftMm: Double,
    val widthMm: Double,
    val headerHeightMm: Double,
    val rowHeightMm: Double,
    val rowsPerPage: Int,
    val circleDiameterMm: Double,
    val columnsRtl: List<ColumnSpec>,
    val bottomHandwritingBox: HandwritingBoxSpec? = null,
) {
    fun columnSpanPx(colIndex: Int, pxPerMm: Double): Pair<Double, Double> {
        var right = rightMm
        for (i in 0 until colIndex) right -= columnsRtl[i].widthMm
        val left = right - columnsRtl[colIndex].widthMm
        return (left * pxPerMm) to (right * pxPerMm)
    }

    fun cellCenterPx(colIndex: Int, rowIndex: Int, pxPerMm: Double): Point2D {
        val (l, r) = columnSpanPx(colIndex, pxPerMm)
        val cyMm = topMm + headerHeightMm + (rowIndex + 0.5) * rowHeightMm
        return Point2D((l + r) * 0.5, cyMm * pxPerMm)
    }

    fun cellRectPx(colIndex: Int, rowIndex: Int, pxPerMm: Double): PixelRect {
        val (l, r) = columnSpanPx(colIndex, pxPerMm)
        val y0 = (topMm + headerHeightMm + rowIndex * rowHeightMm) * pxPerMm
        val y1 = y0 + rowHeightMm * pxPerMm
        return PixelRect(l.toInt(), y0.toInt(), r.toInt(), y1.toInt())
    }

    fun rowTopPx(rowIndex: Int, pxPerMm: Double): Double = (topMm + headerHeightMm + rowIndex * rowHeightMm) * pxPerMm
    fun rowHeightPx(pxPerMm: Double): Double = rowHeightMm * pxPerMm
    fun circleRadiusPx(pxPerMm: Double): Double = (circleDiameterMm / 2.0) * pxPerMm

    fun canonicalCornerCenters(cornerMarks: CornerMarkSpec, pxPerMm: Double): List<Point2D> {
        val c = cornerMarks.centerFromEdgeMm * pxPerMm
        val w = canonicalWidthPx.toDouble()
        val h = canonicalHeightPx.toDouble()
        return listOf(Point2D(c, c), Point2D(w - c, c), Point2D(w - c, h - c), Point2D(c, h - c))
    }
}

/** Parsed geometry from bundled `layout_v1.json` (060 R3). */
class LayoutSpec(
    val version: Int,
    val pxPerMm: Double,
    val qrCornerRtl: String,
    val cornerMarks: CornerMarkSpec,
    val attendance: AttendanceLayout,
    val recitation: GridLayout,
    val start: GridLayout,
    val exercises: GridLayout,
    val term: GridLayout,
    val availability: GridLayout,
) {
    fun circleCenterPx(dayIndex: Int, subIndex: Int, rowIndex: Int, dayCount: Int): Point2D {
        val t = attendance.table
        val dayW = t.dayAreaWidthMm / dayCount
        val subW = dayW / 3.0
        val cxMm = t.dayAreaRightMm - dayIndex * dayW - (subIndex + 0.5) * subW
        val cyMm = t.topMm + t.headerHeightMm + (rowIndex + 0.5) * t.rowHeightMm
        return Point2D(cxMm * pxPerMm, cyMm * pxPerMm)
    }

    fun takenCenterPx(dayIndex: Int, dayCount: Int): Point2D {
        val t = attendance.table
        val dayW = t.dayAreaWidthMm / dayCount
        val cxMm = t.dayAreaRightMm - (dayIndex + 0.5) * dayW
        val cyMm = t.topMm + t.headerHeightMm + (t.rowsPerPage + 0.5) * t.rowHeightMm
        return Point2D(cxMm * pxPerMm, cyMm * pxPerMm)
    }

    fun rowTopPx(rowIndex: Int): Double = (attendance.table.topMm + attendance.table.headerHeightMm + rowIndex * attendance.table.rowHeightMm) * pxPerMm
    fun rowHeightPx(): Double = attendance.table.rowHeightMm * pxPerMm
    fun circleRadiusPx(): Double = (attendance.table.circleDiameterMm / 2.0) * pxPerMm

    fun canonicalCornerCenters(): List<Point2D> {
        val c = cornerMarks.centerFromEdgeMm * pxPerMm
        val w = attendance.canonicalWidthPx.toDouble()
        val h = attendance.canonicalHeightPx.toDouble()
        return listOf(Point2D(c, c), Point2D(w - c, c), Point2D(w - c, h - c), Point2D(c, h - c))
    }

    companion object {
        private fun parseGrid(obj: JSONObject): GridLayout {
            val t = obj.getJSONObject("table")
            val cols = t.getJSONArray("columns_rtl")
            val list = (0 until cols.length()).map { i ->
                val c = cols.getJSONObject(i)
                ColumnSpec(
                    key = c.getString("key"),
                    kind = c.getString("kind"),
                    group = if (c.has("group") && !c.isNull("group")) c.getString("group") else null,
                    widthMm = c.getDouble("width_mm"),
                )
            }
            val bhb = t.optJSONObject("bottom_handwriting_box")?.let {
                HandwritingBoxSpec(
                    key = it.getString("key"),
                    leftMm = it.getDouble("left_mm"),
                    topMm = it.getDouble("top_mm"),
                    widthMm = it.getDouble("width_mm"),
                    heightMm = it.getDouble("height_mm"),
                )
            }
            return GridLayout(
                pageWidthMm = obj.getDouble("page_width_mm"),
                pageHeightMm = obj.getDouble("page_height_mm"),
                canonicalWidthPx = obj.getInt("canonical_width_px"),
                canonicalHeightPx = obj.getInt("canonical_height_px"),
                topMm = t.getDouble("top_mm"),
                rightMm = t.getDouble("right_mm"),
                leftMm = t.getDouble("left_mm"),
                widthMm = t.getDouble("width_mm"),
                headerHeightMm = t.getDouble("header_height_mm"),
                rowHeightMm = t.getDouble("row_height_mm"),
                rowsPerPage = t.getInt("rows_per_page"),
                circleDiameterMm = t.getDouble("circle_diameter_mm"),
                columnsRtl = list,
                bottomHandwritingBox = bhb,
            )
        }

        fun fromJson(raw: String): LayoutSpec {
            val root = JSONObject(raw)
            val cm = root.getJSONObject("corner_marks")
            val sheets = root.getJSONObject("sheets")
            val att = sheets.getJSONObject("attendance")
            val t = att.getJSONObject("table")
            val subs = t.getJSONArray("subcolumns_rtl")
            return LayoutSpec(
                version = root.getInt("version"),
                pxPerMm = root.getDouble("canonical_px_per_mm"),
                qrCornerRtl = root.getString("qr_corner_rtl"),
                cornerMarks = CornerMarkSpec(cm.getDouble("size_mm"), cm.getDouble("inset_mm"), cm.getDouble("center_from_edge_mm")),
                attendance = AttendanceLayout(
                    pageWidthMm = att.getDouble("page_width_mm"),
                    pageHeightMm = att.getDouble("page_height_mm"),
                    canonicalWidthPx = att.getInt("canonical_width_px"),
                    canonicalHeightPx = att.getInt("canonical_height_px"),
                    table = AttendanceTableSpec(
                        topMm = t.getDouble("top_mm"),
                        rightMm = t.getDouble("right_mm"),
                        leftMm = t.getDouble("left_mm"),
                        widthMm = t.getDouble("width_mm"),
                        headerHeightMm = t.getDouble("header_height_mm"),
                        rowHeightMm = t.getDouble("row_height_mm"),
                        rowsPerPage = t.getInt("rows_per_page"),
                        takenRowHeightMm = t.getDouble("taken_row_height_mm"),
                        dayAreaWidthMm = t.getDouble("day_area_width_mm"),
                        dayAreaRightMm = t.getDouble("day_area_right_mm"),
                        subcolumnsRtl = (0 until subs.length()).map(subs::getString),
                        circleDiameterMm = t.getDouble("circle_diameter_mm"),
                    ),
                ),
                recitation = parseGrid(sheets.getJSONObject("recitation")),
                start = parseGrid(sheets.getJSONObject("start")),
                exercises = parseGrid(sheets.getJSONObject("exercises")),
                term = parseGrid(sheets.getJSONObject("term")),
                availability = parseGrid(sheets.getJSONObject("availability")),
            )
        }

        fun fromAssets(context: Context): LayoutSpec =
            context.assets.open("layout_v1.json").bufferedReader(Charsets.UTF_8).use { fromJson(it.readText()) }
    }
}
