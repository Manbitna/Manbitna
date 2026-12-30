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

/** Parsed geometry from bundled `layout_v1.json` (060 R3). */
class LayoutSpec(
    val version: Int,
    val pxPerMm: Double,
    val qrCornerRtl: String,
    val cornerMarks: CornerMarkSpec,
    val attendance: AttendanceLayout,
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
        fun fromJson(raw: String): LayoutSpec {
            val root = JSONObject(raw)
            val cm = root.getJSONObject("corner_marks")
            val att = root.getJSONObject("sheets").getJSONObject("attendance")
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
            )
        }

        fun fromAssets(context: Context): LayoutSpec =
            context.assets.open("layout_v1.json").bufferedReader(Charsets.UTF_8).use { fromJson(it.readText()) }
    }
}
