import Foundation

/// First-sheet XLSX reader built on `ZipArchive` and Foundation's `XMLParser` (002 T086, research R10;
/// 017 research R12). No spreadsheet dependency; port of Android `XlsxReader.kt`, which has parity with
/// `static/js/import.js`.
enum XlsxReader {
    /// Excel's own limits (16384 columns, 1048576 rows): a sheet past them is crafted, not a roster.
    /// Android has no such cap (iOS-only safeguard).
    static let maxColumns = 16_384
    static let maxSheetRows = 1_048_576

    static func read(_ bytes: Data) throws -> ParsedSpreadsheet {
        let zip = try ZipArchive(bytes)
        guard let workbook = try zip.data(for: "xl/workbook.xml") else {
            throw ImportReadError.missingPart("xl/workbook.xml")
        }
        guard let rels = try zip.data(for: "xl/_rels/workbook.xml.rels") else {
            throw ImportReadError.missingPart("xl/_rels/workbook.xml.rels")
        }

        guard let relId = try firstSheetRelId(workbook) else { throw ImportReadError.missingPart("sheet") }
        guard var target = try relationshipTarget(rels, relId: relId) else {
            throw ImportReadError.missingPart("sheet relationship")
        }
        if target.hasPrefix("/") { target.removeFirst() }
        let sheetPath = target.hasPrefix("xl/") ? target : "xl/\(target)"
        guard let sheet = try zip.data(for: sheetPath) else { throw ImportReadError.missingPart(sheetPath) }

        let sharedStrings = try zip.data(for: "xl/sharedStrings.xml").map(parseSharedStrings) ?? []
        let dateStyles = try zip.data(for: "xl/styles.xml").map(parseDateCellStyles) ?? []

        let grid = try parseSheet(sheet, sharedStrings: sharedStrings, dateStyles: dateStyles)
            .filter { $0.cells.contains { !$0.kotlinTrimmed.isEmpty } }
        return try CsvReader.spreadsheet(format: "xlsx", grid: grid)
    }

    // MARK: Workbook parts

    private static func firstSheetRelId(_ data: Data) throws -> String? {
        var found: String?
        try XMLEvents.walk(data) { name, attributes, stop in
            guard name == "sheet" else { return }
            found = attributes["id"] ?? attributes["r:id"]
            stop()
        } end: { _ in
        } text: { _ in
        }
        return found
    }

    private static func relationshipTarget(_ data: Data, relId: String) throws -> String? {
        var found: String?
        try XMLEvents.walk(data) { name, attributes, stop in
            guard name == "Relationship", attributes["Id"] == relId else { return }
            found = attributes["Target"]
            stop()
        } end: { _ in
        } text: { _ in
        }
        return found
    }

    private static func parseSharedStrings(_ data: Data) throws -> [String] {
        var strings: [String] = []
        var inSi = false
        var inRPh = false
        var inText = false
        var current = ""
        try XMLEvents.walk(data) { name, _, _ in
            switch name {
            case "si":
                inSi = true
                current = ""
            case "rPh": inRPh = true
            case "t": if inSi && !inRPh { inText = true }
            default: break
            }
        } end: { name in
            switch name {
            case "t": inText = false
            case "rPh": inRPh = false
            case "si":
                strings.append(current)
                inSi = false
            default: break
            }
        } text: { chunk in
            if inText { current += chunk }
        }
        return strings
    }

    /// For each `cellXfs/xf`: whether its number format is a date (built-in 14-22 and 45-47, or a
    /// custom code with a d, m or y outside quoted text, brackets and escapes).
    private static func parseDateCellStyles(_ data: Data) throws -> [Bool] {
        var customFormats: [Int: String] = [:]
        var xfFormatIds: [Int] = []
        var inCellXfs = false
        try XMLEvents.walk(data) { name, attributes, _ in
            switch name {
            case "numFmt":
                if let id = attributes["numFmtId"].flatMap({ Int($0) }), let code = attributes["formatCode"] {
                    customFormats[id] = code
                }
            case "cellXfs": inCellXfs = true
            case "xf": if inCellXfs { xfFormatIds.append(attributes["numFmtId"].flatMap { Int($0) } ?? 0) }
            default: break
            }
        } end: { name in
            if name == "cellXfs" { inCellXfs = false }
        } text: { _ in
        }
        return xfFormatIds.map { id in
            (14...22).contains(id) || (45...47).contains(id) || customFormats[id].map(isDateFormat) == true
        }
    }

    /// Android: remove `"..."`, `[...]` and `\x` from the code (an unterminated quote or bracket stays),
    /// then look for d, m or y.
    private static func isDateFormat(_ code: String) -> Bool {
        guard let literals = try? NSRegularExpression(pattern: #""[^"]*"|\[[^\]]*\]|\\."#) else { return false }
        let all = NSRange(code.startIndex..., in: code)
        let stripped = literals.stringByReplacingMatches(in: code, range: all, withTemplate: "")
        return stripped.unicodeScalars.contains { scalar in
            switch scalar {
            case "d", "D", "m", "M", "y", "Y": return true
            default: return false
            }
        }
    }

    // MARK: Sheet

    /// "AB12" -> 27; letters only, up to the first non-letter; never below 0.
    static func columnIndex(_ cellRef: String) -> Int {
        var col = 0
        for scalar in cellRef.unicodeScalars {
            switch scalar.value {
            case 0x41...0x5A: col = col * 26 + Int(scalar.value) - 0x41 + 1
            case 0x61...0x7A: col = col * 26 + Int(scalar.value) - 0x61 + 1
            default: return max(col - 1, 0)
            }
            if col > maxColumns * 26 { break }
        }
        return max(col - 1, 0)
    }

    private static func parseSheet(
        _ data: Data,
        sharedStrings: [String],
        dateStyles: [Bool]
    ) throws -> [RawGridRow] {
        var rows: [RawGridRow] = []
        var rowIndex = 0
        var rowNumber = 0
        var currentRow: [String] = []

        var inCell = false
        var cellCol = 0
        var cellType: String?
        var cellStyle = 0
        var inVal = false
        var inInlineStr = false
        var inInlineText = false
        var inRPh = false
        var value = ""
        var failure: ImportReadError?

        try XMLEvents.walk(data) { name, attributes, stop in
            switch name {
            case "row":
                rowIndex += 1
                rowNumber = attributes["r"].flatMap { Int($0) } ?? rowIndex
                currentRow.removeAll()
                if rowIndex > maxSheetRows {
                    failure = .tooLarge
                    stop()
                }
            case "c":
                inCell = true
                cellCol = attributes["r"].map(columnIndex) ?? currentRow.count
                cellType = attributes["t"]
                cellStyle = attributes["s"].flatMap { Int($0) } ?? 0
                value = ""
                if cellCol >= maxColumns {
                    failure = .tooLarge
                    stop()
                }
            case "v": if inCell { inVal = true }
            case "is": if inCell { inInlineStr = true }
            case "rPh": if inInlineStr { inRPh = true }
            case "t": if inInlineStr && !inRPh { inInlineText = true }
            default: break
            }
        } end: { name in
            switch name {
            case "v": inVal = false
            case "t": inInlineText = false
            case "rPh": inRPh = false
            case "is": inInlineStr = false
            case "c":
                let resolved = resolve(
                    raw: value, type: cellType, style: cellStyle, sharedStrings: sharedStrings, dateStyles: dateStyles
                )
                while currentRow.count <= cellCol { currentRow.append("") }
                currentRow[cellCol] = resolved
                inCell = false
            case "row": rows.append(RawGridRow(rowNo: rowNumber, cells: currentRow))
            default: break
            }
        } text: { chunk in
            if inVal || inInlineText { value += chunk }
        }
        if let failure { throw failure }
        return rows
    }

    /// Android's `when` on the cell type, in the same order.
    private static func resolve(
        raw: String,
        type: String?,
        style: Int,
        sharedStrings: [String],
        dateStyles: [Bool]
    ) -> String {
        if type == "s" {
            guard let index = Int(raw), sharedStrings.indices.contains(index) else { return "" }
            return sharedStrings[index]
        }
        if type == "inlineStr" { return raw }
        if type == "e" { return "" }
        let isDateStyle = dateStyles.indices.contains(style) ? dateStyles[style] : false
        if type != nil || raw.isEmpty || !isDateStyle { return raw }
        guard let serial = Double(raw) else { return raw }
        return excelDate(serial: serial) ?? raw
    }

    /// `1899-12-30` plus `floor(serial)` days as `yyyy-MM-dd`; nil outside years 0000-9999.
    static func excelDate(serial: Double) -> String? {
        guard serial.isFinite, abs(serial) < 4_000_000 else { return nil }
        // Days since 1970-01-01 (1899-12-30 is 25569 days before), then the civil-from-days algorithm.
        let z = Int(serial.rounded(.down)) - 25_569 + 719_468
        let era = (z >= 0 ? z : z - 146_096) / 146_097
        let dayOfEra = z - era * 146_097
        let yearOfEra = (dayOfEra - dayOfEra / 1_460 + dayOfEra / 36_524 - dayOfEra / 146_096) / 365
        let dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100)
        let mp = (5 * dayOfYear + 2) / 153
        let day = dayOfYear - (153 * mp + 2) / 5 + 1
        let month = mp < 10 ? mp + 3 : mp - 9
        let year = yearOfEra + era * 400 + (month <= 2 ? 1 : 0)
        guard (0...9999).contains(year) else { return nil }
        return String(format: "%04d-%02d-%02d", year, month, day)
    }
}

/// `XMLParser` as a callback walker: local element names (prefix dropped), attributes by local name
/// (and by the written name), text in chunks. Like Android's pull parser, a malformed document throws.
private enum XMLEvents {
    static func walk(
        _ data: Data,
        start: @escaping (_ name: String, _ attributes: [String: String], _ stop: () -> Void) -> Void,
        end: @escaping (_ name: String) -> Void,
        text: @escaping (_ chunk: String) -> Void
    ) throws {
        let delegate = Delegate(start: start, end: end, text: text)
        let parser = XMLParser(data: data)
        parser.shouldProcessNamespaces = false
        parser.shouldResolveExternalEntities = false
        parser.delegate = delegate
        let finished = parser.parse()
        if !finished && !delegate.stopped { throw ImportReadError.invalidXML }
    }

    private static func local(_ name: String) -> String {
        name.split(separator: ":", omittingEmptySubsequences: false).last.map(String.init) ?? name
    }

    private final class Delegate: NSObject, XMLParserDelegate {
        let start: (String, [String: String], () -> Void) -> Void
        let end: (String) -> Void
        let text: (String) -> Void
        var stopped = false

        init(
            start: @escaping (String, [String: String], () -> Void) -> Void,
            end: @escaping (String) -> Void,
            text: @escaping (String) -> Void
        ) {
            self.start = start
            self.end = end
            self.text = text
        }

        func parser(
            _ parser: XMLParser,
            didStartElement elementName: String,
            namespaceURI: String?,
            qualifiedName qName: String?,
            attributes attributeDict: [String: String]
        ) {
            var attributes = attributeDict
            for (key, value) in attributeDict {
                let short = XMLEvents.local(key)
                if short != key, attributes[short] == nil { attributes[short] = value }
            }
            var stopRequested = false
            start(XMLEvents.local(elementName), attributes) { stopRequested = true }
            if stopRequested {
                stopped = true
                parser.abortParsing()
            }
        }

        func parser(
            _ parser: XMLParser,
            didEndElement elementName: String,
            namespaceURI: String?,
            qualifiedName qName: String?
        ) {
            end(XMLEvents.local(elementName))
        }

        func parser(_ parser: XMLParser, foundCharacters string: String) {
            text(string)
        }

        func parser(_ parser: XMLParser, foundCDATA CDATABlock: Data) {
            text(String(decoding: CDATABlock, as: UTF8.self))
        }
    }
}
