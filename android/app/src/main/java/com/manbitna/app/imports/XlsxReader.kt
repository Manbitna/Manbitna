package com.manbitna.app.imports

import org.xmlpull.v1.XmlPullParser
import org.xmlpull.v1.XmlPullParserFactory
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.time.LocalDate
import java.util.zip.ZipInputStream
import kotlin.math.floor

/**
 * First-sheet XLSX reader built on `java.util.zip` and `XmlPullParser` (002 T086, research R10).
 * Zero external spreadsheet library dependencies; exact parity with `static/js/import.js`.
 */
object XlsxReader {
    private val stripLiteralDateFormat = Regex("\"[^\"]*\"|\\[[^\\]]*\\]|\\\\.")
    private val dateTokenRegex = Regex("[dmy]", RegexOption.IGNORE_CASE)
    private val excelEpoch: LocalDate = LocalDate.of(1899, 12, 30)

    fun read(bytes: ByteArray): ParsedSpreadsheet {
        val entries = unzip(bytes)
        val workbookBytes = entries["xl/workbook.xml"] ?: throw IllegalArgumentException("missing workbook.xml")
        val relsBytes = entries["xl/_rels/workbook.xml.rels"] ?: throw IllegalArgumentException("missing workbook.xml.rels")

        val firstRelId = parseFirstSheetRelId(workbookBytes) ?: throw IllegalArgumentException("no sheet")
        val target = parseRelationshipTarget(relsBytes, firstRelId)
            ?.removePrefix("/")
            ?: throw IllegalArgumentException("missing sheet relationship")
        val sheetPath = if (target.startsWith("xl/")) target else "xl/$target"
        val sheetBytes = entries[sheetPath] ?: throw IllegalArgumentException("missing sheet $sheetPath")

        val sharedStrings = entries["xl/sharedStrings.xml"]?.let(::parseSharedStrings).orEmpty()
        val dateXfs = entries["xl/styles.xml"]?.let(::parseDateCellXfs).orEmpty()

        val grid = parseSheet(sheetBytes, sharedStrings, dateXfs)
            .filter { r -> r.cells.any { it.trim().isNotEmpty() } }
        if (grid.isEmpty()) throw IllegalArgumentException("empty")

        return ParsedSpreadsheet(
            format = "xlsx",
            header = grid.first().cells.map { it.trim() },
            rows = grid.drop(1).map { r -> RawGridRow(r.rowNo, r.cells.map { it.trim() }) },
        )
    }

    private fun unzip(bytes: ByteArray): Map<String, ByteArray> {
        val out = linkedMapOf<String, ByteArray>()
        ZipInputStream(ByteArrayInputStream(bytes)).use { zis ->
            var entry = zis.nextEntry
            while (entry != null) {
                if (!entry.isDirectory) {
                    val buf = ByteArrayOutputStream()
                    zis.copyTo(buf)
                    out[entry.name] = buf.toByteArray()
                }
                zis.closeEntry()
                entry = zis.nextEntry
            }
        }
        if (out.isEmpty()) throw IllegalArgumentException("invalid zip")
        return out
    }

    private fun newParser(bytes: ByteArray): XmlPullParser {
        val factory = XmlPullParserFactory.newInstance().apply { isNamespaceAware = true }
        return factory.newPullParser().apply {
            setInput(ByteArrayInputStream(bytes), "UTF-8")
        }
    }

    private fun attr(parser: XmlPullParser, localName: String): String? {
        for (i in 0 until parser.attributeCount) {
            if (parser.getAttributeName(i) == localName) return parser.getAttributeValue(i)
        }
        return null
    }

    private fun parseFirstSheetRelId(bytes: ByteArray): String? {
        val parser = newParser(bytes)
        var event = parser.eventType
        while (event != XmlPullParser.END_DOCUMENT) {
            if (event == XmlPullParser.START_TAG && parser.name == "sheet") {
                return attr(parser, "id") ?: attr(parser, "r:id")
            }
            event = parser.next()
        }
        return null
    }

    private fun parseRelationshipTarget(bytes: ByteArray, relId: String): String? {
        val parser = newParser(bytes)
        var event = parser.eventType
        while (event != XmlPullParser.END_DOCUMENT) {
            if (event == XmlPullParser.START_TAG && parser.name == "Relationship") {
                if (attr(parser, "Id") == relId) return attr(parser, "Target")
            }
            event = parser.next()
        }
        return null
    }

    private fun parseSharedStrings(bytes: ByteArray): List<String> {
        val parser = newParser(bytes)
        val strings = mutableListOf<String>()
        var inSi = false
        var inRPh = false
        var inText = false
        val current = StringBuilder()

        var event = parser.eventType
        while (event != XmlPullParser.END_DOCUMENT) {
            when (event) {
                XmlPullParser.START_TAG -> when (parser.name) {
                    "si" -> {
                        inSi = true
                        current.setLength(0)
                    }
                    "rPh" -> inRPh = true
                    "t" -> if (inSi && !inRPh) inText = true
                }
                XmlPullParser.TEXT -> if (inText) current.append(parser.text)
                XmlPullParser.END_TAG -> when (parser.name) {
                    "t" -> inText = false
                    "rPh" -> inRPh = false
                    "si" -> {
                        strings.add(current.toString())
                        inSi = false
                    }
                }
            }
            event = parser.next()
        }
        return strings
    }

    private fun parseDateCellXfs(bytes: ByteArray): List<Boolean> {
        val parser = newParser(bytes)
        val customFormats = mutableMapOf<Int, String>()
        val xfNumFmtIds = mutableListOf<Int>()
        var inCellXfs = false

        var event = parser.eventType
        while (event != XmlPullParser.END_DOCUMENT) {
            when (event) {
                XmlPullParser.START_TAG -> when (parser.name) {
                    "numFmt" -> {
                        val id = attr(parser, "numFmtId")?.toIntOrNull()
                        val code = attr(parser, "formatCode")
                        if (id != null && code != null) customFormats[id] = code
                    }
                    "cellXfs" -> inCellXfs = true
                    "xf" -> if (inCellXfs) {
                        xfNumFmtIds.add(attr(parser, "numFmtId")?.toIntOrNull() ?: 0)
                    }
                }
                XmlPullParser.END_TAG -> if (parser.name == "cellXfs") inCellXfs = false
            }
            event = parser.next()
        }

        return xfNumFmtIds.map { id ->
            (id in 14..22) ||
                (id in 45..47) ||
                customFormats[id]?.let { fmt ->
                    dateTokenRegex.containsMatchIn(stripLiteralDateFormat.replace(fmt, ""))
                } == true
        }
    }

    private fun colIndex(cellRef: String): Int {
        var col = 0
        for (ch in cellRef) {
            if (ch in 'A'..'Z') col = col * 26 + (ch.code - 'A'.code + 1)
            else if (ch in 'a'..'z') col = col * 26 + (ch.code - 'a'.code + 1)
            else break
        }
        return (col - 1).coerceAtLeast(0)
    }

    private fun parseSheet(
        bytes: ByteArray,
        sharedStrings: List<String>,
        dateXfs: List<Boolean>,
    ): List<RawGridRow> {
        val parser = newParser(bytes)
        val rows = mutableListOf<RawGridRow>()
        var rowIndex = 0
        var rowNumber = 0
        val currentRow = mutableListOf<String>()

        var inCell = false
        var cellCol = 0
        var cellType: String? = null
        var cellStyle = 0
        var inVal = false
        var inInlineStr = false
        var inInlineText = false
        var inRPh = false
        val valueBuf = StringBuilder()

        var event = parser.eventType
        while (event != XmlPullParser.END_DOCUMENT) {
            when (event) {
                XmlPullParser.START_TAG -> when (parser.name) {
                    "row" -> {
                        rowIndex++
                        rowNumber = attr(parser, "r")?.toIntOrNull() ?: rowIndex
                        currentRow.clear()
                    }
                    "c" -> {
                        inCell = true
                        cellCol = attr(parser, "r")?.let(::colIndex) ?: currentRow.size
                        cellType = attr(parser, "t")
                        cellStyle = attr(parser, "s")?.toIntOrNull() ?: 0
                        valueBuf.setLength(0)
                    }
                    "v" -> if (inCell) inVal = true
                    "is" -> if (inCell) inInlineStr = true
                    "rPh" -> if (inInlineStr) inRPh = true
                    "t" -> if (inInlineStr && !inRPh) inInlineText = true
                }
                XmlPullParser.TEXT -> {
                    if (inVal || inInlineText) valueBuf.append(parser.text)
                }
                XmlPullParser.END_TAG -> when (parser.name) {
                    "v" -> inVal = false
                    "t" -> inInlineText = false
                    "rPh" -> inRPh = false
                    "is" -> inInlineStr = false
                    "c" -> {
                        val raw = valueBuf.toString()
                        val resolved = when {
                            cellType == "s" -> raw.toIntOrNull()?.let { sharedStrings.getOrNull(it) }.orEmpty()
                            cellType == "inlineStr" -> raw
                            cellType == "e" -> ""
                            cellType != null || raw.isEmpty() || !dateXfs.getOrElse(cellStyle) { false } -> raw
                            else -> {
                                val serial = raw.toDoubleOrNull()
                                if (serial != null) excelEpoch.plusDays(floor(serial).toLong()).toString() else raw
                            }
                        }
                        while (currentRow.size <= cellCol) currentRow.add("")
                        currentRow[cellCol] = resolved
                        inCell = false
                    }
                    "row" -> rows.add(RawGridRow(rowNumber, currentRow.toList()))
                }
            }
            event = parser.next()
        }
        return rows
    }
}
